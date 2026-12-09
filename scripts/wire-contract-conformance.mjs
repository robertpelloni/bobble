#!/usr/bin/env node
// OmniCore wire-contract conformance kit (IDEAS.md #3).
//
// The daemon wire contract lives in THREE places that historically drifted
// apart silently (the v1.20.13 governance pass found the MANUAL months stale
// against server.rs):
//   1. omnicore-engine/src/server.rs  — the serde enums (GROUND TRUTH)
//   2. MANUAL.md "Daemon wire contract" table (docs)
//   3. scripts/daemon-commands.mjs    (runtime smoke coverage)
//
// This kit derives the contract from the serde types and FAILS the build when
// any of the three disagree. Checks:
//   - every DaemonRequest variant has a MANUAL table row, and vice versa
//   - per-command payload FIELD NAMES + optionality agree (enum vs MANUAL)
//   - every command is exercised by the runtime smoke (and every non-envelope
//     smoke case names a real command — no phantom coverage)
//   - every payload key the smoke SENDS exists in the enum variant (a typo'd
//     key would otherwise be silently ignored by serde and "pass")
//   - response variants Ok/Error/EventNotification are documented
//
// Usage:
//   node scripts/wire-contract-conformance.mjs            # check (CI-safe)
//   node scripts/wire-contract-conformance.mjs --write    # append MANUAL rows
//                                                         # for missing commands
//   node scripts/wire-contract-conformance.mjs --manual <path>  # alt MANUAL
//                                                               # (tripwire tests)
//
// --write is deliberately append-only for rows that already exist: curated
// annotations like `asset` (monero|bobcoin) or `since_clock: {peer: u64}` live
// OUTSIDE the machine-readable shape, so regeneration must not clobber them.
// Drift in an existing row is REPORTED (and fails the build) with both sides
// printed, so the fix is a deliberate, informed edit — never a blind rewrite.
//
// Exit 0 = conformant, exit 1 = drift (each finding printed on its own line).

import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, '..');

// Windows checkouts mix CRLF and LF (server.rs does, found 2026-12-09). Parse
// on normalized text; --write converts back to the file's dominant EOL.
const readText = (p) => readFileSync(p, 'utf8').replace(/\r\n/g, '\n');

const argv = process.argv.slice(2);
const WRITE = argv.includes('--write');
const manualIdx = argv.indexOf('--manual');
const SERVER_RS = resolve(ROOT, 'omnicore-engine', 'src', 'server.rs');
const MANUAL_MD = manualIdx >= 0 ? resolve(argv[manualIdx + 1]) : resolve(ROOT, 'MANUAL.md');
const SMOKE_MJS = resolve(ROOT, 'scripts', 'daemon-commands.mjs');

// ---------------------------------------------------------------------------
// 1. Parse the serde enums out of server.rs. The enums are hand-formatted with
//    4-space variant indent / 8-space field indent, so a line parser is more
//    honest here than one giant regex.
// ---------------------------------------------------------------------------

function parseEnum(src, enumName) {
  // String ops, not RegExp() over an interpolated name (ReDoS lint + clarity).
  const marker = `pub enum ${enumName} {`;
  const start = src.indexOf(marker);
  if (start < 0) throw new Error(`enum ${enumName} not found in server.rs`);
  const end = src.indexOf('\n}', start + marker.length);
  if (end < 0) throw new Error(`enum ${enumName} has no closing brace`);
  const variants = [];
  let cur = null;
  let docs = [];
  for (const line of src.slice(start + marker.length, end).split('\n')) {
    const doc = line.match(/^ {4}\/\/\/ ?(.*)$/);
    if (doc) { docs.push(doc[1]); continue; }
    const v = line.match(/^ {4}([A-Z][A-Za-z0-9]*)(.*)$/);
    if (v) {
      cur = { name: v[1], fields: [], docs: docs.join(' ') };
      docs = [];
      variants.push(cur);
      if (!v[2].trim().startsWith('{')) cur = null; // unit variant
      continue;
    }
    if (/^ {4}\}/.test(line)) { cur = null; continue; } // struct variant end
    const f = line.match(/^ {8}([a-z_]+): (.+?),?\s*$/);
    if (f && cur) {
      const type = f[2].trim();
      cur.fields.push({
        name: f[1],
        type,
        optional: type.startsWith('Option<'),
      });
    }
  }
  return variants;
}

