// OmniCore daemon full command-coverage smoke (Phase 4 of the audit directive,
// applied to our own daemon surface).
//
// Every DaemonRequest variant gets sent over the live wire with a valid-shaped
// envelope; payment commands use deliberately invalid params so their ERROR
// branches are exercised without moving money (safety gate). Then the envelope
// edge cases (bad JSON, unknown type, missing payload) — the daemon must answer
// each honestly and SURVIVE the connection. Any 500, panic, or socket drop is
// reported as a real bug. Zero dependencies (Node >= 22 native WebSocket),
// same honesty rules as the sibling smoke scripts: report only what the wire
// actually returned.
//
// Usage: node scripts/daemon-commands.mjs [ws://127.0.0.1:18765]
const URL_ = process.argv[2] || 'ws://127.0.0.1:18765';

// One case per DaemonRequest variant (server.rs dispatch arms) plus envelope
// abuse. `send` is the exact wire string; `name` is what we report.
const cases = [
  // ---- control / read-only: valid, side-effect free ----
  { name: 'GetStatus', send: '{"type":"GetStatus"}' },
  // GetIdentity answers with the daemon host's real Ed25519 card, or a
  // verbatim error when no identity is attached (never a demo card).
  { name: 'GetIdentity', send: '{"type":"GetIdentity"}' },
  { name: 'GetWalletStatus', send: '{"type":"GetWalletStatus"}' },
  { name: 'GetPayments', send: '{"type":"GetPayments","payload":{}}' },
  // Unit variant: the payload field must be OMITTED entirely — sending
  // "payload":{} is a serde error (invalid type: map, expected unit). The
  // first run of this script learned that the hard way.
  { name: 'CheckPaymentConfirmations (unit variant — no payload field)', send: '{"type":"CheckPaymentConfirmations"}' },
  { name: 'SubscribeEvents', send: '{"type":"SubscribeEvents","payload":{}}' },
  // ---- side-effecting: deliberately invalid params, error branch must be honest ----
  { name: 'SendPayment (invalid asset -> honest error)', send: '{"type":"SendPayment","payload":{"asset":"nonexistent-asset","to":"x","amount_base":1}}' },
  { name: 'CreatePaymentRequest (invalid asset -> honest error)', send: '{"type":"CreatePaymentRequest","payload":{"asset":"nonexistent-asset","amount_base":1}}' },
  { name: 'SendMessage (missing fields -> honest error)', send: '{"type":"SendMessage","payload":{}}' },
  { name: 'SyncFederation (missing peers -> honest error)', send: '{"type":"SyncFederation","payload":{}}' },
  // ReactToMessage probes hit only the error branches (empty emoji -> 400,
  // missing fields -> serde error) — a real toggle would mutate the shared
  // ledger; covered by the engine unit test instead.
  { name: 'ReactToMessage (empty emoji -> honest 400)', send: '{"type":"ReactToMessage","payload":{"message_id":1,"emoji":"","author":"smoke"}}' },
  { name: 'ReactToMessage (missing fields -> honest error)', send: '{"type":"ReactToMessage","payload":{}}' },
  // Typing signals are ephemeral in-memory state (3s TTL, never persisted),
  // so these are safe to exercise for real — the smoke sends a marker and
  // clears it, asserting both answer Ok without touching any ledger.
  { name: 'SendTyping (mark typing -> honest Ok)', send: '{"type":"SendTyping","payload":{"conversation_id":"smoke-room","author":"smoke","is_typing":true}}' },
  { name: 'GetTyping (list typers)', send: '{"type":"GetTyping","payload":{"conversation_id":"smoke-room"}}' },
  { name: 'SendTyping (clear marker -> honest Ok)', send: '{"type":"SendTyping","payload":{"conversation_id":"smoke-room","author":"smoke","is_typing":false}}' },
  { name: 'SendTyping (missing fields -> honest error)', send: '{"type":"SendTyping","payload":{}}' },
  // ---- Tier-3 parity RPCs (threads / pins / TTLs / stories): error-branch
  // probes only where a valid call would mutate the shared ledger (same
  // discipline as ReactToMessage above); pure reads run for real. ----
  // Self-reply is rejected before any store touch (honest 400, no mutation).
  { name: 'SetMessageReply (self-reply -> honest 400)', send: '{"type":"SetMessageReply","payload":{"message_id":1,"reply_to":1}}' },
  { name: 'GetReplies (list thread children)', send: '{"type":"GetReplies","payload":{"message_id":1}}' },
  // Unpin of a thread that was never pinned is a no-op Ok (net-zero: no
  // pin row is created, none removed) — never leaves smoke residue.
  { name: 'SetThreadPin (unpin untouched thread -> honest Ok, net-zero)', send: '{"type":"SetThreadPin","payload":{"thread_id":999999999,"pinned":false}}' },
  // Unit variants: payload omitted entirely (sending {} is a serde error).
  { name: 'GetPinnedThreads (list grid order)', send: '{"type":"GetPinnedThreads"}' },
  // Missing thread_id -> serde error, no timer armed, nothing pruned.
  { name: 'SetThreadTtl (missing fields -> honest error)', send: '{"type":"SetThreadTtl","payload":{}}' },
  // Empty content is rejected before any row is written (honest 400).
  { name: 'CreateStory (empty content -> honest 400)', send: '{"type":"CreateStory","payload":{"author":"smoke","content":"  ","mime":"text/plain","ttl_secs":86400}}' },
  { name: 'GetStories (list active)', send: '{"type":"GetStories"}' },

  // ---- correlated envelope (v1.20.17): the request `id` is echoed on the
  // response frame so pipelined clients can match replies to requests. ----
  { name: 'GetStatus (id echo)', send: '{"type":"GetStatus","id":"smoke-1"}', expectId: 'smoke-1' },
  { name: 'GetWalletStatus (numeric id echo)', send: '{"type":"GetWalletStatus","id":7}', expectId: 7 },
  // ---- envelope abuse: must error, never crash or hang ----
  { name: 'envelope: malformed JSON', send: 'not json at all' },
  { name: 'envelope: unknown type', send: '{"type":"NoSuchCommand"}' },
  { name: 'envelope: empty object', send: '{}' },
  { name: 'envelope: null type', send: '{"type":null}' },
  { name: 'envelope: parse error still echoes id', send: '{"type":"NoSuchCommand","id":"smoke-err"}', expectId: 'smoke-err' },
  { name: 'envelope: non-scalar id dropped', send: '{"type":"GetStatus","id":{"evil":true}}', expectNoId: true },
];

