#!/usr/bin/env node
// reality-audit.mjs — the theater detector (IDEAS.md #2, VISION.md "Demo Theater
// Is Documented, Not Trusted").
//
// Why this exists: the project got burned by demo surfaces returning
// `Math.random()` hashes that looked like real transaction ids, and by docs
// describing placeholder crypto as if it were production crypto. A human or an
// agent reading the UI or the docs cannot tell theater from reality without
// reading every implementation line. This script makes that check mechanical.
//
// What it audits (source-scanning, no dependencies — like every honesty tool in
// scripts/):
//   1. SYNTHETIC KEY MATERIAL — key/signature "generation" that is really just
//      `format!`/string concatenation. Crypto-shaped output with no crypto.
//   2. TOY KDFs — hand-rolled byte arithmetic (wrapping_mul/add loops) standing
//      in for a real KDF such as HKDF. Deliberately cryptographic-looking.
//   3. FAKE DISPLAY VALUES — hardcoded fingerprints/onion addresses presented
//      in UI state as if they were real user data.
//   4. MATH.RANDOM AS DATA — `Math.random` used to fabricate identifiers,
//      hashes, or rows outside of tests and node_modules.
//   5. DOC OVERCLAIM — docs marking placeholder modules "Completed"/"real"
//      without a hedge. A feature that is a skeleton must say so where it is
//      described, not only in a footnote.
//
// Every finding names file:line and the exact matched text. Exit code is 1 when
// any finding is NOT on the acknowledged list (the `KNOWN_THEATER` ledger
// below) — documented theater stays green, NEW theater fails the build. That
// asymmetry is the point: theater is allowed to exist, but never to grow
// silently.
//
// Usage: node scripts/reality-audit.mjs [--json] [--include-known]

import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';

const ROOT = new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1');

// ---------------------------------------------------------------------------
// THE ACKNOWLEDGED-THEATER LEDGER.
// Each entry: id, why it is theater, why it is allowed to remain, and what
// would retire it. Anything matching a pattern NOT listed here is a failure.
// ---------------------------------------------------------------------------
const KNOWN_THEATER = [
  {
    id: 'ratchet-synthetic-prekeys',
    pattern: /format!\("(id_key|opk|spk|sig_spk)_/,
    why: 'Pre-key bundles and X3DH-style handshakes are simulated: keys and "signatures" are deterministic strings, not curve material.',
    allowed: 'The ratchet module is a structural stand-in for the future real-signal-protocol integration; it has tests and honest module docs.',
    retire: 'Replace with real X25519/XEdDSA key material (v2 crypto milestone) or delete the module.',
  },
  {
    id: 'ratchet-toy-kdf',
    pattern: /wrapping_mul\(31\)/,
    why: 'The message/chain key derivation in ratchet.rs is a toy byte mixer, not HKDF/SHA-512.',
    allowed: 'Same stand-in status as above; the module never claims to produce security, only deterministic state transitions.',
    retire: 'Real Double Ratchet KDF (HKDF-SHA256 per the Signal spec) when the crypto milestone lands.',
  },
  {
    id: 'mobile-placeholder-fingerprint',
    pattern: /E8B2:3F1A:99C0:D44E/,
    why: 'SettingsScreen ships a hardcoded demo fingerprint + .onion address in useState defaults.',
    allowed: 'DEBATED — see doc-overclaim fix in v1.20.19; the screen labels them and they are overwritten by real daemon data when connected.',
    retire: 'Load real values from the daemon on mount and show "not connected" when absent.',
  },
];

// Patterns whose mere presence is always a failure (no allowlist entry possible):
// fake data fabricated with a random source and presented as real.
const ALWAYS_FAIL = [
  { id: 'math-random-as-data', pattern: /Math\.random\(\)/, note: 'Never fabricate identifiers/rows/hashes with Math.random.' },
];

// Doc-level overclaim heuristics: a line that calls a module complete/real while
// naming one of the skeleton modules, with no honest hedge on the line. Scoped to
// LIVING docs only — CHANGELOG/HANDOFF are historical record of what was true
// when written, so re-judging their old wording would rewrite history instead of
// catching current claims. The regexes are built once from a fixed literal list,
// never from external input.
const SKELETON_MODULES = ['ratchet', 'bridge', 'bridges', 'mesh', 'federation', 'call', 'tox', 'simplex', 'sms', 'imessage', 'signal'];
const SKELETON_RES = SKELETON_MODULES.map((m) => new RegExp(`\\b${m}`, 'i'));
const LIVING_DOCS = new Set(['README.md', 'ROADMAP.md', 'TODO.md', 'MANUAL.md', 'VISION.md']);
const HEDGE_WORDS = ['skeleton', 'simulated', 'mock', 'placeholder', 'not live', 'no live', 'in-memory', 'stand-in', 'simulated / in-memory only', 'never contacted', 'not verified', 'no bridge', 'not wired', 'no live delivery', 'partially', 'planned', 'future', 'will be', 'to be built'];
const OVERCLAIM = /\b(completed|complete|production|real|working)\b/i;

// Overclaim must actually attach to the skeleton module: the claim word and the
// module name must sit within PROXIMITY chars of each other, otherwise a line
// like "System tray completed ... probe bridges" is a false positive (the tray
// IS complete; bridges are only named as something the tray can probe).
const PROXIMITY = 70;

// Unchecked TODO bullets describe future work, not current claims.
const FUTURE_BULLET = /^\s*- \s*\[ \]/;

const SKIP_DIRS = new Set(['node_modules', '.git', 'target', 'dist', 'build', '.next', 'coverage', '.turbo']);
const SRC_EXT = new Set(['.rs', '.ts', '.tsx', '.mjs', '.js', '.jsx']);
const DOC_EXT = new Set(['.md']);

function* walk(dir) {
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue;
    const p = join(dir, name);
    const st = statSync(p);
    if (st.isDirectory()) yield* walk(p);
    else yield p;
  }
}

