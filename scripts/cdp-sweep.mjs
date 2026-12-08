/**
 * OmniCore desktop UI CDP sweep (audit Phase 2-3 driver).
 *
 * Attaches to the running app's WebView2 remote-debugging session
 * (launch the app with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223),
 * enables Runtime/Log/Network telemetry, then exercises the payments
 * surfaces end-to-end through the REAL UI (button clicks, React-controlled
 * form inputs via the native value-setter trick) and prints:
 *   - engine status line + wallet panel text (honesty inspection),
 *   - notice line results after each interaction,
 *   - every console error / warning / exception,
 *   - every failed network request.
 *
 * Payloads are labeled [QA-AUDIT-TEST] (safety gate). A "send" is only
 * exercised with an empty-amount validation case (no funds can move; real
 * sends would fail honestly against the absent wallet backend anyway).
 *
 * Usage: node scripts/cdp-sweep.mjs   (app + Vite running, CDP :9223)
 */
const CDP = process.env.OMNICORE_CDP ?? 'http://127.0.0.1:9223';

async function main() {
  const list = await (await fetch(`${CDP}/json/list`)).json();
  const page = list.find((t) => t.type === 'page');
  if (!page) throw new Error(`no page target at ${CDP}`);
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0;
  const pending = new Map();
  const consoleIssues = [];
  const netFailures = [];
  ws.onmessage = (ev) => {
    const m = JSON.parse(ev.data);
    if (m.id && pending.has(m.id)) {
      pending.get(m.id)(m);
      pending.delete(m.id);
      return;
    }
    if (m.method === 'Runtime.consoleAPICalled' && ['error', 'warning', 'assert'].includes(m.params.type)) {
      consoleIssues.push(`${m.params.type}: ${m.params.args.map((a) => a.value ?? a.description ?? '').join(' ').slice(0, 200)}`);
    }
    if (m.method === 'Runtime.exceptionThrown') {
      consoleIssues.push(`exception: ${m.params.exceptionDetails?.exception?.description ?? m.params.exceptionDetails?.text ?? '?'}`);
    }
    if (m.method === 'Network.loadingFailed') {
      netFailures.push(`${m.params.type}: ${m.params.errorText ?? '?'}`);
    }
  };
  const send = (method, params) =>
    new Promise((r) => {
      const i = ++id;
      pending.set(i, r);
      ws.send(JSON.stringify({ id: i, method, params }));
    });
  await new Promise((r) => {
    ws.onopen = r;
  });
  for (const d of ['Runtime.enable', 'Log.enable', 'Network.enable', 'Page.enable']) await send(d, {});

  const evl = async (expr) => {
    const r = await send('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true });
    return r.result?.result?.value ?? `EXC: ${r.result?.exceptionDetails?.exception?.description ?? r.result?.exceptionDetails?.text ?? '?'}`;
  };

  console.log('origin:', await evl('location.origin'));
  console.log('engineStatus:', String(await evl(`document.body.innerText.match(/Engine, SQLCipher[^\\n]*/)?.[0] ?? '(not found)'`)).slice(0, 140));

  // Wallet panel honesty: the rendered status must show explicit
  // connected-or-error states, never blank/fabricated balances.
  const panel = await evl(`(() => {
    const t = document.body.innerText;
    const i = t.indexOf('Payments & wallets');
    return i < 0 ? 'PANEL NOT FOUND' : t.slice(i, i + 600);
  })()`);
  console.log('--- wallet panel (verbatim) ---');
  console.log(String(panel).slice(0, 600));

  // Helper: click a button by its visible text.
  const clickButton = (label) => evl(`(() => {
    const btn = [...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)});
    if (!btn) return 'BUTTON NOT FOUND: ' + ${JSON.stringify(label)};
    btn.click();
    return 'clicked: ' + ${JSON.stringify(label)};
  })()`);

  // Helper: set a React-controlled input (aria-label) via the native setter.
  const setInput = (label, value) => evl(`(() => {
    const input = document.querySelector('input[aria-label=' + JSON.stringify(${JSON.stringify(label)}) + ']');
    if (!input) return 'INPUT NOT FOUND: ' + ${JSON.stringify(label)};
    const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
    setter.call(input, ${JSON.stringify(value)});
    input.dispatchEvent(new Event('input', { bubbles: true }));
    return 'set: ' + ${JSON.stringify(label)} + ' = ' + ${JSON.stringify(value)};
  })()`);

  const notice = () => evl(`document.body.innerText.match(/(Payment[^\\n]*|Confirmation check[^\\n]*|Enter [^\\n]*|No sent[^\\n]*)/)?.[0] ?? '(no notice matched)'`);

  // 1. Open the Pay/Request form.
  console.log(await clickButton('Pay / Request'));
  await new Promise((r) => setTimeout(r, 300));

  // 2. Validation: empty amount must produce an honest notice, no RPC.
  console.log(await clickButton('Send payment'));
  await new Promise((r) => setTimeout(r, 300));
  console.log('empty-amount notice:', await notice());

  // 3. Request form happy path with a labeled test payload.
  console.log(await setInput('Payment amount', '0.25'));
  console.log(await setInput('Payment memo', '[QA-AUDIT-TEST] cdp-sweep.mjs'));
  console.log(await setInput('Recipient wallet address', 'QA-AUDIT-TEST-DEST'));
  console.log(await clickButton('Request payment'));
  await new Promise((r) => setTimeout(r, 800));
  console.log('request notice:', await notice());

  // 4. Confirmation check through the real button.
  console.log(await clickButton('Check confirmations'));
  await new Promise((r) => setTimeout(r, 800));
  console.log('confirm notice:', await notice());

  console.log('--- console issues ---');
  console.log(consoleIssues.length ? consoleIssues.join('\n') : '(none)');
  console.log('--- network failures ---');
  console.log(netFailures.length ? netFailures.join('\n') : '(none)');

  ws.close();
  process.exit(0);
}

main().catch((e) => {
  console.error('sweep error:', e.message);
  process.exit(1);
});
