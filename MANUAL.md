# OmniCore User Manual (v1.20.27)

One page. Everything is on it — there are no other dashboard pages to find.

## The page, in order of value

> **Surface modes (v1.20.18):** the dashboard opens in **Parity** mode —
> exactly the feature set competing messengers show (chats, calls, settings,
> payments), proving feature-for-feature equality. The **Surface** button in
> the header (or **Ctrl+Shift+O**, or `?surface=omni`) flips to **Omni** mode,
> which reveals the full power set — the bridge deck, routing profiles,
> engine map, mesh, daemon console, and payment-ledger detail below. Nothing
> is ever removed: parity only hides the machinery competitors have no
> equivalent for. The mobile app has the same switch in Settings → Interface
> (its Bridges tab appears only in Omni mode). See
> `docs/ai/design/ui-parity.md` for the competitor-element map behind this.

1. **Conversation (center)** — Pick a person on the left, type, **Send**. The label above the input shows `Send via` (primary network), `Fallback` (automatic backup network), and the active **Routing profile**. A network tag on each message shows what actually carried it, including the profile that delivered it; failed sends are queued in the offline outbox instead of being lost. **Attach** records a file (up to 2 MiB) into the encrypted attachments store with its SHA-256 hash, linked to the conversation and restored on launch; attached files appear as chips above the composer.
2. **People (left)** — One card per person across all their networks (Signal, Matrix, Discord, Simplex, Tox, iMessage, SMS, Nostr), with a **Trust** badge (Neutral/Vetted/Trusted/Untrusted/Blacklisted + score; successful deliveries build trust). Search by name or network. **+ Person** creates a unified contact — choose the primary network (tried first) and fallback (tried automatically on timeout/failure).
3. **Bridges (right, top)** — One row per network connection with live status, latency, and fallback priority (lower tries earlier). **Connect/Disconnect** probes the real bridge transport (`initialize`/`disconnect`) and reports the true state — with no live transport yet, enabling reports `Offline` with the reason instead of pretending; **Probe all** runs real heartbeat probes against degraded circuits and reports recoveries; **Diagnose** evaluates accumulated routing metrics (attempts, latency, circuit state, anomalies such as latency spikes or never-attempted bridges). Routing metrics persist across sends for the life of the app.
4. **Routing (right, middle)** — Choose how delivery behaves: *Optimal cascade* (default, health+latency ordered), *Hedged racing* (parallel, fastest wins), *Confirmed receipt* (waits for signed acknowledgement), *Exact-once*, *Canary drop detection*, *Percentile bounded*, *Bandwidth throttled*, *Cost & QoS*, *Penalty weighted*, *Adaptive retry*. The selected profile genuinely executes on every send, and your choice is remembered across restarts.
5. **Activity (right, bottom)** — The live ledger: dispatches with the delivering network and profile, trust updates, outbox queue/retry/drop events, group posts, bridge handovers, mesh attaches, call start/end, database and daemon events. Check here first when anything seems stuck.
6. **Security & privacy (bottom left)** — Your identity fingerprint (share it so contacts can verify you), signature status, storage/session encryption, **Tor On/Off**, **Export identity card (JSON)** and **QR payload** for pairing another device, **Import identity card** (paste a contact's QR payload or identity JSON; the signature is verified and the contact is added to People — tampered cards are rejected), **Generate pre-keys / Consume one** (publish one-time prekeys for offline encrypted handshakes; each is spent exactly once), and **Create backup / Verify backup**: an encrypted snapshot of contacts, messages, and settings using ChaCha20-Poly1305 AEAD (per-chunk nonces, SHA-256 checksums), keyed by `OMNICORE_DB_KEY`.
7. **Groups, mesh & calls (bottom middle)** — Federated group channels: **+ Group** creates one, the member picker adds people, the composer posts (recorded in the channel's causal history and broadcast to members), and each channel card can **Migrate** it to a different bridge with a signed handover (old bridge becomes fallback). **Call** starts a cross-protocol audio/video call to the selected person (primary → fallback bridge) with **End call** per active call. Mesh peers can be attached (BLE / Wi-Fi Direct / UDP Broadcast) to the local mesh daemon; peer counts, queued forwards, and seen packets are live. Native Bluetooth/Wi-Fi hardware drivers are not built yet, and the panel says so. **Discover LAN peers** broadcasts a beacon on UDP 47654 and lists OmniCore peers heard on the local network (unauthenticated announcements — verify people via identity cards before trusting them).
8. **Engine & system (bottom right)** — Device telemetry and appliance policy, the **offline outbox** (real queued count; **Retry outbox** re-runs ready messages through the active profile with backoff, dropping after 5 attempts), the daemon endpoint (`ws://127.0.0.1:18765`) with a channel **Subscribe** control for event notifications, and the complete engine capability map. Filter by area to audit exactly what the Rust engine implements — each row names its source symbol.

Every heading and most controls have a **? tooltip** — hover or keyboard-focus it for a plain-language explanation.

## Payments (Monero + bobcoin)
Pay or request money inside any conversation via the **Pay / Request**
button next to Attach:

- **Send payment** moves real value through the wallet backends: Monero
  (XMR) via `monero-wallet-rpc` (keys stay in the wallet process), bobcoin
  (BOB) via the bobcoin-consensus node (experimental — no live chain, no
  economic value; blocks are Ed25519-signed locally).
- **Request payment** records a request in the ledger; no funds move.
- Every outcome — success AND failure — lands in the encrypted payment
  ledger with the exact backend error. If a wallet is down you will see
  the real reason (e.g. "monero-wallet-rpc not reachable at …"), never a
  fake balance or invented txid.
- Amounts are entered in display units (XMR / BOB) and converted to exact
  integer base units (piconero / 1e-6 BOB); money never touches floating
  point. Memos stay in the local ledger (Monero has no on-chain memo).
- The **Payments & wallets** panel under Security & privacy shows live
  balances and receiving addresses per asset, with connected/not-reachable/
  not-configured states spelled out. Its **Check confirmations** button
  polls the wallet backends and advances sent payments to Confirmed once
  their txid is seen on-chain (Monero needs 10 confirmations); pending
  depths and not-found txids are reported honestly, never guessed.
- Payments are irreversible — double-check the recipient address.

## Persistence

Contacts, message history, settings (routing profile, Tor, bridge toggles), and group channels all persist in an encrypted SQLCipher database and are restored on launch. Set `OMNICORE_DB_KEY` for a real passphrase (the app warns in Activity when the default dev key is in use) and `OMNICORE_DB_PATH` to move the database file.

## Mobile

The Expo app mirrors conversations, all 8 bridge networks, and settings (daemon endpoint, Tor, identity, backup). It connects to the engine daemon over WebSocket when reachable and honestly reports "offline — messages stay on this device" when it is not.

## System tray

The native tray icon (created by Tauri) is always available, even with the window hidden: **left-click** shows the window; the menu offers **Show/Hide Dashboard**, **Pause/Resume Routing Workers**, **Probe Bridges**, **Quit Servers Only (keep window)**, and **Quit OmniCore & Servers**. The **Tray** button in the header mirrors the same menu inside the app. "Quit servers only" stops dispatch workers without closing the window; **Quit OmniCore & Servers** exits everything.

## If something seems stuck

1. Look at **Activity** — the newest event (`ROUTE_FAILED`, `OUTBOX_*`, `HEALTH_PROBE`, `DB_PERSIST_ERROR`) usually explains it.
2. Check **Bridges** and run **Diagnose** — is the person's primary network connected and its circuit closed?
3. Try **Probe all** to recover degraded circuits, then **Retry outbox** for queued messages; confirm the header says **Engine active** (not paused).
4. On Windows builds from source, SQLCipher needs `OPENSSL_DIR` set — the PowerShell launcher does this automatically (see `scripts/README.md`). Note the daemon uses port **18765** (8765 was already occupied on the reference machine).

### Daemon wire contract (v1.20.18 — derived from the serde enums in `server.rs`; drift-checked by `scripts/wire-contract-conformance.mjs`, live-checked by `scripts/daemon-commands.mjs`)

Requests are `{"type":"<Command>"}` or `{"type":"<Command>","payload":{…}}`;
responses are `{"status":"Ok","data":{"message","details"}}` or
`{"status":"Error","data":{"code","reason"}}` (reasons verbatim). Note the
asymmetry: requests tag on `type`, responses tag on `status`.

**Correlated envelope (v1.20.17):** any request may additionally carry a
top-level `id` (string or number, JSON-RPC style). The daemon echoes it
verbatim on the response frame — `Error` frames included, even when the
request failed to parse — so pipelined clients can match responses to
requests without trusting frame order. Requests without an `id` are
answered without one (pre-v1.20.17 clients see byte-identical frames), and
a non-string/number `id` (object, bool, array) is dropped, never reflected.

| Command | Payload fields | Notes |
|---|---|---|
| `GetStatus` | *(none)* | Liveness + bind info. |
| `GetIdentity` | *(none)* | `details`: `{unified_id, display_name, fingerprint, algorithm, verified}` — the daemon host's real Ed25519 card (fingerprint = public key). Errors honestly when no identity is attached (`set_identity` never called). |
| `GetWalletStatus` | *(none)* | `details`: `[{asset, connected, address, balance_base, unlocked_base, error}]`. |
| `GetPayments` | `thread_id?: i64` | `null`/omitted lists all rows, newest first. |
| `CheckPaymentConfirmations` | *(none — unit variant)* | Promotes `sent → confirmed`. **Gotcha:** sending `"payload":{}` is an error (`invalid type: map, expected unit`) — omit the field entirely. |
| `SubscribeEvents` | `channel_id?: string` | Omit for all channels; later events arrive as `{"status":"EventNotification","data":{event_type, payload}}`. |
| `SendPayment` | `asset` (monero\|bobcoin), `amount_base: u64`, `to`, `memo?` | Returns txid/block hash on real acceptance, verbatim backend error otherwise. |
| `CreatePaymentRequest` | `counterparty`, `asset`, `amount_base: u64`, `thread_id?`, `memo?` | No wallet interaction; row lands as `requested`. |
| `SendMessage` | `recipient_id`, `content`, `primary_protocol`, `fallback_protocol?` | Routes through the profile dispatcher. |
| `ReactToMessage` | `message_id: i64`, `emoji`, `author` | Toggle an emoji reaction on a stored message (parity tier — every reference messenger has reactions). Second identical call removes it. `details`: `{message_id, emoji, added, reactions: [{emoji, author}]}`. Errors `503` when no ledger is attached, `400` on an empty emoji. |
| `SendTyping` | `conversation_id`, `author`, `is_typing: bool` | Ephemeral typing signal (parity tier). In-memory only, 3s TTL, never persisted. Broadcasts `{event_type: "typing", payload: {conversation_id, author, is_typing}}` to sessions subscribed to `conversation_id`. `details`: `{conversation_id, author, is_typing, delivered}` (`delivered` = broadcast recipient count). |
| `GetTyping` | `conversation_id` | TTL-pruned list of who is typing now. `details`: `{conversation_id, typers: [author, ...]}`. |
| `SetMessageReply` | `message_id: i64`, `reply_to: i64` | Link a message as a reply (parity tier threads). `400` on self-reply; `500` with the verbatim store error when the parent is missing. `details`: `{message_id, reply_to, quoted_preview}`. Errors `503` when no ledger is attached. |
| `GetReplies` | `message_id: i64` | Direct replies to one message, oldest first. `details`: the reply rows. Errors `503` when no ledger is attached. |
| `SetThreadPin` | `thread_id: i64`, `pinned: bool` | Pin/unpin a thread for the fast-access grid. `details`: `{thread_id, pinned, pins: [{thread_id, pinned_at}]}` in grid order (most recent first). Errors `503` when no ledger is attached. |
| `GetPinnedThreads` | *(none — unit variant)* | Pinned threads in grid order, most recent first. `details`: `{pins: [{thread_id, pinned_at}]}`. Omit `payload` entirely (unit variant). Errors `503` when no ledger is attached. |
| `SetThreadTtl` | `thread_id: i64`, `disappear_after_secs?: i64` | Arm (`> 0`) or clear (`≤ 0`/null) a thread's disappearing-message timer; expired rows are pruned immediately so the next history read is clean. `details`: `{thread_id, disappear_after_secs, pruned}`. Errors `503` when no ledger is attached. |
| `CreateStory` | `author`, `content`, `mime?`, `ttl_secs?` (default 86400) | Post an ephemeral story (parity tier). `400` on empty author/content or non-positive ttl. `details`: `{id}`. Errors `503` when no ledger is attached. |
| `GetStories` | *(none — unit variant)* | Active (unexpired) stories, newest first; expired rows are pruned on read. Omit `payload` entirely (unit variant). `details`: the story rows. Errors `503` when no ledger is attached. |
| `SyncFederation` | `channel_id`, `since_clock: {peer: u64}` | Causal-history reconciliation. |
