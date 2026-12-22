// Surface-mode registry: the single source of truth for what is visible in
// which UI mode. See docs/ai/design/ui-parity.md for the full rationale.
//
// The governing directive: customer-facing surfaces show *competitor parity*
// by default — every element a comparable product (WhatsApp, Telegram,
// Signal, Discord, Slack, iMessage, Messenger) exposes appears in the same
// place with the same function. Everything where OmniCore goes beyond the
// competition (bridge deck, routing strategies, engine map, mesh, federation
// handover, daemon console, reputation, pre-keys, raw ledger detail) stays
// built and shipped but is tiered 'omni' — hidden until the user flips the
// switch. Parity mode is pure visibility gating: no feature is ever removed
// or stubbed, so the switch is instant and lossless.
//
// This file has a mirrored twin and the two are
// kept byte-identical by uiMode.test.mjs (same twin discipline as
// amounts.ts/brand.ts). Change both together.

export type SurfaceMode = 'parity' | 'omni';

export type ElementTier = 'parity' | 'omni';

export interface SurfaceElement {
  /** Stable id used by components to ask for visibility. */
  id: string;
  /** Human label — also the tooltip/description source. */
  title: string;
  /** 'parity' = shown in every mode; 'omni' = only when surface='omni'. */
  tier: ElementTier;
  /** Reference products that expose an equivalent element (survey refs). */
  competitors: string[];
  /** Purpose, phrased for user-facing help text. */
  purpose: string;
  /** Ordering weight within its region: lower = more prominent. */
  priority: number;
}

/**
 * The element registry. Tiering rule of thumb: if every reference messenger
 * shows it in the same place, it is 'parity' even when our implementation is
 * better (we can upgrade the innards later); if no competitor exposes it at
 * all, it is 'omni' — the "flip a switch and we also do much better" set.
 */
