# OmniCore Handoff

Summarize everything learned during the session that was not obvious at the start. Document the entire session history, findings, structural shifts, and system memories.

## Session 2026-12-09 (v1.20.24) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Message reactions (task #30, parity gap)

**Shipped: emoji reactions end to end — the biggest universal parity gap from docs/ai/design/ui-parity.md is closed.** Engine: `message_reactions` table (PK (message_id, emoji, author), FK CASCADE), `Database::toggle_reaction` (second tap removes = parity semantics) and `get_reactions`; `ConversationMessage.reactions: Vec<MessageReaction>` with `serde(default)` so pre-reaction snapshots still parse. Daemon: `ReactToMessage {message_id, emoji, author}` RPC variant (11th request) with honest 400 on empty emoji and 503 when no ledger attached; wire contract three-way (server.rs + MANUAL.md + daemon-commands.mjs) green at 11 requests / 20 smoke cases. Desktop: `react_to_message` Tauri command — `db_*` messages toggle in SQLCipher (persisted), demo `msg_*` messages toggle in session memory; `MessageItem.reactions` flows through get_messages + restore. Web: reaction chips with counts + hover quick-react row on every bubble. Mobile: same chips + toggle in ConversationScreen.

**Findings:**
1. Adding a field to `MessageItem` breaks EVERY initializer — 4 silent ones in main.rs (outbox retry, attachment record, send path, a test) surfaced only under `cargo test -p omnicore-ui`.
2. `setPrimaryProto` was an unused React hooks setter (oxlint STOP finding) — the mobile screen never had a protocol picker. Fixed honestly: transport display is a constant with a comment (parity tier shows state, doesn't expose switching — competitors don't either).
3. The daemon smoke cases for reactions only hit error branches (empty emoji, missing fields) on purpose — a real toggle mutates the shared ledger; the engine unit test covers the toggle path instead.

**Verification:** engine 168/168 (new: reactions toggle + history), UI 24/24, web tsc clean, mobile 17/17 + tsc clean, wire-contract conformance green (11 requests), reality-audit green (empty ledger).

**Standing state:** bobble main (v1.20.24). No known theater. Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge + credentialled delivery proof), staged mainnet wallet-rpc, GitHub Actions billing (CI), muse.ai re-login. Remaining parity TODOs: stories, threads, typing indicators, disappearing timers, pinned grid, layout-variant program, brand tokens.

## Session 2026-12-09 (v1.20.23) — [pi coding agent in C:\Users\hyper\workspace\bobble] — 5-platform broadcast verification (task #29)

**Shipped: the "verified across 5 platforms" gap is closed — and the verification work caught a real bug.** New `test_mesh_relay_five_platform_deep_cascade` (mesh gateway cascades through 4 dead bridges before the 5th delivers) and `test_route_hedged_racing_across_five_platforms`. The racing test failed immediately against the real code: `route_hedged_racing` raced exactly TWO candidates regardless of `max_parallel_candidates` — the rest of the candidate chain was computed and then silently dropped ("both candidates failed" while a working bridge sat at position 5). The race loop now spawns every selected candidate (first immediate, rest after the hedge delay) and drains via `futures_util::future::select_all` in completion order: first success aborts the rest, failures record per-bridge metrics and the race continues.

**Findings:**
1. "Previously checked" in TODO.md meant nothing was verified — writing the test first is what surfaced the defect. The mock-transport test suite is real coverage for routing logic even though live-network delivery is still blocked on credentials.
2. The old two-candidate `tokio::select!` block was ~120 lines of duplicated primary/secondary handling; the N-candidate loop is shorter and handles all failures with a complete error list.
3. `futures_util` was already a dependency (select_all used for drain-in-completion-order) — no new deps needed.

**Verification:** engine 167/167 (both new tests pass), UI 24/24, reality-audit green (empty ledger), wire-contract conformance green. TODO.md:100 marked done with an honest caveat: mock transports verify routing logic, not live delivery.

**Standing state:** bobble main (v1.20.23). No known theater remains. Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge + the credentialled delivery proof), staged mainnet wallet-rpc, GitHub Actions billing (CI), muse.ai re-login.

## Session 2026-12-09 (v1.20.22) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Ratchet toy KDF + synthetic pre-keys retired (task #28)

**Shipped: the reality-audit ledger is now EMPTY — every known theater stand-in has been replaced with real cryptography.** `RatchetSession` chain stepping is real HMAC-SHA256 (msg_key = HMAC(chain, "msg"||counter), chain' = HMAC(chain, "next")) with HKDF-SHA256 domain-separated send/recv chain derivation from the handshake secret; the old wrapping_mul(31) byte mixer was invertible, so it gave no forward secrecy at all. `PreKeyBundle::generate_ephemeral_bundle` now takes the publisher's real `IdentityKeypair`, generates 32-byte getrandom one-time pre-keys (fail-closed), and Ed25519-signs the signed pre-key so peers can verify offline; `verify_signature()` is fail-closed and a swap-the-key test proves the binding. Desktop signs bundles with the persisted local identity key.

**Ledger retirements (theater removed, not re-allowed):** `ratchet-synthetic-prekeys`, `ratchet-toy-kdf`. The old patterns remain hard failures in reality-audit.mjs — if they reappear, the build fails. First green run with 0 documented AND 0 undocumented theater.

**Findings:**
1. hmac/hkdf 0.12 line pairs with the engine's sha2 0.10 (0.13 pulls digest 0.11/sha2 0.11 — a second hash stack in the tree for no benefit). Both were already in Cargo.lock as transitive deps.
2. `hex` was a transitive dep only — ratchet.rs now needs it directly (hex::encode for key material), so it became an explicit engine dependency.
3. The edit tool hit content-drift twice on reality-audit.mjs (escaped-quote regex `format!("` in oldText); a small Python line-splice (asserting the boundary lines first) is the reliable path when exact-match edits keep failing on regex literals.
4. node --test exit-1 with all-pass output = a grep in the pipeline failing (no match), not a test failure. Check the tail output before chasing ghosts.

**Verification:** engine 165/165 (new: bundle-signature-binds-identity-key), UI 24/24, mobile 17/17 + tsc clean, wire-contract conformance green (10 requests), reality-audit green with an empty ledger.

**Standing state:** bobble main (v1.20.22). No known theater remains in the tree. Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge), staged mainnet wallet-rpc, GitHub Actions billing (CI), muse.ai re-login.

## Session 2026-12-09 (v1.20.21) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Real Ed25519 for federation events + router receipts (task #27)

**Shipped: the "privkey_sim" signing theater is gone.** `ChannelEvent` and `FederatedChannelBridgeHandover` previously "signed" by FNV-1a-hashing the digest with a shared secret string — a forger who saw or guessed the string could mint events and bridge handovers. Both now sign the canonical payload with real Ed25519 (`IdentityKeypair`, RFC 8032), the canonical payload includes the signer public key (no key swaps), `verify_signature()` is fail-closed against the embedded key, and `verify_signature_for(expected)` is pinned verification — cross-key forgery and key-claim impersonation both fail in new tests.

**`FederationManager::handover_channel_bridge` now verifies against the expected signer's public key** (parameter was `privkey_sim`). Desktop `perform_handover` signs with the persisted `local_identity_keypair` — same key as the identity-card fingerprint — retiring the hardcoded `omnicore-local-handover-key-sim` constant and the "(signed, simulated key)" activity label.

**`DeliveryReceipt` signs all its fields** (nonce + recipient + protocol + timestamp; the old unkeyed hash covered only nonce+protocol so any recipient's delivery could be claimed). Pinned verification via `verify_signature_for`. `confirmed_receipt` profile signs with the local identity key standing in for the remote peer ack (labeled in code).

**Last two FNV-1a uses retired to SHA-256** (`PayloadIntegrityGuard::compute_digest` — was mislabeled "cryptographic checksum" — and the egress dedup key, where a collision could suppress a real send). No FNV-1a code remains outside removal-history doc comments.

**Findings:**
1. Content-drift on `federation.rs` edit #2 (the file had changed since last read) — re-read the exact block and rebuilt oldText from verbatim content; never resubmit a partially-applied edit batch.
2. `DeliveryReceipt::generate` gained a signer parameter — test call sites in BOTH engine (2) and UI (1) needed updating; the UI one only surfaces under `cargo test -p omnicore-ui`.
3. Tests now generate real keypairs via `IdentityKeypair::from_seed([N; 32])` — deterministic, no entropy dependency in tests.

**Verification:** engine 164/164, UI 24/24, mobile 17/17 + tsc clean, wire-contract conformance green (10 requests), reality-audit GREEN (0 undocumented theater; ledger unchanged: ratchet synthetic prekeys + toy KDF remain the known stand-in).

**Standing state:** bobble main (v1.20.21). Remaining known theater (ledgered): ratchet.rs synthetic pre-keys + toy KDF — retire with real X3DH/HKDF at the crypto milestone. Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge), staged mainnet wallet-rpc, GitHub Actions billing (CI), muse.ai re-login.

## Session 2026-12-09 (v1.20.20) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Real Ed25519 identity cards + daemon GetIdentity RPC

**Shipped: replaced the identity card's unkeyed toy-hash "signature" (anyone who saw a card could forge one — the UI claimed "the signature is verified") with real Ed25519 (RFC 8032, ed25519-dalek).** The fingerprint IS the real public key now. New `IdentityKeypair` (from_seed / generate via getrandom, fail-closed) + `sign_message`/`sign_challenge`; `verify_signature`/`verify_peer_handshake` verify against the embedded key (hex-parse errors fail closed). New test proves the old forgery attack dies: a signature made with a different seed never verifies against the claimed key.

**The desktop fingerprint is now stable across restarts:** the identity seed is generated from the OS CSPRNG and persisted in the SQLCipher key_store as `("identity", "local_user", "ed25519_seed")` (see `local_identity_keypair` in main.rs), cached in `AppState::identity_key`. Verified live: `GetIdentity` over `ws://127.0.0.1:18765` returns `fingerprint: 60b3-3b09-…-96ea`, `algorithm: ed25519`, `verified: true`.

**Daemon `GetIdentity` RPC** (10th request variant; MANUAL row + daemon-commands case added, wire-contract conformance green at 10/3/10/18). Errors honestly (`503 no identity attached`) when `set_identity` was never called — never a demo card. Mobile SettingsScreen now fetches it on mount: real fingerprint + verification note, or "Daemon unreachable" — the hardcoded demo fingerprint and fake .onion are gone. reality-audit ledger entry `mobile-placeholder-fingerprint` RETIRED (theater removed, not re-allowed).

**Findings:**
1. **`local_identity_card()` signature change cascaded** into tests (QR round-trip test + import tests used the old `(&str)` public-key API) — the compile errors surfaced only under `cargo test` for omnicore-ui, not `cargo clippy` on the lib alone. Always run the workspace test build after changing a public constructor.
2. **Live-smoke rig for the daemon:** `cargo run -p omnicore-ui` needs the Vite dev server on :1420 (`npm run dev` in omnicore-ui/ui) or the webview loads blank and `init_engine` never binds 18765. Two `cargo run` invocations fight over the build-dir file lock ("Blocking waiting for file lock") — kill the loser, don't stack runs.
3. **`ed25519-dalek = "2"` + `getrandom = "0.2"`** are the engine's only crypto deps needed for this; getrandom fails closed rather than degrading to time-based entropy for key material.

**Verification:** engine 164/164 (5 identity tests incl. forgery-resistance), UI 24/24, mobile 17/17 + tsc clean, wire-contract conformance green (10 requests), reality-audit green (2 documented ledger entries: ratchet synthetic prekeys + toy KDF remain — the ratchet is still the known stand-in), live daemon smoke FULL COVERAGE GREEN with `GetIdentity` PASS.

