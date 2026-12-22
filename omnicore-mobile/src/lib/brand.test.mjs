// Node tests for the white-label brand token layer (brand.ts).
// The web and mobile copies must stay byte-identical (twin discipline,
// same as uiMode.ts) — test 1 enforces it by direct file comparison.
//
// Run: node --test omnicore-mobile/src/lib/brand.test.mjs

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  DEFAULT_BRAND,
  BRAND_CSS_VARS,
  resolveBrand,
  brandFromJson,
  brandCssVars,
} from './brand.ts';

const WEB_TWIN = new URL('../../../omnicore-ui/ui/src/brand.ts', import.meta.url);

test('web and mobile brand twins are byte-identical', () => {
  const mobile = readFileSync(new URL('./brand.ts', import.meta.url), 'utf8');
  const web = readFileSync(WEB_TWIN, 'utf8');
  assert.equal(mobile, web, 'brand.ts drifted between web and mobile — change both together');
});

test('flagship defaults cover every §4 role', () => {
  const roles = ['name', 'logo', 'accent', 'accentContrast', 'surface', 'surface2', 'text', 'muted', 'bubbleOut', 'bubbleIn', 'radius', 'font'];
  for (const role of roles) {
    assert.equal(typeof DEFAULT_BRAND[role], 'string', `${role} must be a string`);
    if (role !== 'logo') assert.ok(DEFAULT_BRAND[role].length > 0, `${role} default must be non-empty`);
  }
});

test('resolveBrand overlays one role and keeps the rest', () => {
  const out = resolveBrand({ accent: '#ff0000', name: 'Acme Chat' });
  assert.equal(out.accent, '#ff0000');
  assert.equal(out.name, 'Acme Chat');
  assert.equal(out.surface, DEFAULT_BRAND.surface);
  assert.equal(out.text, DEFAULT_BRAND.text);
});

test('resolveBrand ignores unknown keys, non-strings, and empty strings', () => {
  const out = resolveBrand({ accent: '', text: 42, nope: 'x', logo: '' });
  assert.equal(out.accent, DEFAULT_BRAND.accent, 'empty accent must fall back to default');
  assert.equal(out.text, DEFAULT_BRAND.text, 'non-string text must fall back to default');
  assert.equal('nope' in out, false, 'unknown keys must not leak into tokens');
  assert.equal(out.logo, '', 'empty logo (wordmark) is a valid brand choice');
});

test('brandFromJson is fail-closed on non-objects', () => {
  for (const bad of [null, undefined, 42, 'brand', [], true]) {
    assert.deepEqual(brandFromJson(bad), DEFAULT_BRAND, `${String(bad)} must yield flagship defaults`);
  }
  assert.equal(brandFromJson({ name: 'Acme' }).name, 'Acme');
});

test('brandCssVars emits one --brand-* property per role', () => {
  const vars = brandCssVars(DEFAULT_BRAND);
  assert.equal(Object.keys(vars).length, 12);
  assert.equal(vars['--brand-accent'], DEFAULT_BRAND.accent);
  assert.equal(vars['--brand-surface-2'], DEFAULT_BRAND.surface2);
  assert.equal(BRAND_CSS_VARS.accent, '--brand-accent');
});
