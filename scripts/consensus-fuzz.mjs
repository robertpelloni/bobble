// Cross-implementation consensus fuzzer (IDEAS.md #1): generates deterministic
// block-shape vectors, hashes each with the REAL node consensus code
// (bobcoin-consensus/Block.js calculateHash — the exact code the live node
// runs), and writes expected hashes for the Rust side to re-derive with
// BobcoinBlock::calculate_hash. Any mismatch is consensus drift: the two
// implementations would disagree about a block's identity on a live chain.
//
// The value matrix is deliberately adversarial at the float-formatting edges
// where Rust Display and JS Number.prototype.toString differ (|x| >= 1e21,
// 0 < |x| < 1e-6, -0, u64-scale integers), plus multi-key spora/payload
// objects to pin key-order semantics (JS preserves insertion order;
// serde_json only does with the preserve_order feature).
//
// Usage: node scripts/consensus-fuzz.mjs [count]
// Writes: omnicore-engine/tests/data/consensus-fuzz-vectors.json
import { createHash } from 'node:crypto';
import { writeFileSync, mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
// The JS oracle is the node's real consensus code — not a replica. Sibling
// checkout: <workspace>/bobcoin/bobcoin-consensus/Block.js
const BLOCK_JS = resolve(HERE, '..', '..', 'bobcoin', 'bobcoin-consensus', 'Block.js');
const { Block } = await import(pathToFileURL(BLOCK_JS).href);

const sha256hex = (s) => createHash('sha256').update(s).digest('hex');

// Deterministic PRNG (xorshift128, seeded from a fixed string) so regenerating
// the vectors is reproducible on any machine, in any language.
function makeRng(seedStr) {
  let a = sha256hex(seedStr);
  let s = [0, 1, 2, 3].map((i) => parseInt(a.slice(i * 8, i * 8 + 8), 16) || 1);
  return () => {
    let t = s[0] ^ (s[0] << 11);
    s[0] = s[1]; s[1] = s[2]; s[2] = s[3];
    s[3] = s[3] ^ (s[3] >>> 19) ^ (t ^ (t >>> 8));
    return (s[3] >>> 0) / 4294967296;
  };
}
const rng = makeRng('consensus-fuzz-v1');
const pick = (arr) => arr[Math.floor(rng() * arr.length)];

// The adversarial float matrix: the exact zones where Rust Display
// ("1000000000000000000000", "0.0000001", "-0") and JS toString
// ("1e+21", "1e-7", "0") print different strings for the same f64.
const FLOATS = [
  0, 1, 0.5, 100.25, 999999770.123456, 123456789.123456789,
  0.1 + 0.2,                       // 0.30000000000000004 — shortest-repr edge
  1e16, 9007199254740992,          // 2^53 — JS integer limit
  1e21, 1.5e21, 1e22,              // JS flips to exponential here (>= 1e21)
  1e-6, 5e-7, 1e-7, 1.5e-7,        // JS flips to exponential here (<= 1e-6)
  5e-324,                          // smallest denormal
  1.7976931348623157e308,          // f64::MAX
  18446744073709552000,            // 2^64-1 as f64 (u64 top, lossy in JS)
  -0.0, -1, -1e21, -1e-7,
  4.9e-324, 9.999999999999998e20,  // just below the 1e21 flip
];

const HEIGHTS = [0, 1, 2, 127, 65536, 9007199254740992 /* 2^53 */];
const ACCOUNTS = [
  'v8e6WjoBpstdTmPSZbtTsou85UAysR3ZJnkbTkGcLfY',
  '47zLjvv8GMUF8VgRDdarTBZ1K1AaKME8pZFaTQmPKcVd',
  'A', '', 'ünïcødé-àccount-🔑',
];
const LINKS = ['', 'v8e6WjoBpstdTmPSZbtTsou85UAysR3ZJnkbTkGcLfY', 'SYSTEM_GENESIS', 'ünïcødé', 'a'.repeat(255)];

// spora/payload shapes: multi-key objects pin key-order semantics; nested and
// numeric values pin JSON.stringify vs serde_json number formatting.
function maybeJson(depth = 0) {
  const r = rng();
  if (r < 0.25) return null;
  if (r < 0.35) return {};
  if (r < 0.45) return { a: 1 };
  if (depth === 0 && r < 0.75) {
    return {
      infoHash: sha256hex('info' + rng()),   // insertion order matters
      challenge: Math.floor(rng() * 4294967296),
      chunkHash: sha256hex('chunk' + rng()),
      n: pick(FLOATS),
    };
  }
  return {
    s: 'str-' + pick(['ascii', 'ünïcødé', '🔑 emoji', 'quote"back\\slash', 'line\nbreak', 'ctrl\u0000\u0001\u0008\u0009\u000b\u000c\u001f\u007f', 'mix\ttab\nnl\r']),
    n: pick(FLOATS),
    big: 18446744073709551615,   // u64::MAX literal — JS parses lossy, serde_json keeps exact
    b: rng() < 0.5,
    'q"\b\\k': 'v\u0000\u001f',   // weird key + control bytes: pins key/value escaping
    nested: depth < 2 ? maybeJson(depth + 1) : null,
    arr: [1, pick(FLOATS), 'x'],
  };
}

const count = Math.min(parseInt(process.argv[2] || '300', 10), 2000);
const vectors = [];
for (let i = 0; i < count; i++) {
  const fields = {
    type: pick(['open', 'send', 'receive', 'proposal', 'vote']),
    account: pick(ACCOUNTS),
    previous: rng() < 0.15 ? null : sha256hex('prev' + i),
    balance: pick(FLOATS),
    staked_balance: pick(FLOATS),
    height: pick(HEIGHTS),
    link: pick(LINKS),
    spora: maybeJson(),
    payload: maybeJson(),
  };
  // Real consensus code computes the expected hash.
  const b = new Block(fields);
  vectors.push({ ...fields, expected_hash: b.hash });
}

const out = resolve(HERE, '..', 'omnicore-engine', 'tests', 'data', 'consensus-fuzz-vectors.json');
mkdirSync(dirname(out), { recursive: true });
writeFileSync(out, JSON.stringify(vectors, null, 1));
console.log(`wrote ${vectors.length} vectors -> ${out}`);
console.log('JS oracle: bobcoin-consensus/Block.js calculateHash (real consensus code)');