**Standing state:** bobble main (v1.20.20, this commit). Remaining known theater (ledgered): ratchet.rs synthetic pre-keys + toy KDF (retire with real X3DH/HKDF at the crypto milestone). Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge), staged mainnet wallet-rpc, GitHub Actions billing (CI), muse.ai re-login.

## Session 2026-12-09 (v1.20.18 + v1.20.19) — [pi coding agent in C:\Users\hyper\workspace\bobble] — UI parity program + reality-audit theater detector

**Shipped in two releases:**

- **v1.20.18 — UI parity program.** `docs/ai/design/ui-parity.md` catalogs every element of the seven reference messengers (WhatsApp, Telegram, Signal, Discord, Slack, iMessage, Messenger) mapped to OmniCore equivalents in a **Parity** tier (competitor-equal) and an **Omni** tier (machinery competitors lack). The surface switch shipped in web + mobile via `uiMode.ts` (byte-identical twins, `uiMode.test.mjs` 7 tests): parity default; header Surface button / Ctrl+Shift+O / `?surface=omni` flips web; Settings → Interface flips mobile (Bridges tab hidden in parity). Pure visibility gating — nothing removed or stubbed.
- **v1.20.19 — Reality audit (theater detector, IDEAS.md #2).** `scripts/reality-audit.mjs` (zero-dep) scans sources + living docs for: synthetic key material, toy KDFs, hardcoded fake display values, `Math.random` data fabrication, and skeleton-overclaim in living docs. Uses an **acknowledged-theater ledger**: documented theater stays green, undocumented theater fails the build. Wired into both test gates next to the wire-contract kit. First run caught a real overclaim (ROADMAP "System tray completed… probe bridges" naming skeleton bridges un-hedged) — corrected.

**Findings:**
1. **Build gotcha reconfirmed:** raw `cargo` on this Windows host needs `OPENSSL_DIR=C:\Program Files\OpenSSL-Win64` **plus** `OPENSSL_LIB_DIR=...\lib\VC\x64\MD` + `OPENSSL_INCLUDE_DIR` — plain `OPENSSL_DIR` alone is NOT enough on this OpenSSL-Win64 layout (import libs live under `lib\VC\x64\MD`, LNK1181 `libcrypto.lib` otherwise). The ps1 launcher already does this; raw bash sessions must export it.
2. **`cargo fmt` is not installed** on this toolchain (`rustup component add rustfmt` needed) — the fmt step of the gate is a no-op from bash; rustfmt-check was skipped, not passed.
3. **Lint noise pattern:** pi-lens reports untracked `.diff` scratch files and pre-existing inline-style/SafeAreaView patterns in mobile screens as informational advisories; they are not blockers and not introduced by current work. Distinguish advisory from STOP.
4. **glib advisory (Dependabot #44, medium):** Linux-only glib unsoundness via Tauri's GTK stack (`glib 0.18 ← atk ← gtk ← tray-icon/muda/tao ← tauri`). Not fixable without Tauri upstream moving to glib 0.20 — remains the single accepted advisory.

**Standing state:** bobble main (v1.20.19, this commit). Branches `dependabot-npm-merge-placeholder` and `jules-11301324765694309973-a802fcfe` verified empty vs main (nothing to merge). Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge), staged mainnet wallet-rpc (mainnet payment proof), GitHub Actions billing (CI), muse.ai re-login (the open tab shows the logged-out landing page — `?aymh_complete=1` is NOT a completed login).

## Session 2026-12-09 (v1.20.17) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Request-correlated RPC envelope + mobile daemon client queue fix

**Shipped: optional `id` correlation on the daemon wire envelope (echoed verbatim on every response frame, errors included), and fixed a FIFO queue-poisoning bug in the mobile `DaemonClient` that made every response after a single timeout resolve the wrong caller.** Full suites green: 163 engine tests (3 new correlated-envelope tests), 24 desktop, 6 mobile (`daemon.test.mjs` new), 4 amount tests; 18/18 live smoke cases on `ws://127.0.0.1:18765` including 4 new id-echo cases; wire-contract conformance kit still green (enum surface unchanged).

**Findings:**
1. **Mobile client bug (real, subtle):** `pending` stored wrapper closures but `indexOf(resolve)` searched for the raw resolver — always `-1`, so a timed-out request's queue slot was never removed and the NEXT response resolved the dead waiter while the live caller hung until its own timeout. After any timeout the queue was permanently desynced. Fixed by tracking `{resolve, reject}` records by identity; `id`-bearing responses resolve by request id directly.
2. **Envelope parse order matters:** `serde_json::from_str::<DaemonRequest>` on an adjacently-tagged enum does NOT reliably ignore unknown fields (the manual Deserialize impl rejects unexpected keys like `id`), so the id must be extracted from a `Value` first and STRIPPED before the enum sees the payload — do not "simplify" this back into a single `from_str` or no-`id` requests start erroring.
3. **Parse errors must answer in-band to echo `id`** — the old `Err` return could not carry the id, so a parse failure was unanswerable in a pipelined session. Now every input gets a `{"status":"Error","data":{…}}` frame.
4. `lcm_grep` (searching compacted session history) was used successfully mid-session to recover the wire-envelope scope decision — the technique works for finding prior decisions without re-deriving them.

**Standing state:** bobble main (v1.20.17, this commit), bobcoin `a1991135` unchanged (fuzz vectors valid), all suites green. Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge), staged mainnet wallet-rpc (mainnet payment proof), GitHub Actions billing (CI), muse.ai re-login (the open tab shows the logged-out landing page — `?aymh_complete=1` is NOT a completed login).

> **Correction (2026-11-19, v1.20.2 honesty pass):** the undated summary
> below predates several versions and overstates the bridges. Current
> truth: global version is in `VERSION.md` (**1.20.2**, not 1.0.4);
> skeleton bridges exist for 8 transports (incl. Nostr) but **none has a
> live transport** — as of v1.20.2 production bridges return errors
> instead of faking delivery, and mock transports exist only behind
> explicit `new_mock()` constructors for tests. Dated session entries
> further down are historical and their version/feature claims are
> as-of their dates.

- Project started with core Rust engine and workspace initialization.
- Core engine has a hardened SQLite + SQLCipher database schema built with rusqlite (documented in `omnicore-engine/SCHEMA.md`).
- SQLCipher pragmas include page size 4096, KDF iterations 256000, and strict foreign key checks.
- Protocol bridge skeletons exist across 7 distinct transports (none has a live transport — see correction note at top):
  - Matrix (`matrix-sdk`)
  - Signal (`signald` IPC)
  - Discord (`serenity`)
  - SimpleX Chat (`simplex.rs` queue broker)
  - Tox DHT (`tox.rs` P2P transport)
  - SMS Cellular Modem (`sms.rs` AT serial driver)
  - iMessage Relay (`imessage.rs` BlueBubbles/AppleScript)
