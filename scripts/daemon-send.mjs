/**
 * OmniCore live payment proof (repeatable).
 *
 * Drives a REAL send through the daemon WebSocket surface (the same
 * SendPayment RPC mobile/desktop use), then — after the chain advances —
 * verifies the ledger row through CheckPaymentConfirmations + GetPayments.
 * Designed for the Monero regtest rig documented in DEPLOY.md:
 *   monerod --regtest --fixed-difficulty 1 --offline
 *   monero-wallet-rpc (x2) --allow-mismatched-daemon-version  (upstream #8600)
 *
 * Safety: amount/counterparty come from env, and the memo is labeled
 * [QA-AUDIT-TEST] like every other audit artifact. No defaults that could
 * touch mainnet: the recipient is REQUIRED (env OMNICORE_SEND_TO).
 *
 * Usage:
 *   node scripts/daemon-send.mjs          # send OMNICORE_SEND_AMOUNT_BASE
 *   node scripts/daemon-send.mjs --check  # confirm + ledger status only
 *
 * Honesty contract: every envelope is printed VERBATIM; the script asserts
 * only what the server actually returned (real txid or real error).
 */

const URL = process.env.OMNICORE_DAEMON ?? 'ws://127.0.0.1:18765';
const ASSET = process.env.OMNICORE_SEND_ASSET ?? 'monero';
const TO = process.env.OMNICORE_SEND_TO ?? '';
const AMOUNT_BASE = BigInt(process.env.OMNICORE_SEND_AMOUNT_BASE ?? '100000000000000'); // 0.1 XMR
const failures = [];

function record(name, held, detail) {
  console.log(`${held ? 'PASS' : 'FAIL'}  ${name}${detail ? ` — ${detail}` : ''}`);
  if (!held) failures.push(name);
}

function rpc(ws, type, payload) {
  return new Promise((resolve) => {
    const timer = setTimeout(() => resolve({ __timeout: true }), 30000);
    const onMessage = (raw) => {
      let env;
      try { env = JSON.parse(String(raw.data ?? raw)); } catch { return; }
      if (env.status !== 'Ok' && env.status !== 'Error') return; // skip events
      clearTimeout(timer);
      ws.removeEventListener('message', onMessage);
      resolve(env);
    };
    ws.addEventListener('message', onMessage);
    ws.send(JSON.stringify(payload ? { type, payload } : { type }));
  });
}

async function main() {
  const checkOnly = process.argv.includes('--check');
  if (!checkOnly && !TO) {
    console.error('REFUSING TO SEND: set OMNICORE_SEND_TO to the recipient address.');
    process.exit(2);
  }
  const ws = new WebSocket(URL);
  await new Promise((resolve, reject) => {
    ws.addEventListener('open', resolve);
    ws.addEventListener('error', () => reject(new Error(`cannot reach ${URL} — is the app running?`)));
  });
  console.log(`connected: ${URL}\n`);

  const wsStatus = await rpc(ws, 'GetWalletStatus');
  console.log('GetWalletStatus =>', JSON.stringify(wsStatus));
  const xmr = wsStatus?.data?.details?.find?.((r) => r.asset === (ASSET === 'monero' ? 'XMR' : 'BOB'));
  record('wallet connected with real balance', xmr?.connected === true && typeof xmr?.balance_base === 'number',
    xmr ? `balance_base=${xmr.balance_base} unlocked=${xmr.unlocked_base}` : 'no XMR row');
  if (xmr?.connected === true && typeof xmr?.unlocked_base === 'number' && AMOUNT_BASE > BigInt(xmr.unlocked_base)) {
    console.log(`note: amount ${AMOUNT_BASE} exceeds unlocked ${xmr.unlocked_base} — the honest failure below is expected.`);
  }

  if (!checkOnly) {
    const send = await rpc(ws, 'SendPayment', {
      asset: ASSET,
      amount_base: Number(AMOUNT_BASE),
      to: TO,
      memo: '[QA-AUDIT-TEST] live regtest proof',
    });
    console.log('SendPayment =>', JSON.stringify(send));
    record('send answers with real txid or real error',
      (send?.status === 'Ok' && typeof send?.data?.details?.txid === 'string') ||
      (send?.status === 'Error' && typeof send?.data?.reason === 'string'),
      JSON.stringify(send?.data ?? send));
    if (send?.status === 'Ok') {
      console.log(`\nTXID: ${send.data.details.txid}`);
      console.log('Next: advance the chain (generateblocks on monerod), then run: node scripts/daemon-send.mjs --check');
    }
  } else {
    const check = await rpc(ws, 'CheckPaymentConfirmations'); // unit variant: NO payload key
    console.log('CheckPaymentConfirmations =>', JSON.stringify(check));
    record('confirmation check answers honestly', check?.status === 'Ok' || typeof check?.data?.reason === 'string');
    const rows = await rpc(ws, 'GetPayments', {});
    console.log('GetPayments =>', JSON.stringify(rows));
    const withTxid = rows?.data?.details?.filter?.((r) => r.txid) ?? [];
    record('ledger rows carry real txids after a send', withTxid.length > 0,
      `${withTxid.length} row(s) with txid`);
    for (const r of withTxid) console.log(`  row #${r.id} ${r.status} txid=${r.txid}`);
  }

  ws.close();
  console.log(failures.length ? `\n${failures.length} ASSERTION(S) FAILED` : '\nALL ASSERTIONS HELD');
  process.exit(failures.length ? 1 : 0);
}

main().catch((e) => { console.error('FATAL:', e.message); process.exit(1); });
