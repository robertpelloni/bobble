// White-label brand token layer — docs/ai/design/ui-parity.md §4.
//
// Roles only, never raw brand values in component code. Layout and function
// stay mode-governed (uiMode.ts); branding is a token overlay applied to
// BOTH parity and omni modes, so a white-labeled build keeps the parity
// layout byte-identical and only re-colors and re-names.
//
// This file has a mirrored twin and the two are
// kept byte-identical by brand.test.mjs (same twin discipline as
// uiMode.ts/amounts.ts). Change both together.
//
// Platform-free on purpose: no DOM, no React Native, no Node APIs — pure
// token resolution. Web applies tokens via CSS custom properties (see
// omnicore-ui/ui/src/index.css :root); mobile applies them via StyleSheet
// values at the call site. Component migration to these tokens is a
// follow-up; this cycle lands the registry + applier contract with zero
// visual change.

/** Brand token roles (§4). All strings; empty logo = flagship wordmark. */
export interface BrandTokens {
  name: string;
  logo: string;
  accent: string;
  accentContrast: string;
  surface: string;
  surface2: string;
  text: string;
  muted: string;
  bubbleOut: string;
  bubbleIn: string;
  radius: string;
  font: string;
}

/** Flagship defaults — must match the current parity appearance. */
export const DEFAULT_BRAND: BrandTokens = {
  name: 'OmniCore',
  logo: '',
  accent: '#7c3aed',
  accentContrast: '#ffffff',
  surface: '#0f172a',
  surface2: '#1e293b',
  text: '#e2e8f0',
  muted: '#94a3b8',
  bubbleOut: '#7c3aed',
  bubbleIn: '#1e293b',
  radius: '12px',
  font: 'system-ui, -apple-system, Segoe UI, Roboto, sans-serif',
};

/** CSS custom-property names for the web surface (index.css :root). */
export const BRAND_CSS_VARS: Record<keyof BrandTokens, string> = {
  name: '--brand-name',
  logo: '--brand-logo',
  accent: '--brand-accent',
  accentContrast: '--brand-accent-contrast',
  surface: '--brand-surface',
  surface2: '--brand-surface-2',
  text: '--brand-text',
  muted: '--brand-muted',
  bubbleOut: '--brand-bubble-out',
  bubbleIn: '--brand-bubble-in',
  radius: '--brand-radius',
  font: '--brand-font',
};

/**
 * Overlay a partial brand onto the flagship defaults. Unknown keys are
 * ignored; non-string values are ignored; empty strings are ignored except
 * for `logo` (empty logo = wordmark is a valid brand choice).
 */
export function resolveBrand(partial: unknown): BrandTokens {
  if (!partial || typeof partial !== 'object' || Array.isArray(partial)) return { ...DEFAULT_BRAND };
  const out: BrandTokens = { ...DEFAULT_BRAND };
  for (const key of Object.keys(DEFAULT_BRAND) as (keyof BrandTokens)[]) {
    const v = (partial as Record<string, unknown>)[key];
    if (typeof v !== 'string') continue;
    if (v === '' && key !== 'logo') continue;
    out[key] = v;
  }
  return out;
}

/**
 * Parse a white-label brand JSON document into tokens, fail-closed:
 * anything that is not a plain object (bad JSON, arrays, scalars) yields
 * the flagship defaults — a branded build never renders half a theme.
 */
export function brandFromJson(doc: unknown): BrandTokens {
  return resolveBrand(doc);
}

/** Render tokens as CSS custom-property declarations for `:root` / `:host`. */
export function brandCssVars(brand: BrandTokens): Record<string, string> {
  const out: Record<string, string> = {};
  for (const key of Object.keys(BRAND_CSS_VARS) as (keyof BrandTokens)[]) {
    out[BRAND_CSS_VARS[key]] = brand[key];
  }
  return out;
}