- Bridge integration layer (`omnicore-engine/src/router.rs`) contains `BridgeRegistry` and `MultipathRouter` executing sequential fallback cascades.
- Decentralized multi-party federation implemented in `omnicore-engine/src/federation.rs` with causal vector clocks.
- Client-side zero-knowledge encrypted cloud backup provider implemented in `omnicore-engine/src/backup.rs`.
- Decentralized identity card export and signature verification implemented in `omnicore-engine/src/identity.rs`.
- Censorship resistance and privacy layer implemented in `omnicore-engine/src/tor.rs` via SOCKS5 proxy routing and v3 .onion hidden service endpoint validation.
- Offline outbox queue with exponential backoff and forward secrecy ratchet state advancement implemented in `omnicore-engine/src/outbox.rs`.
- Local P2P discovery layer implemented in `omnicore-engine/src/discovery.rs` for LAN peer announcements and zero-server sync.
- VoIP and calling module implemented in `omnicore-engine/src/call.rs` for cross-protocol WebRTC signaling and SDP negotiation.
- Hardware appliance telemetry implemented in `omnicore-engine/src/telemetry.rs` for 24/7 battery and power monitoring.
- The desktop shell was expanded using Tauri v2, incorporating native system tray menus, status indicators, and background server termination commands.
- The desktop frontend UI was completely redesigned and consolidated into a high-value single-page multi-pane interface in React 19 + TypeScript + TailwindCSS.
- Cross-platform mobile shell established in `omnicore-mobile/` using React Native / Expo, providing on-device conversation feeds, transport tags, and bridge telemetry.
- Automation scripts were created in `scripts/`: `build.sh`, `test.sh`, `dev.sh`, `run.sh`.
- Global version is governed by `VERSION.md` (1.20.2 as of the 2026-11-19 honesty pass; this line previously said 1.0.4, 16 versions stale).
- Silent Delivery Drop Canary Detector: Implemented `CanaryDropDetector` and `MultipathRouter::route_with_canary_drop_detection` in `omnicore-engine/src/router.rs` to detect unacknowledged packet drops and blackholed bridges before standard timeouts expire.
- Dynamic Latency Window & Percentile-Bounded Routing: Implemented `RouteLatencyEstimator` and `MultipathRouter::route_with_percentile_bounded_cascade` in `omnicore-engine/src/router.rs` to compute historical p50/p95 latency envelopes and eliminate tail latency stalls.
- Multi-Party Delivery Ledger: Implemented `FederatedDeliveryLedger` and `FederationManager::broadcast_event_with_delivery_ledger` in `omnicore-engine/src/federation.rs` to track member receipts across multi-bridge mesh relays and avoid duplicate transmissions during selective retries.
- Route Dispersal Balancer: Implemented `RouteDispersalBalancer` and `MultipathRouter::route_with_dispersal_balancing` in `omnicore-engine/src/router.rs` rotating egress across healthy bridges to eliminate socket exhaustion and rate-limiting.
- Federated Channel Dynamic Bridge Handover: Implemented `FederatedChannelBridgeHandover`, `handover_channel_bridge`, and `broadcast_event_with_bridge_handover` in `omnicore-engine/src/federation.rs` enabling decentralized group channel bridge migrations.
- Circuit Auto-Reset & Backoff Decay: Implemented `decay_trips_if_stable`, `rehabilitate_stable_circuits`, and `route_with_rehabilitated_circuits` in `omnicore-engine/src/router.rs` decaying consecutive trip penalties on stable candidate bridges.
- Bandwidth Quota & Traffic Shaper: Implemented `RouteBandwidthShaper` and `MultipathRouter::route_with_bandwidth_throttled_cascade` in `omnicore-engine/src/router.rs` enforcing per-transport sliding-window byte quotas and cascading upon budget exhaustion.
- Cross-Protocol Route Cost & QoS Optimizer: Implemented `RouteCostOptimizer` and `MultipathRouter::route_with_cost_and_qos_optimization` in `omnicore-engine/src/router.rs` balancing financial cost, battery drain profiles, and low-latency transport modes.
- Multi-Bridge Active Health Probing: Implemented `BridgeHeartbeatProber` and `probe_and_recover_circuits`, `route_with_active_health_probing` in `omnicore-engine/src/router.rs` proactively probing open and half-open bridges to test recovery and transition circuits back to `Closed`.
- Multi-bridge egress deduplication ledger and exact-once delivery (`EgressDeduplicationLedger`, `route_with_exact_once_deduplication`) added in `omnicore-engine/src/router.rs`.
- Latency anomaly spike filtering and damped cascade routing (`RouteAnomalyFilter`, `route_with_anomaly_damped_cascade`) added in `omnicore-engine/src/router.rs`.
- Bridge concurrency permit bounding and saturation fallback (`BridgeConcurrencyGuard`, `route_with_concurrency_bounded_cascade`) added in `omnicore-engine/src/router.rs`.
- Cryptographic delivery receipt confirmation and silent drop cascading (`route_with_confirmed_receipt`) added in `omnicore-engine/src/router.rs`.
- Asymmetric network partition resilient broadcasting (`broadcast_event_with_partition_resilience`) added in `omnicore-engine/src/federation.rs`.
- Cross-protocol content transcoding and format sanitization (`PayloadContentTranscoder`, `route_with_transcoding_cascade`) added in `omnicore-engine/src/router.rs`.
- Nostr censorship-resistant relay bridge (`NostrBridge`) added in `omnicore-engine/src/bridges/nostr.rs`.
- Cross-protocol packet fragmentation and MTU adaptation (`PayloadFragmenter`, `route_with_fragmentation_adaptive_cascade`) added in `omnicore-engine/src/router.rs`.
- Store-and-forward mesh relay bridge gateway adapter (`MeshRelayBridgeAdapter`) added in `omnicore-engine/src/mesh.rs`.
- Cross-protocol address book translation (`CrossProtocolAddressBook`) and unified contact routing (`route_unified_message`) added in `omnicore-engine/src/router.rs`.
- Penalty-weighted candidate selection (`select_penalty_weighted_route`) and cascade routing added in `omnicore-engine/src/router.rs`.
- High-throughput batch event broadcasting (`broadcast_batch_events_via_router`) with rate-limiting and stress testing added in `omnicore-engine/src/federation.rs`.
- Flapping network resilience (`route_with_flapping_resilience`) and exponential circuit cooldown backoff added in `omnicore-engine/src/router.rs`.
- Adaptive multi-pass fallback retry router (`route_with_adaptive_fallback_retry`) added in `omnicore-engine/src/router.rs`.
- Multi-bridge mesh relay hedged broadcast (`broadcast_event_via_hedged_racing`) added in `omnicore-engine/src/federation.rs` with multi-platform stress test across 5 bridges.
- Hedged multi-path racing router (`route_hedged_racing`) and dynamic circuit cooldown jitter implemented in `omnicore-engine/src/router.rs`.
- Hardware video decoder pipeline with IDR synchronization (`HardwareVideoDecoder`) added in `omnicore-engine/src/call.rs`.
- Replay attack protection with nonce caching (`NonceReplayCache`) added in `omnicore-engine/src/router.rs`.
- Hardware video encoder abstraction with automatic software fallback (`HardwareVideoEncoder`) added in `omnicore-engine/src/call.rs`.
- Video spatial downsampling and RGBA to Planar I420 conversion (`VideoColorConverter`) added in `omnicore-engine/src/call.rs`.
- Zero-copy video frame pool and buffer reclamation (`VideoFramePool`) added in `omnicore-engine/src/call.rs`.
- Cryptographic payload digest integrity verification (`PayloadIntegrityGuard`) added in `omnicore-engine/src/router.rs`.
- End-to-end encrypted screen sharing pipeline (`ScreenSharePipeline`) added in `omnicore-engine/src/call.rs`.
- Video simulcast layer adaptation and temporal resolution switching (`VideoSimulcastController`) added in `omnicore-engine/src/call.rs`.
- Starvation prevention and dynamic candidate probing added in `omnicore-engine/src/router.rs`.
- Real-time bridge health monitoring and anomaly detection (`BridgeHealthMonitor`) added in `omnicore-engine/src/telemetry.rs`.
- Dynamic audio bit-rate scaling and frame duration adaptation (`BitrateController`) added in `omnicore-engine/src/call.rs`.
- `IMessageBridge` and `SmsBridge` reliability hardening and iMessage-to-SMS fallback tests added in `omnicore-engine`.
- Mesh cache pruning and `MeshTransportDaemon` multi-channel forwarding added to `omnicore-engine/src/mesh.rs`.
- RTP Jitter Buffer and Packet Loss Concealment (PLC) added to `omnicore-engine/src/call.rs`.
- Optimal cascade routing with circuit-breaker bypass and real-time metric updates added to `omnicore-engine/src/router.rs`.
- Cross-protocol call and media gateway aggregation between WebRTC, Matrix VoIP, and Discord added to `omnicore-engine/src/call.rs`.
- Multi-hop store-and-forward mesh packet routing, loop detection, and deduplication added to `omnicore-engine/src/mesh.rs`.
- Milestone 6 multi-hop mesh propagation, hop decrementing, and neighbor peer caching added to `omnicore-engine/src/discovery.rs`.
- Milestone 6 compute module hardware appliance failovers and safe shutdown logic added to `omnicore-engine/src/telemetry.rs`.
- Milestone 5 production hardening completed, establishing Milestone 6 on ROADMAP.md.
- WebSocket event broadcasting with channel-subscription filtering added to `omnicore-engine/src/server.rs`.
- Circuit breaker state machine and timeout avoidance added to `omnicore-engine/src/router.rs`.
- Multi-protocol adaptive latency routing and dynamic bridge health reordering implemented in `omnicore-engine/src/router.rs`.
- Tox-to-SMS and SimpleX-to-Matrix fallback cascades tested in `omnicore-engine/src/router.rs`.
- Ratchet session SQLCipher persistence and ephemeral pre-key generation implemented in `omnicore-engine/src/ratchet.rs`.
- 4-node multi-bridge mesh broadcast integration test added to `omnicore-engine/src/federation.rs`.
- Matrix and Discord protocol bridge reliability and retry loops hardened in `omnicore-engine/src/bridges/`.
- Root README.md thoroughly updated with comprehensive architecture diagrams, SQLCipher schema, and script guides.
- Federated event router delivery gateway implemented in `omnicore-engine/src/federation.rs`.
- Milestone 4 completed with multi-target bundling automation in `scripts/bundle.sh`.
- Decentralized QR identity card pairing and mutual handshake verification added to `omnicore-engine/src/identity.rs`.
- Multi-platform federated message delivery and delta synchronization test added to `omnicore-engine/src/federation.rs`.
- Multi-tier protocol cascade fallback testing and BridgeRegistry query inspection added to `omnicore-engine/src/router.rs`.
- Decentralized key ratchets and pre-key bundles implemented in `omnicore-engine/src/ratchet.rs`.
- End-to-end WebSocket IPC daemon server implemented in `omnicore-engine/src/server.rs`.
- Cryptographic event signatures and tamper verification added to `omnicore-engine/src/federation.rs`.
- Mobile shell settings screen implemented in `omnicore-mobile/src/screens/SettingsScreen.tsx` wired into `omnicore-mobile/App.tsx`.
- Reputation & Anti-Spam engine implemented in `omnicore-engine/src/reputation.rs` with sliding-window rate limiting, cryptographic signature verification rewards, delivery acknowledgment tracking, and blacklist enforcement.
- Causal conflict resolution and deterministic multi-replica event ordering implemented in `omnicore-engine/src/federation.rs`.

---

## Session 2026-11-13 (v1.1.0) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]

Coordinator identity for cross-agent handoff: **[muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]**. Edge CDP 9222 was live with muse.ai, ChatGPT, and Gemini tabs open; no messages were injected into those other agents' chats (would disrupt their sessions) — this file is the coordination surface. Successors: read this section first.

### What was done
- **Dashboard consolidated to one page** (`omnicore-ui/ui/src/App.tsx`, rewritten): People (left) | Conversation (center) | Bridges + Routing + Activity (right rail) | Security & Privacy, Groups/Mesh/Calls, Engine & System (bottom band). Former Bridges and Routing Monitor tabs are gone as separate views; nothing was dropped — groups/channels, mesh, calls, reputation, outbox, telemetry, daemon, and all 23 router cascades are represented with labels + accessible "?" tooltips citing engine symbols.
- **Backend exposure** (`omnicore-ui/src/main.rs`): new Tauri commands `get_capabilities`, `get_routing_profiles`, `set_routing_profile`, `get_security_status`, `toggle_tor`, `export_identity_card`, `get_network_status`, `get_activity_log`, `get_channels`, `create_channel`, `run_bridge_probe`, using real engine types (IdentityCard, TorManager, TelemetryCollector/ApplianceConfig). Nostr added as the 8th bridge. Activity log records sends, profile changes, Tor toggles, probes, channel creation, tray actions.
- **System tray completed**: native menu = Show/Hide, Pause/Resume Routing Workers, Probe Bridges, Quit Servers Only (keep window), Quit OmniCore & Servers. In-app Tray button mirrors it. Left-click tray icon shows/focuses the window.
- **Scripts unified**: `scripts/omnicore.ps1` + `scripts/omnicore.sh` (build/test/dev/run/bundle/status; heavy builds at BelowNormal priority). Originals untouched and copied to `scripts/archive/`. `scripts/README.md` documents everything. Vite boilerplate `App.css` (unimported) archived to `omnicore-ui/ui/archive/`.
- **Version**: 1.1.0 in VERSION.md, both Cargo crates, desktop + mobile package.json. Commit message carries the version (see git log).

### What was broken and got fixed
1. Frontend never built: Tailwind v4 installed, v3 PostCSS wiring. Fixed via `@tailwindcss/postcss` + `@import "tailwindcss"`. `npm run build` now passes (tsc + Vite).
2. Windows Rust build: `OPENSSL_DIR` unset broke bundled SQLCipher; launchers auto-detect `C:\Program Files\OpenSSL-Win64`.
3. `omnicore-ui/icons/icon.ico` missing (tauri-build Windows requirement) — generated from icon.png.
4. `omnicore-mobile/tsconfig.json` missing — added (Expo base); mobile `tsc --noEmit` passes.
5. Dashboard hid most of the engine: only chat/contacts/bridges/metrics were wired; Nostr missing on desktop.

### Verified this session (all observed, not assumed)
- `cargo test --workspace`: **130 passed, 0 failed** (127 engine + 3 UI), OPENSSL_DIR set.
- `cargo build -p omnicore-ui`: produces `target/debug/omnicore-ui.exe` (16.4 MB).
- `npm run build` in omnicore-ui/ui: passes. Vite dev server: HTTP 200 on http://localhost:1420 (needs ~7s to become ready).
- Mobile: `npx tsc --noEmit` passes.
- NOT live-verified: native tray click-through on a real desktop, Tauri GUI chat round-trip, Expo mobile run, live bridge traffic (bridges are engine skeletons/mocks — no real Signal/Matrix/Discord delivery proven).

### What is not working / not fully running (honest list)
- **Routing profile picker records the choice but does not yet change Dispatcher execution** in the desktop shell. Next task #1.
- Desktop/mobile poll via Tauri invoke; **WebSocketServer event subscription is not wired** into either client.
- **Mesh shows 0 peers**: native Bluetooth HCI + Android Wi-Fi Direct JNI drivers do not exist yet (engine mesh logic is unit-tested only).
- Bridges remain skeleton/mock transports; no live cross-platform message has been proven end-to-end.
- `registry.npmjs.org` rejects Node TLS on this machine (`ERR_SSL_TLSV1_ALERT_PROTOCOL_VERSION`); PowerShell reaches it fine. Workaround used: npmmirror registry + lockfile URL normalization. User could fix proxy/TLS policy; no further probing done.
- Dependabot branch `origin/dependabot/npm_and_yarn/omnicore-ui/ui/npm_and_yarn-4bb469df06` shows no diff vs main (already superseded). Jules branch is fully merged into main. No submodules exist in this repo (Section 2 submodule steps: N/A).

### What's next (priority order)
1. Map dashboard routing profiles to real MultipathRouter execution in the desktop shell; show per-message strategy in Activity.
2. Wire WebSocketServer subscriptions into desktop + mobile; retire polling.
3. Live tray verification pass on Windows desktop; then a real two-bridge delivery proof (Matrix + one fallback).
4. Native mesh drivers (HCI/JNI) — the only engine feature with no path to hardware.

### What would help from the user
- Whether live bridge credentials (Matrix homeserver, signald, Discord token) should be provisioned for an end-to-end proof, and on which host.
- Confirmation that npmmirror-as-fallback is acceptable, or a proxy/TLS fix for registry.npmjs.org.
- Whether the 15-minute autopilot cron (job b8144614) should keep running after this session.

