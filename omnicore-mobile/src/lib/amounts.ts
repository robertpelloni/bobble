/**
 * Pure amount math for the mobile payments surface.
 *
 * Deliberately React-free and dependency-free so it can be unit-tested
 * with Node's built-in test runner (Node 22+ runs this .ts directly via
 * type stripping) and so the rules are auditable in one place.
 *
 * Parity contract with the desktop: these functions must agree with
 * `parse_amount_to_base` / `format_amount` in omnicore-engine/src/payments.rs
 * and omnicore-ui/src/main.rs. The vectors in amounts.test.mjs are kept
 * IDENTICAL to the Rust test cases (test_parse_amount_to_base) so drift is
 * caught on either side. Money never touches f64: display strings convert
 * to integer base units via digit strings + BigInt.
 */
export type AssetId = 'monero' | 'bobcoin';

export const ASSET_DECIMALS: Record<AssetId, number> = { monero: 12, bobcoin: 6 };
export const ASSET_TICKER: Record<AssetId, string> = { monero: 'XMR', bobcoin: 'BOB' };

/**
 * Convert a display-unit amount ("41.25") to integer base units using
 * digit strings only. Rejects empty, zero, negative, non-numeric,
 * over-precision (beyond the asset's decimals) and unsafe-range amounts —
 * each with a specific message the UI shows verbatim (desktop parity).
 */
export function parseAmountToBase(
  amount: string,
  asset: AssetId,
): { ok: true; base: number } | { ok: false; error: string } {
  const trimmed = amount.trim();
  if (!trimmed) return { ok: false, error: 'amount is empty' };
  if (trimmed.startsWith('-')) return { ok: false, error: 'amount must be greater than zero' };
  if (!/^\d*(\.\d*)?$/.test(trimmed)) return { ok: false, error: `amount '${trimmed}' is not a number` };
  const [wholeRaw, fracRaw = ''] = trimmed.split('.');
  const whole = wholeRaw === '' ? '0' : wholeRaw;
  const decimals = ASSET_DECIMALS[asset];
  if (fracRaw.length > decimals) {
    return { ok: false, error: `amount has more than ${decimals} decimal places (${asset === 'monero' ? 'XMR' : 'BOB'})` };
  }
  const frac = fracRaw.padEnd(decimals, '0');
  const digits = (whole + frac).replace(/^0+(?=\d)/, '');
  const base = BigInt(digits === '' ? '0' : digits);
  if (base === 0n) return { ok: false, error: 'amount must be greater than zero' };
  // The daemon wire format carries u64 as a JSON number; refuse rather
  // than let JS silently round a value it cannot represent exactly.
  if (base > BigInt(Number.MAX_SAFE_INTEGER)) {
    return { ok: false, error: 'amount exceeds the mobile client exact-integer range — use the desktop app for this size' };
  }
  return { ok: true, base: Number(base) };
}

/**
 * Base units -> display string, integer math only (no float division).
 * Honesty guard: rows created by OTHER clients (desktop) can carry u64
 * values beyond JS's exact-integer range; the JSON number arrives lossy,
 * so rendering it would fabricate an amount. Say so instead.
 */
export function formatBase(amountBase: number, asset: string): string {
  const decimals = ASSET_DECIMALS[(asset as AssetId) ?? 'monero'] ?? 12;
  if (!Number.isSafeInteger(amountBase)) {
    return `> ${Number.MAX_SAFE_INTEGER} base units (not exactly representable on mobile — open the desktop app)`;
  }
  const digits = String(Math.trunc(amountBase)).padStart(decimals + 1, '0');
  const whole = digits.slice(0, digits.length - decimals);
  const frac = digits.slice(digits.length - decimals).replace(/0+$/, '');
  return frac ? `${whole}.${frac}` : whole;
}
