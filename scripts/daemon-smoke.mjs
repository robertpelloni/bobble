/**
 * OmniCore daemon payment RPC smoke test (repeatable E2E audit).
 *
 * Exercises the REAL daemon WebSocket at ws://127.0.0.1:18765 — the same
 * socket mobile/CLI clients use — and prints every envelope VERBATIM so a
 * human can audit what the engine actually answered. Covers the payment
 * surface added in v1.20.5–1.20.7:
 *   GetStatus, GetWalletStatus, GetPayments,
 *   CreatePaymentRequest ([QA-AUDIT-TEST] labeled row),
 *   CheckPaymentConfirmations.
 *
 * Honesty assertions (the project's core contract):
 *   - unattached/absent wallet backends must FAIL with a real reason
 *     (503/502), never fabricate balances or txids;
 *   - validation errors (400) must arrive before any ledger write;
 *   - every Ok envelope's payload shape is checked against what
 *     server.rs says it returns.
 *
 * Zero dependencies: uses Node's built-in WebSocket (Node 22+).
 *
 * IMPORTANT (learned live): the debug app loads the Vite dev server at
 * http://localhost:1420 — if it isn't running, the window shows Edge's
 * ERR_CONNECTION_REFUSED page, init_engine never fires, and the daemon
 * never binds. Start `npm run preview` (or `omnicore.ps1 dev`) BEFORE the
 * app, or use a release build that embeds ui/dist.
 *
 * Usage:  start Vite + the desktop app (scripts/omnicore.ps1 dev & run),
 *         then node scripts/daemon-smoke.mjs
 * Exit:   0 = all assertions held, 1 = something lied (see stdout).
 */

const URL = process.env.OMNICORE_DAEMON ?? 'ws://127.0.0.1:18765';
const failures = [];

function record(name, held, detail) {
  const line = `${held ? 'PASS' : 'FAIL'}  ${name}${detail ? ` — ${detail}` : ''}`;
  console.log(line);
  if (!held) failures.push(name);
}

function rpc(ws, type, payload) {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve({ __timeout: true }), 5000);
    const onMessage = (raw) => {
      // Responses have {status: Ok|Error}; events are not correlated here.
      let env;
      try { env = JSON.parse(String(raw.data ?? raw)); } catch { return; }
      if (env.status !== 'Ok' && env.status !== 'Error') return;
      clearTimeout(timer);
      ws.removeEventListener('message', onMessage);
      resolve(env);
    };
    ws.addEventListener('message', onMessage);
    ws.send(JSON.stringify({ type, payload }));
  });
}

async function main() {
  const ws = new WebSocket(URL);
  await new Promise((resolve, reject) => {
    ws.onopen = resolve;
    ws.onerror = () => reject(new Error(`could not connect to ${URL} — is the desktop app running?`));
    setTimeout(() => reject(new Error(`could not connect to ${URL} — is the desktop app running?`)), 4000);
  });
  console.log(`connected: ${URL}\n`);

  // 1. Liveness + envelope shape.
  let env = await rpc(ws, 'GetStatus', null);
  console.log('GetStatus =>', JSON.stringify(env));
  record('GetStatus answers Ok with version', env.status === 'Ok' && !!env.data?.details?.version, JSON.stringify(env.data?.message));

  // 2. Wallet status: WITHOUT wallet backends configured this must fail
  //    or report unconfigured wallets honestly — never invent balances.
  env = await rpc(ws, 'GetWalletStatus', null);
  console.log('GetWalletStatus =>', JSON.stringify(env));
  if (env.status === 'Ok') {
    const rows = env.data?.details ?? [];
    const fabricated = rows.some((r) => r.connected && (r.balance_display === undefined || r.balance_display === null));
    record('GetWalletStatus rows never claim connected without a balance', !fabricated, `${rows.length} row(s)`);
    record('GetWalletStatus rows carry explicit error-or-data', rows.every((r) => (r.connected && r.balance_display != null) || (!r.connected && typeof r.error === 'string')), '');
  } else {
    record('GetWalletStatus fails honestly when payments unattached', env.status === 'Error' && typeof env.data?.reason === 'string', JSON.stringify(env.data?.reason));
  }

  // 3. Ledger listing (503 unattached is honest; Ok lists rows).
  env = await rpc(ws, 'GetPayments', { thread_id: null });
  console.log('GetPayments =>', JSON.stringify(env).slice(0, 400));
  record('GetPayments answers (Ok list or honest 503)',
    (env.status === 'Ok' && Array.isArray(env.data?.details)) || (env.status === 'Error' && env.data?.reason?.includes('ledger')), '');

  // 4. Validation BEFORE write: zero amount and unknown asset must 400
  //    and leave the ledger unchanged.
  env = await rpc(ws, 'CreatePaymentRequest', { thread_id: null, counterparty: 'QA', asset: 'monero', amount_base: 0, memo: null });
  console.log('CreatePaymentRequest(zero) =>', JSON.stringify(env));
  record('zero amount rejected 400', env.status === 'Error' && env.data?.reason?.includes('greater than zero'), JSON.stringify(env.data?.reason));
  env = await rpc(ws, 'CreatePaymentRequest', { thread_id: null, counterparty: 'QA', asset: 'dogecoin', amount_base: 5, memo: null });
  console.log('CreatePaymentRequest(dogecoin) =>', JSON.stringify(env));
  record('unknown asset rejected 400', env.status === 'Error' && env.data?.reason?.includes('unknown asset'), JSON.stringify(env.data?.reason));

  // 5. Real request row, [QA-AUDIT-TEST] labeled (safety gate: clearly
  //    labeled test record, kept visible in the ledger, not deleted).
  env = await rpc(ws, 'CreatePaymentRequest', { thread_id: null, counterparty: 'QA-AUDIT-TEST', asset: 'bobcoin', amount_base: 1000000, memo: '[QA-AUDIT-TEST] daemon-smoke.mjs row — safe to ignore' });
  console.log('CreatePaymentRequest(test row) =>', JSON.stringify(env));
  const recorded = env.status === 'Ok' && env.data?.details?.status === 'requested';
  record('test request row recorded with honest status=requested', recorded, JSON.stringify(env.data?.details));

  // 6. The row is visible through the shared ledger.
  env = await rpc(ws, 'GetPayments', { thread_id: null });
  const listed = env.status === 'Ok' && (env.data?.details ?? []).some((p) => p.counterparty === 'QA-AUDIT-TEST');
  record('test row visible via GetPayments (shared ledger)', listed, `${(env.data?.details ?? []).length} row(s) total`);

  // 7. Confirmation check: must never promote unobservable rows to
  //    confirmed (the test row is 'requested', not even polled).
  env = await rpc(ws, 'CheckPaymentConfirmations', null);
  console.log('CheckPaymentConfirmations =>', JSON.stringify(env).slice(0, 400));
  record('confirmation check answers (Ok notes or honest 503)',
    (env.status === 'Ok' && Array.isArray(env.data?.details?.notes)) || (env.status === 'Error' && env.data?.reason?.includes('attached')), '');

  ws.close();
  console.log(`\n${failures.length === 0 ? 'ALL ASSERTIONS HELD' : `${failures.length} ASSERTION(S) FAILED: ${failures.join(' | ')}`}`);
  process.exit(failures.length === 0 ? 0 : 1);
}

main().catch((e) => {
  console.error('smoke error:', e.message);
  process.exit(1);
});