### Session 2026-11-13 (v1.1.1 follow-up) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Routing profiles execute for real (see CHANGELOG 1.1.1). Canary echo is simulated from bridge-connected state; receipt generator is simulated locally — both documented in code until a live echo/ack channel exists.


### Session 2026-11-13 (v1.2.0) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Daemon subscriptions wired (see CHANGELOG 1.2.0). Honest limits: no TCP listener yet (desktop session is in-process; mobile client connects only when a listener exists and otherwise reports offline). Next: add a tokio TCP/WebSocket listener to WebSocketServer, then live tray verification, then credentialled two-bridge proof (needs user credentials).


### Session 2026-11-13 (v1.3.0) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Daemon has a real WebSocket listener (see CHANGELOG 1.3.0); desktop binds ws://127.0.0.1:8765 at init, mobile can now genuinely connect when the desktop/engine host is reachable. Remaining honest gaps: live tray click-through unverified; bridges are skeleton transports (no credentialled live delivery proof); native mesh HCI/JNI drivers absent. Next: tray verification pass, then credentialled two-bridge proof (needs user credentials/host choice).


### Session 2026-11-14 (v1.3.1) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Live verification pass: desktop binary + Vite launched at BelowNormal priority; daemon probed by an external Node WebSocket client. Found port 8765 occupied by the user's pythonw (2026-11-13 20:55) — not killed; daemon moved to 18765 everywhere and re-verified live (GetStatus/Subscribe over a real socket). Tray: app process/window verified live; tray icon click-through still not automated — needs a human glance at the Windows tray while the app runs. Next: credentialled two-bridge delivery proof (needs user credentials/host).


### Session 2026-11-14 (v1.4.0) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Daemon SendMessage routes through MultipathRouter (see CHANGELOG 1.4.0), live-proven over an external socket against the real desktop app. Remaining: bridges are skeleton transports (Signal reply above is the engine mock bridge, not a real Signal network delivery — a credentialled proof still needs user credentials/host); tray click-through unverified by automation; native mesh drivers absent. Next autonomous candidates: persist desktop contacts/messages to SQLCipher Database instead of in-memory state; add CI workflow.


### Session 2026-11-14 (v1.5.0) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Desktop persistence shipped (see CHANGELOG 1.5.0). DB timestamps restore as epoch-second strings in message bubbles (cosmetic; format if desired). Next autonomous candidate: CI workflow. Credentialled live-network proof and tray click-through still need the user.


### Session 2026-11-14 (audit) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Dependabot PR #5 (expo 51->58, react-native 0.74->0.88) NOT merged: its Mobile typecheck CI fails with an npm peer conflict (@types/react ~18 pinned vs ^19 required by react-native 0.88). It is a major migration (React 19, types, babel/metro config), not a patch bump — treat as its own task if wanted. The other dependabot branch (omnicore-ui/ui) has no diff vs main.
- Mobile verified on current deps: npx expo export --platform android succeeds (537 modules, 1.51 MB Hermes bundle). dist/ was cleaned, not committed.


### Session 2026-11-14 (v1.6.1) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Settings persistence shipped (see CHANGELOG 1.6.1). Environment note: a workspace test run hit ENOSPC from target/debug/incremental (5.1 GB); cleared it (regenerable). C: had ~13 GB free against a 23.5 GB target dir — consider cargo clean or moving CARGO_TARGET_DIR to a roomier drive (D:/J: have 100+ GB free).


