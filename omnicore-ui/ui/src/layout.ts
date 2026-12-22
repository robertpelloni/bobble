// Layout-variant registry (ui-parity.md §5) — geometry only.
//
// Same handlers, same state, same honesty contract; only the shape changes:
// root nav (whatsapp/signal/discord), thread-row (whatsapp/imessage/slack),
// composer (pill/toolbar/capsule). Persisted under 'omnicore.layout'.
// This file is mirrored at omnicore-mobile/src/lib/layout.ts — change both
// together (same twin discipline as uiMode.ts/brand.ts).

export type LayoutNav = 'whatsapp' | 'signal' | 'discord';
export type LayoutRow = 'whatsapp' | 'imessage' | 'slack';
export type LayoutComposer = 'pill' | 'toolbar' | 'capsule';

export interface LayoutVariant {
  nav: LayoutNav;
  thread_row: LayoutRow;
  composer: LayoutComposer;
}

export const DEFAULT_LAYOUT: LayoutVariant = {
  nav: 'signal',
  thread_row: 'whatsapp',
  composer: 'pill',
};

const NAVS: LayoutNav[] = ['whatsapp', 'signal', 'discord'];
const ROWS: LayoutRow[] = ['whatsapp', 'imessage', 'slack'];
const COMPOSERS: LayoutComposer[] = ['pill', 'toolbar', 'capsule'];

export function normalizeLayout(partial: unknown): LayoutVariant {
  const p = (partial ?? {}) as Partial<LayoutVariant>;
  return {
    nav: NAVS.includes(p.nav as LayoutNav) ? (p.nav as LayoutNav) : DEFAULT_LAYOUT.nav,
    thread_row: ROWS.includes(p.thread_row as LayoutRow) ? (p.thread_row as LayoutRow) : DEFAULT_LAYOUT.thread_row,
    composer: COMPOSERS.includes(p.composer as LayoutComposer) ? (p.composer as LayoutComposer) : DEFAULT_LAYOUT.composer,
  };
}

export function layoutClass(kind: 'nav' | 'row' | 'composer', v: LayoutVariant): string {
  const cur = normalizeLayout(v);
  if (kind === 'nav') return `layout-nav-${cur.nav}`;
  if (kind === 'row') return `layout-row-${cur.thread_row}`;
  return `layout-composer-${cur.composer}`;
}
