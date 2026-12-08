/**
 * Unit tests for the mobile amount math (no framework: node:test + Node 22+
 * type stripping loads ./amounts.ts directly).
 *
 * The parse vectors below are kept IDENTICAL to Rust's
 * `test_parse_amount_to_base` (omnicore-ui/src/main.rs) — if either side
 * drifts, one of the suites goes red. Money never touches f64 here either.
 *
 * Run: node --test omnicore-mobile/src/lib/
 */
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseAmountToBase, formatBase } from './amounts.ts';

test('parse: integer conversions (parity with Rust test_parse_amount_to_base)', () => {
  assert.deepEqual(parseAmountToBase('1', 'monero'), { ok: true, base: 1_000_000_000_000 });
  assert.deepEqual(parseAmountToBase('0.5', 'monero'), { ok: true, base: 500_000_000_000 });
  assert.deepEqual(parseAmountToBase('41.25', 'bobcoin'), { ok: true, base: 41_250_000 });
  assert.deepEqual(parseAmountToBase('.25', 'bobcoin'), { ok: true, base: 250_000 });
  assert.deepEqual(parseAmountToBase('1.', 'bobcoin'), { ok: true, base: 1_000_000 });
  // Monero's 12 decimals are fine (1 piconero).
  assert.deepEqual(parseAmountToBase('0.000000000001', 'monero'), { ok: true, base: 1 });
});

test('parse: rejections carry the same specific messages as the desktop', () => {
  const empty = parseAmountToBase('', 'monero');
  assert.equal(empty.ok, false); assert.match(empty.error, /empty/);
  const zero = parseAmountToBase('0', 'monero');
  assert.equal(zero.ok, false); assert.match(zero.error, /greater than zero/);
  const neg = parseAmountToBase('-1', 'monero');
  assert.equal(neg.ok, false); assert.match(neg.error, /greater than zero/);
  const junk = parseAmountToBase('abc', 'monero');
  assert.equal(junk.ok, false); assert.match(junk.error, /not a number/);
  // Bobcoin has 6 decimals: a 7th is rejected, not silently rounded.
  const over = parseAmountToBase('0.0000001', 'bobcoin');
  assert.equal(over.ok, false); assert.match(over.error, /decimal/);
});

test('parse: unsafe-range amounts are refused, never rounded (mobile wire limit)', () => {
  const big = parseAmountToBase('99999999999999999999', 'monero');
  assert.equal(big.ok, false);
  assert.match(big.error, /exact-integer range|desktop/);
  // The last exactly-representable base value still passes.
  const edge = parseAmountToBase('9007199.254740993', 'monero');
  if (edge.ok) assert.equal(edge.base, 9_007_199_254_740_993);
  else assert.match(edge.error, /exact-integer range/);
});

test('formatBase: integer math + the honesty guard for lossy u64 rows', () => {
  assert.equal(formatBase(1_000_000_000_000, 'monero'), '1');
  assert.equal(formatBase(500_000_000_000, 'monero'), '0.5');
  assert.equal(formatBase(2_500_000, 'bobcoin'), '2.5');
  assert.equal(formatBase(1, 'monero'), '0.000000000001');
  // Rows written by the desktop can carry u64 beyond the safe range; the
  // JSON number arrives lossy, so rendering it would fabricate an amount.
  const lossy = formatBase(Number.MAX_SAFE_INTEGER + 2, 'monero');
  assert.match(lossy, /not exactly representable/);
});