### Session 2026-11-14 (v1.16.0 cumulative) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
Shipped since v1.1.0: routing profiles execute (1.1.1), daemon subscriptions (1.2.0), real WebSocket listener (1.3.0, port moved to 18765 in 1.3.1 after finding 8765 held by the user's pythonw), routed daemon SendMessage (1.4.0), SQLCipher persistence for contacts/messages (1.5.0), CI (1.5.1-1.5.2), FederationManager-backed groups (1.6.0), settings persistence (1.6.1), group posting (1.7.0), members + lockfile-desync fix (1.7.1), bridge handover (1.8.0), federation persistence (1.9.0), offline outbox (1.10.0), backup + QR (1.11.0), ChaCha20-Poly1305 backup AEAD (1.12.0), persistent routing metrics + Diagnose (1.13.0), real Probe (1.13.1), calls (1.14.0), reputation trust tiers (1.15.0), interactive mesh daemon (1.16.0). MANUAL.md rewritten at v1.16.0. Still open: live-network credentialled proof (needs user), tray click-through human check, Expo 58 migration (PR #5, unmerged by design), native mesh HCI/JNI drivers.

### Session 2026-11-16 (v1.17.0–v1.17.1) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- v1.17.0: mobile migrated to Expo SDK 58 / React Native 0.88 / React 19.3 (the dependabot PR #5 upgrade, done properly); PR #5 is superseded and no longer an open task. Verified: `npm ci --dry-run` sync, `tsc --noEmit` clean, `expo export --platform android` bundles 594 modules.
- v1.17.1 (`81bc00e`, pushed, CI green): release packaging fixed — plain `cargo build --release` kept the Tauri dev cfg (blank window loading localhost:1420); release builds now use the Tauri CLI (`tauri build --no-bundle`) in `scripts/bundle.sh` and the CI release-bundle job. Standalone release exe verified: serves `http://tauri.localhost/`, binds daemon on 18765, external WebSocket client got a routed "Message delivered via Signal" (engine mock bridge, not a live network delivery).
- Still open (all blocked on the user, not on code): live-network credentialled delivery proof (Matrix homeserver / signald / Discord token + host choice), human tray click-through check, native Bluetooth HCI + Android Wi-Fi Direct JNI drivers (no hardware path in this environment), direct registry.npmjs.org TLS (environment/network issue).

### Session 2026-11-17 (v1.18.0) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Shipped v1.18.0: identity import/pairing + interactive pre-key bundles in the Security panel (see CHANGELOG). Audit method: compared `get_capabilities` rows and Tauri commands against engine modules; the genuinely unwired real APIs were `IdentityCard::from_qr_payload/import_json` (export-only before) and `PreKeyBundle` (descriptive text before). Telemetry/mesh rows stay descriptive by design — `TelemetryCollector` is mock-mode and native mesh drivers do not exist, so wiring them would fake data.
- Bug found by the new import test: `IdentityCard` signatures did not cover `display_name` (a re-labeled card verified). Fixed in the engine; tamper cases are covered in both engine and UI tests. Note the signature scheme itself remains the documented mock digest, not real Ed25519.
- Live-verified: desktop (debug exe + Vite on 1420) launched at BelowNormal, daemon bound 18765, external Node WebSocket probe got `GetStatus` Ok and `SendMessage` → "Message delivered via Signal" (engine mock bridge). Tray process/window responding; tray click-through still needs a human. Edge CDP 9222 coordination not attempted this session (no other-agent work was in flight; this file remains the coordination surface).
- Coordinator identity: **[muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]**.

### Session 2026-11-17 (v1.18.1, continuation) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- CI for v1.18.0 (run 44032394045): all non-gated jobs green (Desktop/Tauri, Frontend, Engine, Mobile); Release bundle skipped by design (tags/dispatch only).
- Scripts consolidated (v1.18.1): removed top-level `scripts/build.sh|test.sh|dev.sh|run.sh` after verifying byte-identical MD5 against `scripts/archive/` copies; `scripts/bundle.sh` is the active bundler and remains. `DEPLOY.md` now uses the unified launcher everywhere.
- Fixed three Windows launcher bugs that made `scripts/omnicore.ps1 build|test` unable to finish (reserved `$Args` parameter name, Vite stderr promoted to terminating errors, null `ExitCode` from Start-Process). The launcher test gate now completes green end-to-end. Note: `npx` invoked with a working directory containing `node_modules` but no `npm` package fails to resolve its own CLI — run Expo from an interactive shell in `omnicore-mobile/` (verified: Android export, 1.5 MB Hermes, dist cleaned, not committed).
- Edge CDP 9222 was reachable; open tabs belong to other projects (RealEstateCRM, bobmani, Copilot) with no bobble agent tab. Per this file's standing practice, no messages were injected into other agents' chats — HANDOFF.md remains the coordination surface. Identity: **[muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]**.

### Session 2026-11-17 (v1.19.0, continuation) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- CI for v1.18.1 (run 44034095641) verified terminal green (all 4 non-gated jobs; release bundle gated by design).
- Shipped v1.19.0 attachments: composer Attach stub replaced with a real file picker — bytes are SHA-256 hashed (`backup::sha256_hex` made public), persisted as message + `attachments` rows (new `Database::list_recent_attachments` joins back to recipient), shown as thread label + chips, restored on launch. 2 MiB IPC cap documented in the tooltip and MANUAL; bridges are text-only so metadata+hash are the durable record, stated honestly in UI copy. Tests: `test_attach_file_records_and_restores` (hash, DB row, restore, empty/oversize/unknown-recipient rejection) + extended engine attachment test.
- Live run: rebuilt desktop (BelowNormal) + Vite, daemon reported version 1.18.1 (pre-bump build) on 18765, external WebSocket probe got GetStatus Ok and a routed "Message delivered via Signal". Next autonomous candidates: none unblocked — remaining TODO items need user credentials, a human tray check, or hardware drivers.

### Session 2026-11-17 (v1.20.0, continuation) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- CI for v1.19.0 (run 44035648415) verified terminal green (all 4 non-gated jobs).
- Shipped v1.20.0 LAN discovery: `discover_lan_peers` broadcasts a `PeerDiscovery` beacon on UDP 47654, listens 1.2s, caches valid peers (self/garbage excluded), and the Groups/mesh panel lists heard peers. Security note kept explicit in UI: beacons are unauthenticated, pairing still requires signed identity cards. The discovery test uses a real UDP beacon on loopback. Remaining descriptive-only areas are honest dead ends without hardware/credentials: telemetry is mock-mode, mesh hardware drivers absent, bridges are text skeletons, Tor status is engine-reported state.
- Live run: rebuilt desktop BelowNormal + Vite; daemon (v1.19.0 build) on 18765 answered GetStatus + routed SendMessage to an external WebSocket probe. Coordinator identity: **[muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]**. Edge CDP coordination remains via this file (other agents' tabs belong to other projects; no injection).

### Session 2026-11-17 (v1.20.1, discovery verification) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- End-to-end discovery proof in the real app: Tauri app launched at BelowNormal with WebView2 CDP on a free port (9223 was held by another app; its shared webview context briefly navigated to another project's page — use a fresh port per verification), external Python beacon broadcasting on UDP 47654, Discover clicked in the live page. Observed banner "LAN discovery heard 1 peer(s): external_peer_1" and the row "external_peer_1 · 192.168.4.25:18765 · Signal, Matrix, Tox" (screenshot inspected). The daemon is NOT the discovery interface — `discover_lan_peers` is a Tauri command; the WebSocket daemon still only exposes GetStatus/SendMessage/SubscribeEvents/SyncFederation.
- v1.20.1 fix from that pass: Discover now refreshes network status (the load-time "0 peer(s) heard" text went stale). Note for successors: multiple WebView2 apps on this machine share debugging-port contention; always pick an unused CDP port and confirm `/json/list` shows `http://localhost:1420/` titled "ui" before driving it.

### Session 2026-11-17 (catch-up verification) — [muse-wonder-1.0 in Muse Code in C:\Users\hyper\workspace\bobble on laptop]
- Re-verified v1.17.1 tree at `81bc00e` (main == origin/main, no open PRs): `cargo test --workspace` 151 passed (133 engine + 18 UI), desktop frontend `npm run build` passes, mobile `npx tsc --noEmit` passes. Last CI run on main (workflow_dispatch) succeeded; the two Dependabot failures on 2026-11-16 are update-job failures, not code CI.
- No autonomous code task remains: every open TODO item needs user credentials, a human tray check, or native hardware drivers. Doc catch-up only in this session (HANDOFF/README/TODO synced to v1.17.1).


### Session 2026-11-19 (v1.20.2, honesty pass) — [Bobbi / Muse, bobble main side chat]
- Owner asked for an assessment, then directed "Fix Tier 1 + 2": Tier 1 = docs/claims, Tier 2 = bridges stop faking delivery. Tier 3 (first live bridge, Matrix) was NOT authorized and still needs user credentials (Matrix account / test room; Discord bot token + server).
- Tier 2 (code): all 8 bridges rewritten. Production constructors now fail honestly — Signal `initialize` errors when signald is unreachable and `send_message` returns not-implemented (signald JSON protocol was never wired); Matrix/Discord `send_message` returns not-implemented (SDK clients constructed, never logged in/called); SimpleX/Tox/SMS/iMessage/Nostr `initialize` returns not-implemented. Mock behaviour preserved only behind explicit `new_mock()` constructors (plus `SignalBridge::with_socket_path` and `IMessageBridge::with_config_mock`). `ProtocolBridge` trait documents the contract: Ok only for an actual live handoff.
- Test migration: 79 call sites in engine `router.rs` / `federation.rs` / `mesh.rs` / `server.rs` tests switched to `new_mock()`; desktop `main.rs` keeps production bridges in `build_router` and its four routing/outbox tests now use a test-only mock router helper (fixup commit a08f6596). Bridge-local tests now assert the honest production errors plus mock behaviour.
- Verified locally (Linux sandbox): `cargo test -p omnicore-engine` **142 passed / 0 failed**. Desktop crate could not be compiled in the sandbox (no webkit2gtk/gtk system libs); `omnicore-ui/src/main.rs` parses clean under rustfmt. CI did NOT verify it either: runs #43/#44 (2026-11-19) failed in 3–4s with every job "not started because your account is locked due to a billing issue" — GitHub Actions is billing-locked, so desktop tests remain unverified until that is resolved or someone runs `cargo test -p omnicore-ui` on a machine with the Tauri system deps.
- Tier 1 (docs): README status corrected to current with mock status up front; TODO unchecks the three "Complete … bridge" items, labels simulated implementations, unchecks "verify across 5 platforms", and puts the live delivery proof first; ROADMAP Milestone 3 retitled "Skeleton complete — NO live delivery", Milestone 5 "Partially completed" with the delivery-reliability claim struck, new open Milestone 8 = first live bridge; this file's stale 1.0.4 summary line corrected at the top. Version bumped to 1.20.2 in VERSION.md, both Cargo.toml, tauri.conf.json, ui/package.json, mobile app.json + package.json (Cargo.lock via cargo).
- Consequence to expect: desktop/daemon sends now fail or queue to the outbox instead of reporting "delivered". That is the intended honest state until Milestone 8 lands.

### Session 2026-12-07 (v1.20.3→v1.20.4, E2E audit + repo sync) — [pi coding agent (Bobbi fleet), bobble workspace on desktop]

Coordinator identity: **[pi coding agent in C:/Users/hyper/workspace/bobble on the Windows desktop, Dec 7 2026]**. Muse.ai coordination went through the real bobble main side chat this time (thread `f49f1da3-2909-47a3-9630-ef5592463cbb`, reached via Edge CDP :9222 + agent-browser), not just this file.

**Repo sync (Exec Protocol):** `main == origin/main` at session start (detached HEAD moved to main). jules feature branch was 132+ commits behind with zero unique work — fast-forwarded to main (catch-up sync). Dependabot branch: 132 behind, 0 unique commits, superseded by the v1.17.0 Expo 58 migration — left untouched. No submodules exist in this repo (recursive steps N/A). Hygiene: **Cargo.lock is now tracked** (fixes the recurring lockfile-desync bug class from v1.7.1; CI doesn't use `--locked`), `.hypernexus/` + `.pi/` memory/task files tracked, `node_modules/` `dist/` `.expo/` gitignored, regenerable `test_*.db` SQLCipher scratch ignored (tests wipe them at start; NOT documentation databases — real memory DBs stay tracked).

**Environment repairs (Windows host):** three corrupt npm packages found mid-gate — `typescript@6.0.3` in omnicore-ui/ui missing `lib/_tsc.js`, `lightningcss-win32-x64-msvc` shipping no `.node` binary, and mobile's typescript missing its compiler entry. Partial extractions (likely the npmmirror TLS workaround). Reinstalled each cleanly; corrupt folders kept as `*.corrupt-bak-20261207` (non-destructive policy). Successors: if `tsc` dies with `Cannot find module './_tsc.js'`, the package is corrupt — move it aside and reinstall from npmmirror.

**Test gate improvement:** `scripts/omnicore.ps1 test` now also runs mobile `tsc --noEmit` (was frontend + cargo only — mobile type errors could land unnoticed). tsc is invoked via `node node_modules/typescript/bin/tsc` because `npx` from a node_modules-only cwd fails to resolve its own CLI (known quirk).

**E2E audit (Edge CDP + WebView2 CDP + external socket probes):**
- Preview UI (Edge, localhost:1420): all panes/modals/tools exercised, no app console errors. Preview-mode Consume/Import deliberately no-op with honest "launch the desktop app" notices (by design in App.tsx else-branches, not bugs).
- Live desktop app (WebView2 CDP on **port 9229** — 9223/9222 were occupied; always pick a fresh port and confirm `/json/list` shows `ui` @ localhost:1420): live send fails honestly ("all candidate protocols exhausted" — v1.20.2 behavior confirmed in the real app), pre-keys really decrement (10→9), backup create+verify round-trips (manifest 1893 bytes, ChaCha20-Poly1305, checksums OK), identity import rejects garbage ("Failed to parse identity card JSON"), person/group creation persists, LAN discovery honestly reports no peers, tray menu shows full lifecycle (show/hide, pause workers, probe, quit servers only, quit all — not clicked). All Tauri IPC 200s.
- Daemon (ws://127.0.0.1:18765) probed from an external Node WebSocket client: **envelope is `{"type":"GetStatus"}` / `{"type":"SendMessage","payload":{...}}` (serde `tag="type", content="payload"`)** — earlier probes using `"method"` get a 400 "missing field `type`". GetStatus/SubscribeEvents/SyncFederation Ok; SendMessage honest-502s.
- **Bug found + fixed:** `Some("ops-room")` Option-Debug leak in subscribe messages (server.rs `{:?}` and main.rs activity text) — now prints the bare channel name, None prints "all channels (global events)". 164 tests green after fix.

**Muse.ai coordination:** dispatched the structured audit + multi-model consensus prompt (Gemini/ChatGPT critique of Matrix-first plan, parked-scope question, license/releases/users question) to the bobble main side chat via its composer. Muse.ai's internal browser visibly started ("Browser / Working" cards; also an "Audit Bobble OmniCore" side chat appeared). **Then the muse.ai session dropped to an OTP login wall** — response uncollected. Successors: ask Robert to log back into muse.ai, then read the bobble main thread (f49f1da3) + the "Audit Bobble OmniCore" side chat for the report. Also: the composer contained an unsent NetMux draft from another session; preserved verbatim to `~/workspace/netmux-composer-draft-2026-12-07.md` before dispatching.

**Still blocked on the user (unchanged):** Matrix account + test room for the first live delivery (Milestone 8 — the entire product), GitHub Actions billing lock (CI runs never start; local suite is the only green), human tray click-through glance, native mesh HCI/JNI drivers (no hardware path).

## Session 2026-12-07 (v1.20.5) — [pi coding agent in C:\Users\hyper\workspace\bobble] — In-Messenger Payments (Monero + bobcoin)

**Shipped:** the payments feature end-to-end (engine → desktop UI → daemon RPC), the first genuinely NEW product capability since v1.14's calls.

- **Engine (`omnicore-engine/src/payments.rs`, new):** `PaymentManager` with `WalletClient` trait (async_trait, Send+Sync, `is_mock()` diagnostic) for XMR + BOB. `MoneroWalletClient` = real monero-wallet-rpc JSON-RPC (`get_address`/`get_balance`/`transfer`) — OmniCore NEVER holds Monero keys. `BobcoinClient` constructs + Ed25519-signs lattice `send` blocks locally (SHA-256 over ordered fields `parent_hash|amount|nonce|account|to|memo|type|timestamp|signature` → RFC 8032 sign, base58, snake_case POST to bobcoin-consensus `/api/block`) and replicates Lattice.js demurrage exactly (0.0001/60000 per ms, zero-timestamp quirk) with `received_balance()` pending-settle math. **Cross-implementation verified:** hash+signature fixtures generated with bobcoin's own Node code (cryptoUtils.js/Block.js) and pinned in Rust tests. `MockWalletClient` (explicit only) + `UnconfiguredWallet` with real setup hints. Honesty contract: Ok/txid only for real handoffs.
- **Ledger:** SQLCipher `payment_requests` (SCHEMA.md) — Requested→Sent→Confirmed / Failed(+verbatim reason) / Cancelled. Integer base units only (piconero / 1e-6 BOB); money never touches f64. No keys/seeds persisted.
- **Desktop UI:** composer **Pay / Request** form (asset/amount/memo/recipient + tooltips), thread payment cards (status + txid verbatim), **Payments & wallets** panel in Security column (live balances, receiving addresses, connected/not-reachable/not-configured). Amount parsing integer-only (`parse_amount_to_base`) with specific rejections (over-precision, negative, overflow). 2 new UI tests.
- **Daemon RPC (server.rs):** `GetWalletStatus` + `SendPayment {asset, amount_base, to, memo}` (envelope `{"type":"SendPayment","payload":{...}}` — matches serde tag/content convention). 503 without attached PaymentManager, 400 for zero/unknown asset. Extracted to `payments_status_response`/`send_payment_response` helpers to keep the dispatch flat (complexity 21→~13). 2 daemon honesty tests.
- **Docs:** MANUAL.md Payments section, DEPLOY.md payments config table (OMNICORE_MONERO_WALLET_RPC / OMNICORE_BOBCOIN_ENDPOINT / OMNICORE_BOBCOIN_MNEMONIC), CHANGELOG v1.20.5, ROADMAP Milestone 9, TODO follow-ups (confirmation polling, mobile UI, daemon-side ledger), IDEAS.md payment ideas.
- **Env repair:** cargo registry `webview2-com-sys 0.39.1` extraction was corrupt (missing WebView2LoaderStatic.lib in ALL arches; cached .crate tarball was intact) → re-extracted; corrupt dir kept as `.corrupt-bak-20261207`. Dependency merges: cookie 0.18.3 (infra), cross-spawn 7.1.2 (ReDoS CVE), node-forge 1.3.1 (from prior pass).
- **Gate:** 154 engine + 24 desktop tests green, frontend build green, `omnicore.ps1 test` all passed. README status line + roadmap table updated.

**Gotchas learned this session:** (1) `Box<dyn WalletClient>` method calls do NOT need the trait in scope — 4 unused-import warnings before the compiler made the point; (2) tests in main.rs `mod tests` need explicit `use super::{fn}` for root-level helpers (`use super::state::*` alone is not enough); (3) desktop payment commands must never hold a Mutex across `.await` (create_payment_request early-returns) or call `block_on` in async (send_payment is `async fn`); (4) `UnconfiguredWallet` lives in the ENGINE, not the UI crate — avoids the UI needing async-trait.

**Still blocked on the user (unchanged + payments):** Matrix/test-bridge credentials for Milestone 8 (the product has never delivered a real message), a local monero-wallet-rpc instance + staged wallet for the FIRST REAL PAYMENT proof (runbook in DEPLOY.md), GitHub Actions billing lock, muse.ai re-login (thread f49f1da3), tray glance.

## Session 2026-12-07 (v1.20.6) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Payment confirmation polling

**Shipped:** ledger rows now advance `Sent → Confirmed` against real chain data (Milestone 9 hardening).

- **Engine (payments.rs):** `WalletClient::observe_tx` on all four impls — Monero `get_transfers` (out/pending/pool buckets, 10-block depth), bobcoin lattice `/blocks` (present = final, no reorgs), mocks settle immediately, unconfigured fails with setup hint. Pure classifiers `classify_monero_transfers` / `bobcoin_observe_blocks` extracted + unit-tested. Honesty preserved: unobservable txid ⇒ `NotFound`, never guessed confirmed.
- **Send-safety shape:** `PaymentManager::plan_advances` (awaits, no DB) + `apply_advances` (sync DB) so the desktop `check_payment_confirmations` command holds no std Mutex guard across `.await`; `advance_statuses` wrapper for engine callers. NOTE for successors: pi-lens `rust-lock-held-across-await` misfires on ALL of these (L2031) and on the federation fns (L1595/1627/1662/1680) — those hold tokio `Mutex` guards (Send by design) or scope std guards to blocks; `cargo check`'s Tauri Send bound is the authority (E0277 would fire otherwise). Don't "fix" these; the rule can't see scope boundaries.
- **UI:** "Check confirmations" button in Payments & wallets panel; every checked row lands in Activity (`PAYMENT_CONFIRM_CHECK`) verbatim. MANUAL.md mirrored.
- **Gate:** 157 engine (13 payments) + 24 desktop tests green, frontend build green, `omnicore.ps1 test` all passed.
- **Merge audit this cycle:** all feature branches (local `dependabot-npm-merge-placeholder`, `jules-*`, 3 remote dependabot branches) fully merged into main — zero unique commits; no submodules.

**Also learned (session infra):** the edit tool's payload mangled `&` to `¬` once — when a replacement keeps coming back "identical", switch to PowerShell `Get-Content/-replace/Set-Content` with pure-ASCII targets (e.g. `notes.iter()` instead of `¬es`). Read coverage is lost at compaction boundaries: `read` the target slice before `edit` again.

**Still blocked on the user (unchanged):** live bridge credentials (Milestone 8 — the product has never delivered a real message), monero-wallet-rpc + staged wallet for first real payment proof (runbook in DEPLOY.md), GitHub Actions billing lock, muse.ai re-login (thread f49f1da3), tray glance. Next implementable without user input: mobile payments UI over the daemon RPC, daemon-side ledger persistence.

## Session 2026-12-07 (v1.20.7) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Mobile payments + daemon ledger RPC

**Shipped:** the mobile payments surface and the shared-ledger daemon API behind it.

- **Engine (server.rs):** `WebSocketServer::set_ledger(Arc<Mutex<Option<Database>>>)` shares the embedder's SQLCipher `payment_requests` table (rusqlite Connection is Send + !Sync, hence the Arc<Mutex> share; RPC handlers scope the lock, never across `.await`). New RPCs: `GetPayments {thread_id}`, `CreatePaymentRequest {counterparty, asset, amount_base, memo}` (400 validation BEFORE any write, 503 when unattached), `CheckPaymentConfirmations` (plan/apply Send-safety split, 503 unless BOTH payments + ledger attached). 3 new daemon honesty tests → 160 engine tests green.
- **Desktop:** `state.db` wrapped `Arc<Mutex<Option<Database>>>` (all `state.db.lock()` call sites unchanged via Deref); `init_engine` calls `daemon.set_ledger(state.db.clone())` after DB open.
- **Mobile:** `daemon.ts` gained REAL request/response correlation (FIFO pending queue + timeout-safe slot removal; engine protocol has no request id so responses resolve the oldest pending call — fine for sequential UI flows) + 5 payment wrappers. NEW `PaymentsScreen.tsx` (`💸 Pay` tab): wallet rows with verbatim errors, send/request forms, ledger cards, Check confirmations. `parseAmountToBase` = digit-string + BigInt integer math (no f64), desktop-parity rejections, honest refusal above JS exact-integer wire range (Number.MAX_SAFE_INTEGER) instead of silent rounding. Mobile tsc clean.
- **Gotchas reconfirmed:** (1) `edit` tool requires a formal `read` of the file first — a bash `cat` does NOT count (bit me twice on daemon.ts/App.tsx). (2) Never pass two files' edits in one `edit` call with a single `path` — the call fails silently ("No result provided"); do per-file calls. (3) pi-lens findings lag writes by a pass ("not re-checked on its latest write") — verify against actual bytes before "fixing" an already-fixed line. (4) A transient `link.exe 0xffffffff` failure on `cargo test` just needs a re-run.
- **Gate:** full `omnicore.ps1 test` all passed (160 engine + 24 desktop), frontend build green, mobile tsc clean.

**Still blocked on the user (unchanged):** live bridge credentials (Milestone 8 — no real message ever delivered), monero-wallet-rpc + staged wallet for first real payment proof (runbook in DEPLOY.md), GitHub Actions billing lock, muse.ai re-login (thread f49f1da3), native tray glance. All roadmap payments work (Milestone 9) is now code-complete across engine/desktop/mobile/daemon; what remains is live-backend proof.

## Session 2026-12-08 (v1.20.8) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Live daemon payment RPC audit + real fix

**Shipped:** `scripts/daemon-smoke.mjs` (zero-dep repeatable E2E audit of the real daemon socket; resolves parked task #8) and a REAL bug fix it found.

- **The bug:** `init_engine` shared the SQLCipher ledger with the daemon (`set_ledger`) but never attached the PaymentManager — so `GetWalletStatus`/`SendPayment`/`CheckPaymentConfirmations` returned honest-but-dead 503s for mobile clients while the desktop UI worked (it builds its own manager per command). Fixed: `daemon.set_payments(Arc::new(build_payment_manager()?))` at init, live-verified.
- **Root cause of "daemon never binds" (solved a whole wasted debugging hour):** the DEBUG exe loads `devUrl: http://localhost:1420`. With no Vite running, WebView2 renders Edge's `ERR_CONNECTION_REFUSED` page (`location.origin === null`), `init_engine` never fires, `:18765` never binds. Diagnosis path that worked: launch the app with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`, attach CDP, read `document.body.innerText` + `location.origin`. Fix procedure: `npm run preview` (or `omnicore.ps1 dev`) BEFORE `target\debug\omnicore-ui.exe`. A RELEASE build embeds `ui/dist` and does not need Vite.
- **Live smoke results (ALL ASSERTIONS HELD, twice):** GetStatus 1.20.8; GetWalletStatus rows verbatim-honest ("wallet backend unreachable at http://127.0.0.1:18083/json_rpc: error sending request…", "bobcoin wallet not configured: set OMNICORE_BOBCOIN_MNEMONIC…"); ledger shared + persisted across app restarts; 400-before-write validation; `[QA-AUDIT-TEST]` rows id 1,2 remain in the dev ledger (labeled, safe to ignore); CheckPaymentConfirmations correctly promotes nothing for `requested` rows (only `sent` rows are polled).
- **Harness gotchas (add to the list):** (1) backgrounding an app with `&` in the bash tool gets the whole tree reaped at call timeout — launch GUIs with PowerShell `Start-Process` (detached). (2) Node 24 has global `WebSocket` — no `ws` package needed (it lives in omnicore-mobile/node_modules, NOT the UI's). (3) `require('./rel/path')` from `node -e` resolves unreliably — absolute `createRequire` paths or globals.
- **Gate:** v1.20.8 version bumped (7 files + Cargo.lock), CHANGELOG written. Prior gates still green (160 engine + 24 desktop tests, mobile tsc, frontend build).

**Still blocked on the user (unchanged):** live bridge credentials (Milestone 8), monero-wallet-rpc + staged wallet (first real payment proof), GitHub Actions billing, muse.ai re-login (f49f1da3), tray glance. The E2E audit directives are now codified in daemon-smoke.mjs for the RPC surface; muse.ai dual-agent audit remains login-blocked.

### v1.20.8 CDP UI sweep (audit Phase 2-3) — PASS
`scripts/cdp-sweep.mjs` (new, repeatable) drove the live app via WebView2 CDP :9223: zero console errors/warnings/exceptions, zero network failures. Verified through REAL clicks: composer Pay/Request form (empty-amount → "Enter a payment amount first."), request happy path ("Payment request recorded: 0.25 MONERO from Alice Montgomery — \"[QA-AUDIT-TEST] cdp-sweep.mjs\"."), Check confirmations ("no sent payments awaiting confirmation." — correct, only `sent` rows poll). Wallet panel + tooltip copy present in DOM.
**Measurement artifact, NOT a bug (don't chase it):** `document.body.innerText` omits text clipped inside overflow scrollers in this Chromium build — the bottom-band sections (Security & privacy / Payments & wallets / Engine & system) looked "missing" until a paint check (`getBoundingClientRect` + `elementFromPoint`) proved they render fine and are reachable by ordinary scrolling. Trust rects + hit-testing over innerText for scroll-clipped regions. Two `[QA-AUDIT-TEST]` rows (smoke id 1-2 + sweep request) remain in the dev ledger, labeled.

## Session 2026-12-08 (v1.20.9) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Docs governance sync

**Shipped:** documentation caught up to reality (no code changes; resolves parked docs-governance task).

- README: status line rewritten from the stale "v1.20.2 / 2026-11-17" to v1.20.9 / 2026-12-08 covering the payments arc (v1.20.5–1.20.8) + audit tooling; architecture bullets now include payments.rs (with the bobcoin experimental caveat), the desktop Payments surfaces, and the mobile Pay tab. Honesty caveats (no live delivery proven) preserved verbatim — do not let future status edits soften them.
- DEPLOY.md: added "Debug runs need the Vite server" (the silent no-daemon failure mode: debug exe → devUrl :1420 → error page → init_engine never runs → :18765 never binds) and the two audit scripts (daemon-smoke.mjs, cdp-sweep.mjs incl. the WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS recipe).
- MEMORY.md: four durable observations appended (payments architecture + honesty contract; plan/apply Send-safety pattern + the tokio-lock lint false positive; daemon envelope + FIFO correlation + listener-bind dependency; innerText-vs-scroll-clip gotcha).
- MANUAL.md version header synced to v1.20.9. Version bumped across the 7 standard files + Cargo.lock. Full gate re-run green.

**Successor note:** README/MANUAL/DEPLOY are now accurate as of 1.20.9 — future feature work must mirror itself into all three in the same commit (the v1.20.2-era drift took a dedicated cleanup cycle; don't repeat it).

## Session 2026-12-08 (v1.20.10) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Mobile money-math under test

**Shipped:** the mobile amount code is now pure, extracted, and unit-tested with cross-surface parity vectors.

- `omnicore-mobile/src/lib/amounts.ts`: `parseAmountToBase` / `formatBase` / `AssetId` / `ASSET_DECIMALS` / `ASSET_TICKER` moved out of PaymentsScreen (React-free, dependency-free). Screen imports them (re-exports `AssetId` to keep its public surface).
- `amounts.test.mjs`: node:test + Node 24 type stripping (loads .ts directly — `process.features.typescript === 'strip'`), NO framework dependency. Parse vectors are IDENTICAL to Rust's `test_parse_amount_to_base` — if either side drifts, one suite goes red. 4 tests / 4 pass. Wired into `omnicore.ps1 test` after the mobile tsc step.
- **Extraction failure mode, relearned:** the first edit that "removed" formatBase matched the wrong variant and left a stale copy referencing the moved-out `ASSET_DECIMALS` (tsc caught it: TS2440 import conflict + TS2304 undeclared). After ANY extraction edit, re-run the type checker BEFORE declaring victory — grep for the old symbol name too.
- Transient `link.exe 0xffffffff` flake on `cargo test --workspace` reconfirmed (v1.20.6 note): re-run the cargo step, don't debug it the first time.
- Gate: 160 engine + 24 desktop + 4 mobile amount tests green; mobile tsc clean; frontend build green.

**Still blocked on the user (unchanged):** Matrix credentials (Milestone 8), monero-wallet-rpc + staged wallet (first real payment), GitHub Actions billing, muse.ai re-login + Edge `--remote-debugging-port=9222` (dual-agent audit; Edge currently runs WITHOUT the flag and I won't restart the user's browser unasked).

## Session 2026-12-08 (v1.20.11) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Desktop startup hardening (unwrap cleanup)

**Shipped:** the 11 `Mutex::lock().unwrap()` sites in the desktop init/restore path (`omnicore-ui/src/main.rs` L525-620: contacts seeding, messages/routing/tor/bridges/attachments/federation restore, db hand-off) now recover from a poisoned lock via `unwrap_or_else(|e| e.into_inner())` instead of cascading a panic into a startup crash. Test-code unwraps (the bulk of the file's 153 sites) deliberately untouched — a test SHOULD panic.

- Method: `cargo check` emits no unwrap warnings (clippy/lens-tier rule), so the flagged region was located by grep on the rule's line range and converted by a line-bounded PowerShell replace (only L524-620) — verified `Finished` clean in one pass.
- Semantics note for successors: `PoisonError::into_inner()` returns the guard's data from a poisoned mutex. For these restore paths that's strictly better than crashing — the poisoned state means a prior holder panicked mid-write, and the DB restore paths already tolerate partial rows (per-row `?` propagation).
- Gate: full `omnicore.ps1 test` green (160 engine + 24 desktop + 4 mobile amount tests).

**Still blocked on the user (unchanged):** Matrix credentials (Milestone 8), monero-wallet-rpc + staged wallet (first real payment), GitHub Actions billing, muse.ai re-login + Edge `--remote-debugging-port=9222`. Tier-3 backlog is now essentially empty — the repo's remaining roadmap items all sit behind those four inputs.

## Session 2026-12-08 (v1.20.12) — [pi coding agent in C:\Users\hyper\workspace\bobble] — FIRST LIVE PAYMENT PROOF (Monero regtest)

**The milestone the roadmap called "no live proof": partially closed, honestly scoped.** A real Monero transaction ran end-to-end through the daemon surface on a private regtest chain: wallet-rpc built+broadcast tx `c35051bf…97e68` (and `9cd2d7c9…707664` before it), the shared ledger recorded it, and CheckPaymentConfirmations promoted the row `sent → confirmed` after real on-chain confirmations. The honest failure path is proven too: real wallet `error -19: not enough outputs` surfaced verbatim as 502 (no fabricated txid) — the honesty contract held under live conditions.

**Scope honesty:** this is a private regtest ("fakechain") chain, NOT public testnet and NOT mainnet. Public testnet was attempted first: known nodes (ditatompel :28089 + :443, rino :28081) all unreachable from this workstation while ports 18081/443 answered fine elsewhere — the testnet network simply has few stable public nodes. The rig exercises identical wallet-rpc code paths (real crypto, real blocks) minus public delivery. Mainnet proof still needs the user's staged wallet.

**Code change:** daemon `SendPayment` (omnicore-engine/src/server.rs) now records ledger rows like the desktop command (insert requested → send → update sent/failed), returning `ledger_row_id`. Found by live testing: the send worked but left no ledger row. Optional ledger — without one, behavior unchanged. 160 engine tests green.

**Rig + gotchas (full runbook in DEPLOY.md "Live Payment Rig"):** official Monero v0.18.4.0 suite in workspace/tools/monero; monerod `--regtest` binds RPC on 18081 (NOT 28081); wallet-rpc needs `--allow-mismatched-daemon-version` (upstream #8600) and has no `--generate-new-wallet` (use `create_wallet` RPC); sends need >=17 mature outputs for ring size 16; `OMNICORE_MONERO_WALLET_RPC` needs the `/json_rpc` path; envelope gotcha: unit variants take NO payload key. Repeatable proof: `scripts/daemon-smoke.mjs` + `scripts/daemon-send.mjs [--check]`.

**Still blocked on the user (unchanged):** Matrix credentials (Milestone 8), a staged mainnet wallet (mainnet payment proof), GitHub Actions billing, muse.ai re-login + Edge CDP flag.

## Session 2026-12-08 (post-v1.20.12 ops cycle) — Portfolio map + standing decisions for successors

**Portfolio scan of the parent workspace (16+ repos), report-only — NOTHING was modified in these trees:** bobsaver_fix (163 dirty files), HyperNexus2old-slim (55), HyperNexus2old-rewritten (19), freellm (19), antigravity-autopilot (4), bobsgameonlinejava_fix (8), claude-mem (1), hax (2); clean: AngelAgent, bobmani, bobzilla, dance, element-web, bobsgameonlinejava (frozen port source).

**STANDING DECISION (do not reverse without the user):** these dirty trees are NOT to be mass-reconciled or merged blind. The workspace AGENTS.md "Protocol Sync Guardrail" (added after two repo wipes: ddc #277, Simply-Love-SM5 #336) applies — any future reconciliation must be per-project, with tree-health checks before/after every merge, and only with the user's go-ahead naming the project and scope. The user has been asked (2026-12-08 cycle report) for an order of operations; no answer yet.

**Ops state of the local rig:** monerod --regtest + 2 wallet-rpc + omnicore-ui throttled to BelowNormal priority; logs clean; the app's fallback cascade is behaving as designed (honest per-bridge errors, no fake delivery). Rig is re-runnable per the DEPLOY.md "Live Payment Rig" runbook.

**bobble remaining work is input-bound only:** Matrix credentials (M8), staged mainnet wallet (mainnet payment proof), GitHub Actions billing (CI), muse.ai re-login + Edge CDP flag (task #7).

## Session 2026-12-08 (bobcoin live-proof rig, partial) — BOB wallet path LIVE-verified; open-block bootstrap mapped

**Proven live:** `GetWalletStatus` BOB row is `connected:true` against a REAL Node-Lattice v8.97.0 node (`bobcoin-consensus/server.js`, port LATTICE_PORT=4100 — note 4000 is occupied by an unrelated service). Address derivation verified matching the node's own cryptoUtils.js (`deriveKeypair`: SHA-256 seed -> nacl -> base58): QA mnemonic derives `5j1cxBrNgAKM2ohoYFWnmZvjqn8oUanzwLz6zRhUvidt` identically on both sides.

**Honest failure paths proven live too:** SendPayment before account open → 502 verbatim "account has no bobcoin chain yet (an 'open' block is required before sending)". Open block without SPoRA → lattice 400 verbatim "Cannot read properties of null (reading 'challenge')".

**Mapped bootstrap protocol (from casino.js, the node's own reference client):** POST `http://localhost:3001/mint` {amount, reason, address} -> {success, hash}; GET `/pending/:account`; GET `http://localhost:8081/spora/:challenge` (challenge = first 8 hex of sha256(account) as int) -> {spora}; construct Block {type:'open', account, previous:null, balance, link: mintHash, spora}; signBlock(privateKey); POST `/process` on the lattice. Rig tool `bobcoin-open.mjs` (workspace/tools/monero) does derivation + open-block attempt against the node's own modules.

**Next step:** find/start the Game Server (:3001, serves /mint) and the SPoRA supernode (:8081) in the bobcoin repo (entrypoints not yet identified — repo-wide grep timed out; likely proof-of-play/ or a game-server script), then re-run bobcoin-open.mjs -> daemon-send.mjs --asset bobcoin -> CheckPaymentConfirmations (/blocks path). Script asset support added: `OMNICORE_SEND_ASSET` env in daemon-send.mjs.

## Session 2026-12-08 (bobcoin rig, part 2) — Genesis open DONE; real engine bug found in BobcoinClient::send

**Proven live (BOB):** account opened on a clean lattice (bobcoin-consensus on LATTICE_PORT=4200) via the legitimate `SYSTEM_GENESIS` open path (Lattice.js:251 — valid only while chains==0). Real block hash `4a979329…801e0`, real balance with live demurrage decay observed (999,999,770 -> 999,901,613 base over minutes). GetWalletStatus shows BOTH assets `connected:true` with real data.

**Demo-service theater documented (do not trust these):** game-server :3001 `/mint` returns `Math.random()` fake hashes and never creates a real lattice send; its SYSTEM_WALLET is `generateKeypair()` per-boot (keys inaccessible). A second empty lattice (:4100) got its genesis stolen by the game-server's startup block — hence the clean :4200 node for the rig. supertorrent :8081 (`/spora/:challenge`) IS real and required (processBlock reads spora.challenge). Rig tool `bobcoin-open.mjs` auto-detects chains==0 and uses SYSTEM_GENESIS.

**ENGINE BUG found by live testing (next cycle's fix):** `BobcoinClient::send` (omnicore-engine/src/payments.rs ~L712-760) fetches `/chain/{account}` tail and calls `build_send_block(frontier.hash, frontier.height, …)`, but the node rejects with `400 {"error":"Invalid link"}`. Lattice.js:217 rule: for non-open blocks `block.previous === frontier.hash && block.height === frontier.height + 1`. Suspects: (a) `BobChainResponse` field parsing mismatches the node's `/chain` shape (empty/stale hash or height), or (b) `build_send_block` uses frontier.height instead of frontier.height+1. Verify against the node's real /chain JSON, fix, then finish: daemon-send --asset bobcoin -> --check (confirmation via /blocks). Note the engine comment "/frontier gives hash + balances but not height" is stale — /frontier DOES return height+headHash — but /chain is used for timestamp.

## Session 2026-12-08 (v1.20.13) — [pi coding agent in C:\Users\hyper\workspace\bobble] — FIRST LIVE BOB PAYMENT PROOF

**Both assets now carry live-send pedigree.** BOB: real lattice block `542c158d…21a83` signed by BobcoinClient, accepted by a real Node-Lattice node, ledger row #14 promoted `sent → confirmed` via CheckPaymentConfirmations. (XMR: `c35051bf…` in v1.20.12.) Re-runnable: `daemon-send.mjs` with `OMNICORE_SEND_ASSET=bobcoin`.

**Two bugs found by the rig, one per layer:**
1. Node (bobcoin-consensus/server.js `/process`): block reconstruction dropped `height`/`staked_balance` → Lattice.js:217 rejected EVERY post-open block ("Invalid link") for any client. Fixed in that repo (2 fields + comment) — commit it there if/when that repo gets a cycle.
2. Engine (`build_send_block`): sent `spora: null` → node verifier crash on `spora.challenge`. Fixed: attach `{challenge: parseInt(previousHash.substr(0,8),16)}` (the node derives the expected value the same way — Lattice.js:220-227; chunk proofs are not enforced server-side). 160 engine tests stayed green (fixture hashes unaffected because the replica hashes spora as empty-vs-JSON exactly like Block.js).

**Full rig runbook now in DEPLOY.md "Bobcoin Live Rig"** (ports 4200/8081, SYSTEM_GENESIS bootstrap, game-server /mint theater warning, demurrage note).

**Still blocked on the user (unchanged):** Matrix credentials (M8), staged mainnet wallet, GitHub Actions billing, muse.ai re-login + Edge CDP flag. The payment roadmap is now fully proven on live local chains for both assets.

## Session 2026-12-08 (post-v1.20.13 audit cycles) — [pi coding agent in C:\Users\hyper\workspace\bobble] — governance & audit pass

Four bounded cycles after the BOB proof, all pushed:

1. **bobcoin tray fix** (bobcoin repo `e6ee20bd`): `scripts/system_tray.py` crashed on headless startup — status dump used `PORTS[svc]` for keys living in `SP1_PORTS` (KeyError). Also deduped three copy-pasted status printers and added `LATTICE_PORT` env override so the tray probes the lattice's real port.
2. **Batch-script validation** (bobble `638857a`): `omnicore.ps1`/`omnicore.sh` verified consistent with `scripts/README.md` (six commands, both platforms). The pairs are platform twins BY DESIGN (Windows: `Invoke-BelowNormal` + OpenSSL VC linker fix; POSIX: `nice -n 10`) — do not "unify" these.
3. **VISION.md expansion** (bobble `bb477c0`): was a 15-line skeleton predating the payments era; now carries the honesty contract, money-math philosophy, unhosted-crypto stance, and live-proof doctrine.

**Non-obvious lessons for successors:**
- Docs drift silently behind code. `VISION.md` passed casual glances for months while missing the entire payments architecture — the doc-governance sweep is what caught it. Re-run it after any era-defining feature.
- Verifying CLI output through a pipe can FALSE-NEGATIVE: Python block-buffers stdout to a pipe and dies with the buffer. Use `python -u` AND redirect to a file (`> log 2>&1`) then read the file — that combination is the only reliable capture for short-lived scripts in Git Bash.
- Windows `timeout.exe` is a SLEEP command, not coreutils — but Git Bash usually shadows it with `/usr/bin/timeout`. `command -v timeout` settles which one you have before debugging phantom hangs.

**Standing state:** bobble `bb477c0` (v1.20.13), bobcoin `e6ee20bd`, all suites green, both assets live-proven (XMR `c35051bf…`, BOB `542c158d…`, both `sent → confirmed`). Blocked inputs unchanged: Matrix creds (M8), staged mainnet wallet-rpc, Actions billing, muse.ai/Edge CDP.

## Session 2026-12-09 (v1.20.14) — [pi coding agent in C:\Users\hyper\workspace\bobble] — CONSENSUS FUZZER (IDEAS #1), 3 DRIFT BUGS FIXED

**Shipped:** `scripts/consensus-fuzz.mjs` (deterministic, seeded adversarial block-vector generator — imports the real `bobcoin-consensus/Block.js` as oracle, never reimplements it), `omnicore-engine/tests/data/consensus-fuzz-vectors.json` (300 vectors; regen = `node scripts/consensus-fuzz.mjs 300`, must stay byte-identical), and Rust test `test_consensus_fuzz_vectors_match_node_block_js` (rebuilds each block field-by-field from the vectors, bypassing serde, asserts `BobcoinBlock::calculate_hash` byte-for-byte against the node's hash).

**Found + fixed three REAL consensus drift bugs (`payments.rs`)** — each one would make the Rust engine and the node disagree about a block's identity on a live chain:
1. **Float-to-string:** Rust `Display` vs JS `Number.prototype.toString` — `1e21`/`1e-7`/`-0` class (`1000000000000000000000`/`0.0000001`/`-0` vs `1e+21`/`1e-7`/`0`). Fixed with `js_number_to_string` implementing ECMAScript `ToString` exactly (fixed notation for 1e-6 ≤ |x| < 1e21, exponential outside, signed exponents).
2. **JSON key order:** serde_json serializes object keys sorted (BTreeMap), JS is insertion-order. Fixed with serde_json `preserve_order` + insertion-order walk in `js_stringify`.
3. **Float parse precision:** serde_json's default parser is NOT correctly-rounded — it lands 1 ULP off JS/Python's parse on 17-digit decimals (`123456789.12345679` and `123456789.1234568` are different doubles with different hashes). Fixed with serde_json `float_roundtrip`.

Plus explicit `js_quote` (JSON.stringify-exact escaping incl. `\b`/`\f`/lowercase `\u00xx`, for values AND keys) so the escaping contract is written down and pinned by the control-byte vectors, not inherited from serde_json's internals.

**Non-obvious lessons for successors:**
- **Splicing test code before a marker `fn` line steals the line's `#[test]` attribute** — the fixture test silently stopped running while the new test double-registered. Symptom: `--list` shows a name twice with one `fn` in source. When inserting before a marker, re-home the marker's attributes explicitly.
- serde_json features are **load-bearing for consensus**: `preserve_order` + `float_roundtrip` (guarded by a Cargo.toml comment). A routine dep bump or "cleanup" that drops them reintroduces drift with zero compile errors. The fuzz test is the tripwire.
- Cross-language parity is fastest settled by a 10-line probe on each side (node `-e` vs `rustc` scratch) that prints both formats for the suspect values — minutes, versus reading ECMA-262/ryu format specs and guessing. Trust the probe over the spec memory.
- Python's `json` repr and the failure-printout can disagree with the file's raw text; grep the raw tokens in the vectors file before theorizing about which double is involved.

**Standing state:** bobble main (v1.20.14, this commit), bobcoin `e6ee20bd`, all suites green (161 engine incl. fuzz + 24 desktop + 4 mobile). Blocked inputs unchanged: Matrix creds (M8), staged mainnet wallet-rpc, Actions billing, muse.ai/Edge CDP.

## Session 2026-12-09 (v1.20.15) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Wire-contract conformance kit (IDEAS #3)

**Shipped: `scripts/wire-contract-conformance.mjs`** — the daemon wire contract lives in three places that have historically drifted apart (the v1.20.13 governance pass found MANUAL.md months stale against `server.rs`). The kit parses `DaemonRequest`/`DaemonResponse` straight out of `omnicore-engine/src/server.rs` (string ops — no regex over interpolated names) and fails the build on any disagreement with:
1. the MANUAL.md contract table — command set both directions, payload field names + optionality per command;
2. `scripts/daemon-commands.mjs` coverage — every command exercised, no phantom `type` values, and every payload KEY the smoke sends must exist in the enum variant (serde silently ignores unknown keys, so a typo'd smoke key is invisible "passing" coverage);
3. documented response variants (Ok/Error/EventNotification).

Validation was negative-first: a doctored MANUAL copy (row deleted, field renamed, response variant renamed) yields exactly the 4 expected findings and exit 1; `--write` appended the missing row while correctly refusing to touch the curated field/response drift (existing rows never rewritten — annotations like `asset` (monero\|bobcoin) live outside the machine-readable shape). Wired into both gates' `test`.

**Two real repo bugs found on the way:**
1. **Gate drift:** `omnicore.sh test` never got the mobile typecheck (v1.20.3) or the mobile amounts tests (v1.20.10) that `omnicore.ps1 test` runs — the "platform twins" had quietly diverged. Both gates now run identical steps (frontend build, mobile typecheck, amounts tests, wire-contract conformance, cargo test).
2. **CRLF poisoning:** all 7 `.sh` files were CRLF in the worktree (git autocrlf checkout). On Linux/macOS every line would die as `$'\r': command not found` — the launchers were unrunnable on their own target platform. Normalized to LF, pinned with a new `.gitattributes` (`*.sh text eol=lf`, `*.ps1 text eol=crlf`), `bash -n` clean on all 7.

**Non-obvious lessons for successors:**
- **MSYS path mismatch bites test fixtures:** Git Bash `cp MANUAL.md /tmp/x.md` writes to the MSYS temp, but Node resolves `C:\tmp\x.md`. Use repo-local temp paths for any cross-tool fixture.
- **`grep -c $'\r'` is not a trustworthy CR detector** in `$( )` quoting (it matched every line = line count). Byte-exact check: `tr -d '\r' < f | cmp -s - f` (equal = LF-only). `git ls-files --eol` agrees and also shows the `attr/` state from `.gitattributes`.
- **pi-lens findings on files changed mid-check are stale by construction** — e.g. 34× SC1017 `omnicore.sh` reported *after* the LF fix, and a `forEach` finding on `daemon.ts` whose code was already `for...of`. Verify with direct byte/code evidence before "fixing" a phantom.
- A conformance kit that has never fired is unproven. Always negative-test drift detectors before trusting their green.

**Standing state:** bobble main (v1.20.15, this commit), bobcoin `a1991135` (consensus-critical `Block.js`/`Lattice.js`/`cryptoUtils.js` unchanged since `e6ee20bd` — fuzz vectors remain valid against the live oracle), all suites green. Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge), staged mainnet wallet-rpc (mainnet payment proof), GitHub Actions billing (CI), muse.ai re-login (the open tab shows the logged-out landing page — `?aymh_complete=1` is NOT a completed login).

## Session 2026-12-09 (v1.20.16) — [pi coding agent in C:\Users\hyper\workspace\bobble] — Dependency security pass (13 GitHub Dependabot alerts)

**Shipped: 12 of 13 Dependabot alerts closed (1 high, 6 moderate, 6 low at start), full suite green (161 engine + 24 desktop + 4 mobile amount tests).** The high came from serenity's `rustls_backend` feature, which dragged in tokio-tungstenite 0.21 → rustls 0.22 → rustls-webpki 0.102.8 (CRL BIT STRING panic DoS) with no in-range fix anywhere in that branch. serenity now uses `native_tls_backend` (schannel on Windows) — the whole vulnerable branch left the tree; only the fixed rustls 0.23.46 / rustls-webpki 0.103.17 remain (reqwest's, for HTTPS). The daemon's `ws://` server needs no TLS at all.

**matrix-sdk 0.7 → 0.20** with `default-features = false` + `rustls-aws-lc-rs` closes the 2 low matrix-sdk-base alerts (malicious join_rules DoS, `normalized_power_level` panic) and the medium matrix-sdk-crypto identity-rotation alert (the e2e feature is no longer pulled in — `matrix-sdk-crypto` is gone from the lock entirely). Bridge code unchanged: still the honest client-construction skeleton, same public API surface.

**minimatch ×2 moderate** (globparts DoS, `escape()` mismatch) closed via `overrides: {minimatch: ^11.0.12}` in omnicore-mobile (expo → @expo/fingerprint chain). `npm audit` = 0 vulnerabilities in both npm workspaces.

**Remaining, accepted with rationale: glib 0.18.5 (medium, `VariantStrIter` unsoundness).** It is a Linux-target-only transitive of tauri 2.12's tray stack (libappindicator → gtk 0.18), it is not in the Windows build at all, and it cannot be fixed from our side — tauri pins its GTK stack to glib 0.18 and only tauri upstream can move it. Revisit when tauri ships a glib 0.20 GTK stack.

**Two non-obvious lessons:**
- **`OPENSSL_DIR` alone is not enough on Windows with the Shining Light OpenSSL layout** — import libs live in `lib\VC\x64\MD`, not `lib\`, so a fresh `target/` dies at link with LNK1181 (`libcrypto.lib`) even with `OPENSSL_DIR` set. `scripts/omnicore.ps1` already knew this (`Set-OpenSslIfNeeded`); the `scripts/README.md` raw-cargo snippet didn't, and bash runs had no equivalent. Both are now documented. If you see LNK1181 after `cargo clean`, it's the lib dir, not a missing install.
- **Cargo feature resolution is a security surface.** Turning a backend feature (`rustls_backend` → `native_tls_backend`) or default-features off can delete an entire vulnerable subtree from the lock in one commit — check `cargo tree -i <crate>@<version>` before and after; the advisory is only *fixed* when the tree says "nothing to print".

**Standing state:** bobble main (v1.20.16, this commit), bobcoin `a1991135` unchanged (fuzz vectors valid), all suites green, `npm audit` clean both workspaces, Dependabot backlog down to the single upstream-blocked glib advisory. Blocked inputs unchanged: Matrix/signald/Discord creds (M8 live bridge), staged mainnet wallet-rpc (mainnet payment proof), GitHub Actions billing (CI), muse.ai re-login (the open tab shows the logged-out landing page — `?aymh_complete=1` is NOT a completed login).