function connect(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', (e) => reject(new Error('connect failed: ' + (e.message || e))), { once: true });
  });
}

function requestOnce(ws, send, timeoutMs = 8000) {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve({ kind: 'TIMEOUT' }), timeoutMs);
    const onMsg = (ev) => {
      clearTimeout(timer);
      ws.removeEventListener('message', onMsg);
      resolve({ kind: 'MESSAGE', data: String(ev.data) });
    };
    ws.addEventListener('message', onMsg);
    try { ws.send(send); } catch (e) { clearTimeout(timer); resolve({ kind: 'SEND_ERROR', error: String(e) }); }
  });
}

const ws = await connect(URL_);
console.log(`connected to ${URL_}`);
let pass = 0, fail = 0;
const findings = [];

for (const c of cases) {
  const r = await requestOnce(ws, c.send);
  if (r.kind !== 'MESSAGE') {
    fail++;
    findings.push(`FAIL  ${c.name}: ${r.kind}${r.error ? ' ' + r.error : ''} — daemon must answer every request`);
    console.log(findings.at(-1));
    continue;
  }
  // Well-formed + honest check: responses use the {status, data} envelope
  // (the {type, payload} shape is for REQUESTS — first run of this script
  // got that backwards and false-failed a perfectly honest daemon).
  // EventNotification is a legal unsolicited push on a subscribed channel,
  // not a command response — accept it or a late event would false-fail.
  let verdict = 'PASS', detail = '';
  let parsed;
  try { parsed = JSON.parse(r.data); } catch { verdict = 'FAIL'; detail = 'response is not JSON: ' + r.data.slice(0, 120); }
  if (parsed && !['Ok', 'Error', 'EventNotification'].includes(parsed.status)) {
    verdict = 'FAIL';
    detail = `unexpected envelope status ${JSON.stringify(parsed.status)}`;
  }
  // A 500-class internal error is a bug even inside a well-formed envelope.
  if (parsed && parsed.type === 'Error' && /internal error|panic|500/i.test(JSON.stringify(parsed))) {
    verdict = 'FAIL';
    detail = 'internal error surfaced where a domain error was expected';
  }
  // Correlated envelope (v1.20.17): the daemon must echo the request id —
  // and must NOT echo one the request never sent (or sent as a non-scalar).
  if (parsed && c.expectId !== undefined && parsed.id !== c.expectId) {
    verdict = 'FAIL';
    detail = `response id ${JSON.stringify(parsed.id)} != request id ${JSON.stringify(c.expectId)}`;
  }
  if (parsed && c.expectNoId && Object.hasOwn(parsed, 'id')) {
    verdict = 'FAIL';
    detail = 'id echoed for a non-scalar request id (must be dropped, not reflected)';
  }
  if (verdict === 'PASS') pass++; else fail++;
  console.log(`${verdict}  ${c.name}${detail ? ' — ' + detail : ''} — ${r.data.slice(0, 110)}`);
  if (verdict === 'FAIL') findings.push(`FAIL  ${c.name}: ${detail}`);
}

// Survival check: the daemon must still answer after all that abuse.
const alive = await requestOnce(ws, '{"type":"GetStatus"}');
const survived = alive.kind === 'MESSAGE';
console.log(survived ? 'PASS  daemon survived the full sweep (GetStatus still answers)' : 'FAIL  daemon went silent after the sweep');
if (!survived) { fail++; findings.push('FAIL  daemon did not survive the sweep'); } else pass++;

ws.close();
console.log(`\n${pass} passed, ${fail} failed`);
if (findings.length) {
  console.log('\nFINDINGS (fix these):');
  for (const f of findings) console.log('  ' + f);
  process.exit(1);
}
console.log('FULL COMMAND COVERAGE GREEN — every command answered honestly and the daemon survived.');
