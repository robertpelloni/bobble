# UI Parity & Innovation-Switch Design (customer-facing surfaces)

> **Directive (2026-12-09):** every customer-facing surface — web interface,
> web client, mobile app (wrapper or native), and white-labeled branded
> pages — must be **visually identical in layout and function** to
> comparable competing products **by default**. Everything where OmniCore
> already matches or beats the competition stays built and shipped but is
> **hidden by default**, revealed by a single switch ("flip a switch and we
> can also do much better"). This gives us (a) an instantly legible claim —
> "we do everything they do, in the shape they do it" — (b) a controlled
> way to evolve the interface by trying the *same element* in several
> competing styles and keeping what proves most efficient, and (c) an
> organizing principle for layout: order by importance/frequency, aim for
> ease, intuitiveness, effectiveness.

This document is the phase doc (`docs/ai/design/`) for that program. It
defines: the competitor element catalog (meaning, purpose, appearance,
function per element), the OmniCore parity mapping, the Parity/Omni surface
switch, the white-label brand token layer, and the layout-variant program.

---

## 1. The two surface modes

| Mode | Default | What it shows | Audience claim it supports |
| --- | --- | --- | --- |
| **Parity** (`surface=parity`) | **yes** | Exactly the element set and layout grammar of the reference competitor products — chat list, conversation, composer, calls, settings, payments. Nothing extra is visible. | "We do everything they do." |
| **Omni** (`surface=omni`) | no (switch) | Everything: parity elements PLUS the unique/advanced OmniCore surfaces (bridge deck, routing profiles, engine map, mesh, federation handover, daemon console, reputation, pre-keys, ledger with txids…). | "…and when we flip a switch, we do much more." |

Implementation contract:

- **No functionality is ever removed or stubbed** — parity mode is pure
  visibility gating. `uiMode.ts` is the single registry; components read
  visibility from it; hidden elements keep their code, tests and docs.
- The switch is exposed in three places so it is discoverable but never in
  the way: a settings toggle (persisted), a `?surface=omni` URL parameter
  (deep links, QA, white-label demos), and a keyboard shortcut
  (`Ctrl+Shift+O` desktop).
- White-labeling re-skins **both** modes; a branded build ships parity mode
  as its default face exactly like the flagship.

## 2. Competitor element catalog

Meaning / purpose / appearance / function for each element of each
reference product, and the OmniCore equivalent. "Parity" = visible in
parity mode; "Omni" = hidden by default. (Descriptive survey of functional
layout patterns, compiled from public product documentation and observed
UI behavior; all OmniCore implementations are our own.)

### 2.1 WhatsApp (reference: mobile + web)

| Element | Meaning & purpose | Appearance | Function | OmniCore equivalent | Tier |
| --- | --- | --- | --- | --- | --- |
| Chat list w/ filter chips (All/Unread/Groups) | Inbox triage | Rows: avatar, name, preview, time, unread pill; chips above | Filter + open threads | People panel (unified contacts = better; chip filter added for parity) | Parity |
| Conversation bubbles | Read the thread | Sent right/accent-green, received left/white, tails, ticks | Render text/media | Conversation panel bubbles + protocol badge (badge = Omni-only detail) | Parity |
| Composer bar | Write & send | Pill input, emoji, attach, mic→send morph | Send/attach/voice | Composer with Attach / Pay (Pay is parity via WhatsApp-Pay precedent) | Parity |
| Top bar (back, name, call/video) | Context + calls | Title, avatar, call icons | Start calls | Conversation header + Call button | Parity |
| Read receipts (double ticks) | Delivery truth | ✓ / ✓✓ / blue ✓✓ | Reflect send state | Delivery status line (parity view), per-hop protocol detail in Omni | Parity |
| Status/Stories | Ephemeral sharing | Ring avatar rows | Post/view 24h | Not yet built (tracked in TODO) | Parity (future) |
| FAB new chat | Start conversation | Circular floating button | Open compose | "+ Person" (parity presentation) | Parity |
| Payments (WhatsApp Pay) | Send money in-thread | Pay row in attach sheet | Transfer funds | Pay/Request form + payment cards | Parity |
| Linked devices | Multi-device | Settings subpage | Pair devices | Identity QR / import card (Omni naming: "pair a device") | Parity |
| Storage & data, Account, Privacy, Chats settings | Configuration | Settings list | Preferences | SettingsScreen / Security panel (subset in parity) | Parity |

### 2.2 Telegram (reference: Android measured)

| Element | Meaning & purpose | Appearance | Function | OmniCore equivalent | Tier |
| --- | --- | --- | --- | --- | --- |
| Floating bottom tab bar (Chats/Contacts/Settings/Profile) | Root nav | Inset pill bar, accent pill on selection | Switch roots | Mobile tab bar (parity: chat/contacts/settings/profile) | Parity |
| Chat folder strip | List segmentation | Pill tabs + count badges above list | Filter by folder | Filter chips (folders = Omni variant) | Parity |
| Compose FAB + camera FAB pair | New chat / quick photo | Two stacked circles | Compose / camera | "+ Person" + attach | Parity |
| Bubbles w/ theme colors | Conversation | Outgoing accent/green, floating chrome capsules | Chat | Conversation bubbles | Parity |
| Channels / supergroups | Broadcast & communities | Channel rows, muted states | Read/broadcast | Groups & channels panel (parity: groups; federation handover = Omni) | Parity |
| Saved Messages, Cloud storage | Personal archive | Pinned row | Keep content | Attachments/backup (backup controls = Omni) | Parity |
| Secret chats | E2E option | Separate list | Ratchet chat | Our default is E2E — surfaced in parity as lock icon only | Parity |
| Theming engine | Personalization | Accent/bubble/wallpaper pickers | Re-skin | Brand token layer (same machinery as white-label) | Omni (ours is a white-label feature first) |
| Bots / Mini apps | Automation & apps | Attach-sheet rows | Invoke bots | Agent-facing daemon RPC (MCP-style) | Omni |
| Voice chats / livestreams | Live audio | Live room rows | Join stage | Calls (voice/video = parity; multi-protocol call gateway detail = Omni) | Parity |

### 2.3 Signal (reference: iOS + desktop measured)

| Element | Meaning & purpose | Appearance | Function | OmniCore equivalent | Tier |
| --- | --- | --- | --- | --- | --- |
| NavTabs rail (Chats/Calls/Stories/Settings) | Desktop root nav | 80px vertical rail, filled icon when active | Switch modes | Desktop nav (parity mode shows the same 4 roots) | Parity |
| Left pane (inbox/search/archive/compose helpers) | Thread management | Resizable, back button on drill-in | Find & open threads | People panel + search | Parity |
| Conversation view + safety numbers | Verified E2E | Bubbles, verification banner | Chat + verify | Conversation + fingerprint banner | Parity |
| Disappearing-message timer chip | E2E policy | Per-thread chip | Set TTL | Planned (TODO); placeholder chip in parity | Parity (future) |
| Typing bubbles, sticker/emoji, voice notes | Conversation affordances | Animated bubble, waveform | Communicate | Composer (voice note = TODO) | Parity |
| Calls tab + call screen | Telephony | Call log rows; in-call controls | Place calls | Calls panel | Parity |
| Stories tab | Ephemeral | Ring rows | Post/view | TODO (see WhatsApp) | Parity (future) |
| Payments (MobileCoin) | In-app payments | Pay row | Transfer | Pay/Request | Parity |
| Settings: Account/Privacy/Notifications/Chats/Help | Configuration | Standard list | Preferences | SettingsScreen | Parity |
| Sealed sender / relay / proxy | Privacy plumbing | Toggles in settings | Hide metadata | Tor toggle (parity: simple on/off) + transport telemetry (Omni) | Split |

### 2.4 Discord (reference: desktop 4-column)

| Element | Meaning & purpose | Appearance | Function | OmniCore equivalent | Tier |
| --- | --- | --- | --- | --- | --- |
| Server rail | Workspace switcher | 72px rail, squircle→circle hover | Switch servers | Omni: bridge/federation switcher; parity: hidden (competitor parity view is the 2-pane messenger shape, Discord parity variant tracked as layout variant `discord`) | Omni (variant) |
| Channel list w/ categories | Room nav | 240px column, # channels, pills | Open channels | Groups/channels list | Parity |
| Message stream (avatar-column grid) | Read chat | 40px avatar + content grid, hover highlight | Read/post | Conversation (message-row variant in layout program) | Parity |
| Member sidebar | Presence | 240px right column | See who's online | People panel (Omni: per-protocol presence) | Parity |
| Threads | Side discussions | Split pane | Branch convo | Planned (TODO) | Parity (future) |
| Voice channels / stage | Always-on audio | Channel rows w/ live dots | Drop in | Calls panel | Parity |
| Roles/permissions | Governance | Member popout | Manage | Planned (TODO) | Parity (future) |
| Activities / screenshare | Shared experiences | Stream tiles | Co-browse | Out of scope (TODO backlog) | Parity (future) |

### 2.5 Slack (reference: workspace sidebar)

| Element | Meaning & purpose | Appearance | Function | OmniCore equivalent | Tier |
| --- | --- | --- | --- | --- | --- |
| Home/DMs/Activity/Files/Later sidebar | Work nav | Icon rail + secondary sidebar | Switch views | Desktop nav (Activity = our Activity ledger, Omni default) | Split |
| Channels w/ sections | Team rooms | Collapsible sections | Organize | Groups/channels | Parity |
| Threads + reply pane | Async discussion | Side pane | Reply inline | Planned (TODO) | Parity (future) |
| Huddles | Quick audio | Header button | Start huddle | Calls (parity) | Parity |
| Reactions | Fast ack | Emoji row under message | React | Message reactions (v1.20.24: engine store + daemon RPC + web/mobile toggle) | Parity |
| Rich composer (format, attach, mention) | Structured msgs | Toolbar over input | Format | Composer (parity: attach + mention TODO) | Parity |
| Canvas / Lists / Workflows | Team artifacts | Tabs in channel | Collaborate | Out of scope (backlog) | Parity (future) |
| Search (messages/files/people) | Recall | Global search bar | Find anything | People search (parity); full-text message search (TODO) | Split |

### 2.6 iMessage + Messenger (reference: iOS measured)

| Element | Meaning & purpose | Appearance | Function | OmniCore equivalent | Tier |
| --- | --- | --- | --- | --- | --- |
| Pinned conversation grid | Fast access | 3-col grid of 84pt avatars | Jump to faves | Planned (TODO) | Parity (future) |
| Conversation rows (76pt) | Inbox | 52pt avatar, name, time, preview, chevron | Open thread | People rows (parity geometry) | Parity |
| Unread dots / badges | Attention | Blue dot + count | Triage | Unread indicators (TODO: counts) | Parity (partial) |
| Chat screen: glass top bar, blue/gray bubbles, tail hook | Conversation | 17pt text, 18pt corners, max 72% width | Chat | Conversation (bubble geometry matches) | Parity |
| Delivered/Read receipts | Truth | 11pt semibold under last | Confirm | Delivery status line | Parity |
| Typing indicator | Presence | 3-dot bubble | Announce typing | Planned (TODO) | Parity (future) |
| Compose (+) sheet: photos, stickers, audio, apps | Rich send | Sheet rows | Attach | Attach (parity); payment row (parity) | Parity |
| Effects / tapbacks / Memoji | Expression | Animations | React | Backlog | Parity (future) |
| Apple Pay / Meta Pay | Payments | Pay button in sheet | Transfer | Pay/Request | Parity |
| Safety/privacy settings | Trust | Settings list | Configure | SettingsScreen | Parity |

### 2.7 Cross-product summary

- **Universal parity set** (every competitor has it; parity mode must show
  it in the conventional place): thread list, conversation with aligned
  bubbles + receipts, composer with attach/emoji/voice affordances,
  calls, contacts, search, settings, in-thread payments, unread state.
- **Conventional detail geometry**: list rows = avatar + name + preview +
  time + unread marker; conversation = top bar (name/avatars/call) +
  bottom-anchored bubbles + fixed composer; desktop = 2- or 3-pane with
  the thread center; mobile = push/pop stack with bottom tab bar.
- **OmniCore-only** (hidden in parity, one switch away): bridge deck,
  routing-profile picker (23 strategies), per-bridge priority/latency
  controls, engine capability map with engine symbols, mesh attach +
  LAN discovery, federation channel handover/migration, daemon console +
  channel subscribe, reputation/anti-spam panel, pre-key generate/consume,
  identity card import/export internals, backup create/verify internals,
  ledger rows with txids and confirmation polling, Tor transport telemetry.

## 3. The surface-mode registry (`uiMode.ts`)

Single source of truth, twin copies for web and mobile (parity-tested like
`amounts.ts`):

```ts
export type SurfaceMode = 'parity' | 'omni';
export interface SurfaceElement {
  id: string;
  title: string;
  tier: 'parity' | 'omni';        // parity = shown always; omni = only in omni mode
  competitors: string[];          // which reference products expose an equivalent
  purpose: string;                // drives tooltips + docs
  priority: number;               // lower = more prominent (usage-frequency ordering)
}
```

API: `isElementVisible(id, mode)`, `visibleElements(mode)`,
`surfaceFromLocation(search)`, `nextSurface(mode)`. Default mode is
**parity**; `?surface=omni` overrides; persisted preference wins afterwards.

## 4. White-label brand token layer

Layout and function are mode-governed; branding is a token overlay applied
to both modes. Roles (never raw brand values in component code):

`--brand-name`, `--brand-logo`, `--brand-accent`, `--brand-accent-contrast`,
`--brand-surface`, `--brand-surface-2`, `--brand-text`, `--brand-muted`,
`--brand-bubble-out`, `--brand-bubble-in`, `--brand-radius`,
`--brand-font`. A white-labeled build supplies these values (from a brand
JSON), keeps the parity layout byte-identical, and only re-colors and
re-names. The theming machinery is the same one Telegram-style user
theming will use later.

## 5. Layout-variant program (learn by implementing twice)

The same element is implemented in several competing styles behind
`layoutVariant` so we can measure and learn:

| Element | Variants (named after reference) | Learning goal |
| --- | --- | --- |
| Root nav | `whatsapp` (bottom tabs) · `signal` (left rail) · `discord` (server rail) | Which nav costs the fewest taps for our heavier surface set |
| Thread list row | `whatsapp` (dense 3-col) · `imessage` (76pt airy) · `slack` (sectioned) | Density vs. scanability per audience |
| Message layout | `bubble` (WhatsApp/Signal) · `row` (Discord/Slack) | Bubble tails vs. thread rows for mixed media+money |
| Composer | `pill` (WhatsApp) · `toolbar` (Slack) · `capsule` (iMessage) | Discoverability of attach/pay/voice |

Rules: variants are layout-only (same handlers, same state, same honesty
contract); the parity default is the most mainstream variant; telemetry on
interaction cost (taps/time-to-send) feeds the ordering decisions; variants
may be promoted to default only with evidence.

## 6. Priority-ordering principles (apply to every variant)

1. Frequency first: most-used elements nearest the resting position
   (thumb zone on mobile, center column on desktop).
2. One primary action per region (send, new chat, call) — competitors
   converge on exactly one loud button per screen.
3. Progressive disclosure of *power*, not of *truth*: never hide status,
   receipts, or errors (honesty contract); hide machinery (bridge hops,
   strategy names) behind the switch.
4. Same goals, different ways: every competing layout we implement must
   achieve the identical task graph; only the path lengths differ — and
   those we measure.

## 7. Implementation status

- [x] Competitor element catalog (this doc).
- [x] `uiMode.ts` registry + visibility logic, web + mobile twins.
- [x] Web: parity gating of Omni sections (Bridges/Routing/Activity/Engine,
  mesh/federation/daemon controls, pre-key + backup internals), surface
  toggle in header + `?surface=omni` + `Ctrl+Shift+O`.
- [x] Mobile: parity gating (Bridge deck tab hidden in parity; daemon/
  advanced settings rows gated), toggle in SettingsScreen.
- [x] Node tests for gating logic + web/mobile twin parity.
- [ ] Competitor-parity geometry pass (rows/bubbles/composer measured
  match) — tracked in TODO.md.
- [ ] Layout-variant implementations (Section 5) — tracked in TODO.md.
- [ ] Brand token plumbing (Section 4) into Tailwind + RN styles — tracked
  in TODO.md.
- [ ] Parity elements currently missing (stories, threads,
  typing indicators, disappearing timers, pinned grid) — tracked in TODO.md.
  *(reactions shipped v1.20.24: engine `message_reactions` store + daemon
  `ReactToMessage` RPC + web/mobile toggle UI.)*