const findings = [];
function record(kind, file, line, text, extra = {}) {
  findings.push({ kind, file: relative(ROOT, file).split(sep).join('/'), line, text: text.trim().slice(0, 200), ...extra });
}

for (const file of walk(ROOT)) {
  const rel = relative(ROOT, file).split(sep).join('/');
  const ext = file.slice(file.lastIndexOf('.'));
  const src = SRC_EXT.has(ext);
  const doc = DOC_EXT.has(ext);
  if (!src && !doc) continue;

  const lines = readFileSync(file, 'utf8').split(/\r?\n/);

  lines.forEach((line, i) => {
    if (src) {
      // 1-3: synthetic key material / toy KDF / fake display values.
      for (const known of KNOWN_THEATER) {
        if (known.pattern.test(line) && !known._hits) known._hits = [];
        if (known.pattern.test(line)) {
          known._hits = known._hits || [];
          known._hits.push(`${rel}:${i + 1}`);
          record('known-theater', file, i + 1, line, { id: known.id, accepted: true });
        }
      }
      // 4: Math.random as data — always a failure. The detector excludes its
      // own source (its docs quote the pattern it hunts for).
      for (const bad of ALWAYS_FAIL) {
        if (rel.endsWith('scripts/reality-audit.mjs')) continue;
        if (bad.pattern.test(line) && !/test|spec/i.test(rel)) {
          record(bad.id, file, i + 1, line, { accepted: false, note: bad.note });
        }
      }
    }

    if (doc && LIVING_DOCS.has(rel.split('/').pop())) {
      // 5: doc overclaim — skeleton module described as complete/real with no hedge.
      if (FUTURE_BULLET.test(line)) return;
      const scan = line.replace(/real-time/gi, ''); // "real-time" is a timing adjective, not a reality claim
      const modMatch = SKELETON_RES.map((re) => scan.search(re)).find((i) => i >= 0);
      const claimMatch = OVERCLAIM.exec(scan);
      const hedged = HEDGE_WORDS.some((w) => line.toLowerCase().includes(w));
      const near = modMatch !== undefined && claimMatch && Math.abs(claimMatch.index - modMatch) < PROXIMITY;
      if (near && !hedged && !line.trim().startsWith('>')) {
        record('doc-overclaim', file, i + 1, line, { accepted: false, note: 'Skeleton module described as complete/real without a hedge word.' });
      }
    }
  });
}

// Summary + exit code.
const accepted = findings.filter((f) => f.accepted);
const rejected = findings.filter((f) => !f.accepted);
const unusedLedger = KNOWN_THEATER.filter((k) => !k._hits || k._hits.length === 0);

const report = {
  scanned: 'all source + markdown outside node_modules/target/dist',
  acceptedTheater: accepted.length,
  rejectedTheater: rejected.length,
  unusedLedgerEntries: unusedLedger.map((k) => k.id),
  findings,
};

if (process.argv.includes('--json')) {
  console.log(JSON.stringify(report, null, 2));
} else {
  console.log('reality-audit — theater detector');
  console.log(`  accepted (documented) theater: ${accepted.length}`);
  for (const k of KNOWN_THEATER) {
    const hits = (k._hits || []).length;
    console.log(`    [ledger] ${k.id}: ${hits} hit(s)`);
  }
  if (unusedLedger.length) {
    console.log(`  NOTE: ledger entries with no hits (retire them?): ${unusedLedger.map((k) => k.id).join(', ')}`);
  }
  console.log(`  REJECTED (undocumented theater): ${rejected.length}`);
  for (const f of rejected) {
    console.log(`    ✗ ${f.kind} ${f.file}:${f.line}`);
    console.log(`        ${f.text}`);
    if (f.note) console.log(`        ${f.note}`);
  }
  if (rejected.length === 0) {
    console.log('REALITY AUDIT GREEN — no undocumented theater in the tree.');
  } else {
    console.log('REALITY AUDIT FAILED — document the theater in KNOWN_THEATER or remove it.');
  }
}

process.exit(rejected.length === 0 ? 0 : 1);
