// Node tests for the surface-mode registry (uiMode.ts). The web and mobile
// copies must stay byte-identical (parity discipline, same as amounts.ts) —
// test 1 enforces it by direct file comparison.
//
// Run: node --test omnicore-mobile/src/lib/uiMode.test.mjs

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  SURFACE_ELEMENTS,
  isElementVisible,
  visibleElements,
  hiddenElements,
  surfaceFromLocation,
  nextSurface,
  elementById,
} from './uiMode.ts';

const WEB_TWIN = new URL('../../../omnicore-ui/ui/src/uiMode.ts', import.meta.url);

test('web and mobile uiMode twins are byte-identical', () => {
  const mobile = readFileSync(new URL('./uiMode.ts', import.meta.url), 'utf8');
  const web = readFileSync(WEB_TWIN, 'utf8');
  assert.equal(mobile, web, 'uiMode.ts drifted between web and mobile — change both together');
});

test('default mode is parity and hides the omni set', () => {
  assert.equal(surfaceFromLocation(''), 'parity');
  assert.equal(surfaceFromLocation('?foo=1'), 'parity');
  assert.equal(surfaceFromLocation('?surface=parity'), 'parity');
  assert.equal(surfaceFromLocation('?surface=omni'), 'omni');
  // Malformed values must not accidentally unlock omni.
  assert.equal(surfaceFromLocation('?surface=OMNI'), 'parity');
  assert.equal(surfaceFromLocation('?surface='), 'parity');

  const hidden = hiddenElements('parity');
  assert.ok(hidden.length > 0, 'parity mode must hide the omni-only set');
  for (const el of hidden) assert.equal(el.tier, 'omni');
  // The flagship exclusives are all in the hidden set.
  for (const id of ['bridge-deck', 'routing-profiles', 'engine-map', 'daemon-console']) {
    assert.equal(isElementVisible(id, 'parity'), false, `${id} must be hidden in parity`);
    assert.equal(isElementVisible(id, 'omni'), true, `${id} must show in omni`);
  }
});

test('parity-tier elements are visible in every mode', () => {
  for (const el of SURFACE_ELEMENTS) {
    if (el.tier !== 'parity') continue;
    assert.equal(isElementVisible(el.id, 'parity'), true, `${el.id} visible in parity`);
    assert.equal(isElementVisible(el.id, 'omni'), true, `${el.id} visible in omni`);
  }
});

test('unknown element ids default to visible (never hide a feature by typo)', () => {
  assert.equal(isElementVisible('no-such-element', 'parity'), true);
  assert.equal(elementById('no-such-element'), undefined);
});

test('visibleElements is the registry minus hidden, in prominence order', () => {
  const vis = visibleElements('omni');
  assert.equal(vis.length, SURFACE_ELEMENTS.length, 'omni sees everything');
  const sorted = [...vis].map((e) => e.priority);
  assert.deepEqual(sorted, [...sorted].sort((a, b) => a - b), 'sorted by priority');

  const parityVis = visibleElements('parity');
  const parityHidden = hiddenElements('parity');
  assert.equal(parityVis.length + parityHidden.length, SURFACE_ELEMENTS.length);
  // Every registry entry names at least one purpose line (docs surface).
  for (const el of SURFACE_ELEMENTS) assert.ok(el.purpose.length > 10, `${el.id} needs a purpose`);
});

test('the switch toggles modes', () => {
  assert.equal(nextSurface('parity'), 'omni');
  assert.equal(nextSurface('omni'), 'parity');
});

test('registry sanity: unique ids, sane tiers and priorities', () => {
  const ids = new Set();
  for (const el of SURFACE_ELEMENTS) {
    assert.ok(!ids.has(el.id), `duplicate id ${el.id}`);
    ids.add(el.id);
    assert.ok(el.tier === 'parity' || el.tier === 'omni');
    assert.equal(typeof el.priority, 'number');
  }
});