const serverSrc = readText(SERVER_RS);
const requests = parseEnum(serverSrc, 'DaemonRequest');
const responses = parseEnum(serverSrc, 'DaemonResponse');
if (!requests.length || !responses.length) throw new Error('parsed zero variants — parser broken, refusing to pass');

// ---------------------------------------------------------------------------
// 2. Parse the MANUAL's contract table (scoped to the wire-contract section).
// ---------------------------------------------------------------------------

function parseManualTable(text) {
  const section = (text.split('### Daemon wire contract')[1] || '').split(/\n#{2,3} /)[0];
  const rows = new Map();
  for (const line of section.split('\n')) {
    const r = line.match(/^\| `([A-Za-z]+)` \|/);
    if (!r) continue;
    // Split on UNESCAPED pipes only — markdown cells contain \| (the
    // `asset` (monero\|bobcoin) payload cell would shred otherwise).
    const cells = line.split(/(?<!\\)\|/).slice(1, -1).map((c) => c.trim());
    // Payload-cell fields: every backticked token, e.g. `thread_id?: i64`,
    // `memo?`, `asset`, `since_clock: {peer: u64}`. Name = text before the
    // first ':' with a trailing '?' flagging optional.
    const fields = new Map();
    for (const tok of (cells[1] || '').matchAll(/`([^`]+)`/g)) {
      const head = tok[1].split(':')[0];
      fields.set(head.replace(/\?$/, ''), head.endsWith('?'));
    }
    rows.set(r[1], { fields, notes: cells[2] || '', raw: line });
  }
  return rows;
}

const manualRows = parseManualTable(readText(MANUAL_MD));

// ---------------------------------------------------------------------------
// 3. Parse the runtime smoke's case table. Cases whose NAME starts with
//    'envelope:' are deliberate abuse cases (malformed/unknown payloads) and
//    are exempt from coverage bookkeeping — they exist to be rejected.
// ---------------------------------------------------------------------------

function parseSmoke(text) {
  const cases = [];
  for (const m of text.matchAll(/name: '([^']+)', send: '([^']*)'/g)) {
    const type = m[2].match(/"type":"([A-Za-z]+)"/)?.[1] || null;
    let keys = [];
    try {
      const payload = JSON.parse(m[2])?.payload;
      if (payload && typeof payload === 'object' && !Array.isArray(payload)) keys = Object.keys(payload);
    } catch { /* malformed on purpose (envelope abuse) */ }
    cases.push({ name: m[1], type, keys, envelope: m[1].startsWith('envelope:') });
  }
  return cases;
}

const smokeCases = parseSmoke(readText(SMOKE_MJS));

// ---------------------------------------------------------------------------
// 4. Cross-check. Every finding is one line; the build fails on any.
// ---------------------------------------------------------------------------

const findings = [];
const byName = new Map(requests.map((v) => [v.name, v]));
const covered = new Set();

for (const v of requests) {
  const row = manualRows.get(v.name);
  if (!row) {
    findings.push(`DOC-MISSING      ${v.name}: in server.rs but has no MANUAL table row`);
  } else {
    const want = new Map(v.fields.map((f) => [f.name, f.optional]));
    const have = row.fields;
    for (const [name, optional] of want) {
      if (!have.has(name)) findings.push(`FIELD-MISSING    ${v.name}.${name}: in server.rs, absent from MANUAL row`);
      else if (have.get(name) !== optional) {
        findings.push(`FIELD-OPTIONAL   ${v.name}.${name}: enum ${optional ? 'Option<>' : 'required'} vs MANUAL ${have.get(name) ? "'?'" : 'required'}`);
      }
    }
    for (const name of have.keys()) {
      if (!want.has(name)) findings.push(`FIELD-PHANTOM    ${v.name}.${name}: in MANUAL row, absent from server.rs`);
    }
  }

  const cases = smokeCases.filter((c) => !c.envelope && c.type === v.name);
  if (!cases.length) findings.push(`SMOKE-UNCOVERED  ${v.name}: no runtime smoke case exercises it`);
  for (const c of cases) {
    covered.add(c.name);
    for (const k of c.keys) {
      if (!v.fields.some((f) => f.name === k)) {
        findings.push(`SMOKE-BADKEY     ${c.name}: sends payload key "${k}" not in ${v.name} fields — serde would silently ignore it`);
      }
    }
  }
}

for (const name of manualRows.keys()) {
  if (!byName.has(name)) findings.push(`DOC-PHANTOM      ${name}: MANUAL row has no matching command in server.rs`);
}
for (const c of smokeCases.filter((c) => !c.envelope)) {
  if (c.type && !byName.has(c.type)) findings.push(`SMOKE-PHANTOM    ${c.name}: exercises "${c.type}" which is not a DaemonRequest variant`);
  if (!c.type) findings.push(`SMOKE-UNPARSABLE ${c.name}: no "type" found in its payload — case table drifted`);
}

// Response envelope: the three variants must be named in the wire-contract
// section (the Ok/Error asymmetry note is the part users trip on).
const wireSection = (readText(MANUAL_MD).split('### Daemon wire contract')[1] || '').split(/\n#{2,3} /)[0];
for (const rv of responses.map((r) => r.name)) {
  if (!wireSection.includes(rv)) findings.push(`DOC-RESPONSE     DaemonResponse::${rv}: never mentioned in the wire-contract section`);
}

// ---------------------------------------------------------------------------
// 5. Report / --write.
// ---------------------------------------------------------------------------

console.log(`wire-contract conformance: ${requests.length} requests, ${responses.length} responses, ` +
  `${manualRows.size} MANUAL rows, ${smokeCases.length} smoke cases (${smokeCases.filter((c) => !c.envelope).length} real, ` +
  `${smokeCases.filter((c) => c.envelope).length} envelope-abuse)`);

if (WRITE) {
  // Append-only: add MANUAL rows for commands the docs never heard of, with a
  // machine-rendered payload cell and a note pointing at the enum doc comment.
  // Existing rows are NEVER rewritten (curated text lives outside the shape).
  const missing = requests.filter((v) => !manualRows.has(v.name));
  if (missing.length) {
    const raw = readFileSync(MANUAL_MD, 'utf8');
    const eol = raw.includes('\r\n') ? '\r\n' : '\n';
    const text = raw.replace(/\r\n/g, '\n');
    const section = text.split('### Daemon wire contract')[1] || '';
    const endIdx = text.length - section.length + section.split(/\n#{2,3} /)[0].length;
    const optMark = (f) => (f.optional ? '?' : '');
    const rows = missing.map((v) => {
      const payload = v.fields.length
        ? v.fields.map((f) => `\`${f.name}${optMark(f)}: ${wireType(f.type)}\``).join(', ')
        : '*(none)*';
      return `| \`${v.name}\` | ${payload} | ${v.docs || '*(row generated by wire-contract-conformance.mjs)*'} |`;
    }).join('\n');
    const out = text.slice(0, endIdx).replace(/\n*$/, '\n') + rows + '\n' + text.slice(endIdx).replace(/^\n*/, '');
    writeFileSync(MANUAL_MD, out.replace(/\n/g, eol));
    console.log(`--write: appended ${missing.length} MANUAL row(s): ${missing.map((v) => v.name).join(', ')}`);
  } else {
    console.log('--write: nothing to append (every command already documented)');
  }
}

function wireType(t) {
  const opt = t.startsWith('Option<') ? t.slice(7, -1) : t;
  if (opt === 'String') return 'string';
  if (opt === 'HashMap<String, u64>') return 'map<string, u64>';
  return opt;
}

if (findings.length) {
  console.log('\nDRIFT FOUND — the three contract surfaces disagree:');
  for (const f of findings) console.log('  ' + f);
  console.log(`\n${findings.length} finding(s). Fix the named surface(s); this check failing is the point.`);
  process.exit(1);
}
console.log('WIRE CONTRACT CONFORMANT — server.rs, MANUAL.md and daemon-commands.mjs agree.');
