/**
 * Unit tests for the daemon client's request/response correlation
 * (v1.20.17 correlated envelope; no framework: node:test + Node 22+ type
 * stripping loads ./daemon.ts directly, same as lib/amounts.test.mjs).
 *
 * These tests drive `handleFrame` (the frame dispatcher extracted from
 * connect()) with hand-built frames and a stub socket — the WebSocket
 * lifecycle itself is exercised by scripts/daemon-commands.mjs against a
 * real daemon, not mocked here. TypeScript `private` is compile-time only,
 * so the tests reach the dispatcher exactly as the socket would.
 *
 * Run: node --test omnicore-mobile/src/services/
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DaemonClient } from './daemon.ts';

/** Client wired with a stub socket so call() can send without a network. */
function stubbedClient() {
  const client = new DaemonClient();
  const sent = [];
  client.socket = { send: (s) => sent.push(JSON.parse(s)) };
  client.connected = true;
  return { client, sent };
}

const okFrame = (id, message = 'done') =>
  ({ status: 'Ok', data: { message, details: null }, ...(id !== undefined ? { id } : {}) });

test('correlation: a response resolves ITS call even out of order', async () => {
  const { client, sent } = stubbedClient();
  const first = client.call('GetStatus', null);
  const second = client.call('GetWalletStatus', null);
  // Requests carry distinct ids.
  assert.equal(sent.length, 2);
  assert.notEqual(sent[0].id, sent[1].id);
  // Answer in REVERSE order: each promise must get its own response.
  client.handleFrame(okFrame(sent[1].id, 'second-answer'));
  client.handleFrame(okFrame(sent[0].id, 'first-answer'));
  assert.equal((await first).message, 'first-answer');
  assert.equal((await second).message, 'second-answer');
});

test('correlation: errors carry the id too and resolve the right call', async () => {
  const { client, sent } = stubbedClient();
  const a = client.call('SendPayment', { asset: 'monero' });
  const b = client.call('SendPayment', { asset: 'bobcoin' });
  client.handleFrame({ status: 'Error', data: { code: 503, reason: 'no wallet' }, id: sent[1].id });
  client.handleFrame({ status: 'Ok', data: { message: 'paid', details: null }, id: sent[0].id });
  assert.equal((await a).ok, true);
  assert.equal((await b).ok, false);
  assert.equal((await b).error, 'no wallet');
});

test('correlation: a late reply to a timed-out call resolves NOTHING', async () => {
  const { client, sent } = stubbedClient();
  const timedOut = client.call('GetStatus', null, 1); // 1ms timeout
  const survivor = client.call('GetWalletStatus', null, 8000);
  const late = await timedOut;
  assert.equal(late.ok, false);
  assert.match(late.error, /did not answer/);
  // The stale reply arrives AFTER its call was dropped: it must be ignored,
  // never resolve `survivor` with the dead call's data.
  client.handleFrame(okFrame(sent[0].id, 'stale-answer'));
  client.handleFrame(okFrame(sent[1].id, 'live-answer'));
  assert.equal((await survivor).message, 'live-answer');
});

test('legacy daemons (no id echo) still resolve FIFO in request order', async () => {
  const { client } = stubbedClient();
  const first = client.call('GetStatus', null);
  const second = client.call('GetWalletStatus', null);
  // Old daemon: responses come back in request order, without ids.
  client.handleFrame(okFrame(undefined, 'answer-1'));
  client.handleFrame(okFrame(undefined, 'answer-2'));
  assert.equal((await first).message, 'answer-1');
  assert.equal((await second).message, 'answer-2');
});

test('non-string/number ids from a hostile frame never mis-route', async () => {
  const { client } = stubbedClient();
  const p = client.call('GetStatus', null);
  // An object id cannot match a request id (ours are strings) and must not
  // fall into the legacy FIFO path either — the frame carries an id.
  client.handleFrame({ status: 'Ok', data: { message: 'weird', details: null }, id: { evil: true } });
  client.handleFrame(okFrame(undefined, 'honest'));
  assert.equal((await p).message, 'honest');
});

test('unsolicited event frames fan out without touching the call queue', async () => {
  const { client, sent } = stubbedClient();
  const events = [];
  client.onEvent((type, payload) => events.push([type, payload]));
  const p = client.call('GetStatus', null);
  client.handleFrame({ status: 'EventNotification', data: { event_type: 'ping', payload: { n: 1 } } });
  assert.deepEqual(events, [['ping', { n: 1 }]]);
  client.handleFrame(okFrame(sent[0].id, 'after-event'));
  assert.equal((await p).message, 'after-event');
});