export const SURFACE_ELEMENTS: SurfaceElement[] = [
  // ---- Universal parity set (see ui-parity.md §2.7) ----
  { id: 'thread-list', title: 'Conversations', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'Unified conversation list: one row per person or group with avatar, last message, time, and unread state.', priority: 10 },
  { id: 'conversation', title: 'Conversation', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'Message thread with aligned bubbles, timestamps, and delivery receipts.', priority: 5 },
  { id: 'composer', title: 'Message composer', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'Write and send messages; attach files; send or request payment in the thread.', priority: 6 },
  { id: 'calls', title: 'Calls', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'Place and manage voice/video calls with the selected person.', priority: 40 },
  { id: 'contacts', title: 'Contacts', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'People list with search and add-contact.', priority: 20 },
  { id: 'payments', title: 'Payments', tier: 'parity', competitors: ['whatsapp', 'signal', 'imessage', 'messenger'], purpose: 'Send or request Monero/bobcoin in a conversation, with honest status rows.', priority: 30 },
  { id: 'settings', title: 'Settings', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'Profile, notifications, privacy, and appearance configuration.', priority: 90 },
  { id: 'receipts', title: 'Delivery receipts', tier: 'parity', competitors: ['whatsapp', 'signal', 'imessage', 'messenger'], purpose: 'Sent/delivered/confirmed state for every message and payment.', priority: 15 },
  { id: 'unread', title: 'Unread indicators', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'Unread markers on conversations and navigation.', priority: 18 },
  { id: 'groups', title: 'Groups', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal', 'discord', 'slack', 'imessage', 'messenger'], purpose: 'Group conversations with member lists and posting.', priority: 35 },
  { id: 'threads', title: 'Threads / replies', tier: 'parity', competitors: ['slack', 'discord', 'telegram'], purpose: 'Side discussions linked to a parent message with quoted preview (engine reply_to_message_id).', priority: 22 },
  { id: 'pins', title: 'Pinned conversations', tier: 'parity', competitors: ['whatsapp', 'telegram', 'signal'], purpose: 'Fast-access pinned grid in engine pin order (thread_pins).', priority: 12 },
  { id: 'disappearing-timers', title: 'Disappearing timers', tier: 'parity', competitors: ['signal', 'whatsapp', 'telegram'], purpose: 'Per-thread TTL chip; engine stamps expires_at and prunes on read.', priority: 24 },
  { id: 'stories', title: 'Stories / status', tier: 'parity', competitors: ['whatsapp', 'instagram', 'messenger'], purpose: 'Ephemeral 24h strip; engine stories table enforces expiry on read.', priority: 26 },
  { id: 'layout-variants', title: 'Layout variants', tier: 'parity', competitors: ['whatsapp', 'signal', 'discord'], purpose: 'Nav/row/composer geometry switch (layoutVariant) — same handlers and state, shape only.', priority: 28 },

  // ---- OmniCore-only: hidden behind the switch in parity mode ----
  { id: 'bridge-deck', title: 'Bridge deck', tier: 'omni', competitors: [], purpose: 'Per-protocol bridge status, priority order, latency, diagnostics, and probing.', priority: 100 },
  { id: 'routing-profiles', title: 'Routing profiles', tier: 'omni', competitors: [], purpose: 'Choose the multipath routing strategy (optimal cascade, hedged racing, confirmed receipt, …).', priority: 101 },
  { id: 'engine-map', title: 'Engine capability map', tier: 'omni', competitors: [], purpose: 'Full inventory of engine features with exact engine symbols for auditing.', priority: 110 },
  { id: 'activity-ledger', title: 'Activity ledger', tier: 'omni', competitors: [], purpose: 'Live engine event log: dispatch, fallback, sync, probe, daemon events.', priority: 105 },
  { id: 'mesh', title: 'Mesh networking', tier: 'omni', competitors: [], purpose: 'Device-to-device relay channels and LAN peer discovery.', priority: 112 },
  { id: 'federation-handover', title: 'Federation handover', tier: 'omni', competitors: [], purpose: 'Migrate group channels across bridge networks with signed handover.', priority: 113 },
  { id: 'daemon-console', title: 'Daemon console', tier: 'omni', competitors: [], purpose: 'Headless engine daemon status and event-channel subscription.', priority: 111 },
  { id: 'reputation', title: 'Reputation & anti-spam', tier: 'omni', competitors: [], purpose: 'Per-peer trust scoring and anti-spam controls.', priority: 114 },
  { id: 'prekeys', title: 'Pre-key management', tier: 'omni', competitors: [], purpose: 'Generate and consume one-time pre-keys for offline handshakes.', priority: 115 },
  { id: 'identity-cards', title: 'Identity card internals', tier: 'omni', competitors: [], purpose: 'Export/import signed identity cards and QR pairing payloads.', priority: 116 },
  { id: 'backup-controls', title: 'Backup internals', tier: 'omni', competitors: [], purpose: 'Create and verify encrypted chunked backups.', priority: 117 },
  { id: 'transport-telemetry', title: 'Transport telemetry', tier: 'omni', competitors: [], purpose: 'Tor/protocol transport detail beyond a simple on/off.', priority: 118 },
  { id: 'payment-ledger-detail', title: 'Payment ledger detail', tier: 'omni', competitors: [], purpose: 'Raw ledger rows with txids, confirmation depth, and polling controls.', priority: 119 },
];

/** Registry lookup used by isElementVisible; unknown ids are visible in every mode (safe default). */
export function elementById(id: string): SurfaceElement | undefined {
  return SURFACE_ELEMENTS.find((e) => e.id === id);
}

/**
 * Visibility rule: parity-tier elements are always visible; omni-tier
 * elements only in omni mode. Unknown ids default to visible so a typo can
 * never silently hide a feature (honesty over cleverness).
 */
export function isElementVisible(id: string, mode: SurfaceMode): boolean {
  const el = elementById(id);
  if (!el) return true;
  return el.tier === 'parity' || mode === 'omni';
}

/** All elements visible in the given mode, in prominence order. */
export function visibleElements(mode: SurfaceMode): SurfaceElement[] {
  return SURFACE_ELEMENTS.filter((e) => isElementVisible(e.id, mode)).sort((a, b) => a.priority - b.priority);
}

/** Elements hidden in the given mode (the "flip a switch" set when mode=parity). */
export function hiddenElements(mode: SurfaceMode): SurfaceElement[] {
  return SURFACE_ELEMENTS.filter((e) => !isElementVisible(e.id, mode));
}

/**
 * Resolve the surface mode from a page URL query string. Explicit param wins
 * over everything (deep links, QA runs, white-label demos); anything else
 * falls back to 'parity' — the competitor-equal default.
 */
export function surfaceFromLocation(search: string): SurfaceMode {
  const m = /[?&]surface=(parity|omni)\b/.exec(search || '');
  return m && m[1] === 'omni' ? 'omni' : 'parity';
}

/** The switch: toggle between the two modes. */
export function nextSurface(mode: SurfaceMode): SurfaceMode {
  return mode === 'parity' ? 'omni' : 'parity';
}

/** Storage key for the persisted preference (localStorage / AsyncStorage). */
export const SURFACE_STORAGE_KEY = 'omnicore.surface';
