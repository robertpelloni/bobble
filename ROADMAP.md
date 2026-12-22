# OmniCore Roadmap

Major, long-term structural milestones and structural plans.

## Milestone 1: Universal Abstraction Engine & Core Crypto (Completed)
- Rust-based headless engine (`omnicore-engine`).
- SQLCipher cryptographic database with contact, mapping, thread, attachment, key_store, sync token, and message tables.
- Async tokio message dispatcher with multi-protocol fallback routing.
- Strong domain models for cross-protocol identity resolution and message delivery states.
- Fully documented database architecture in `omnicore-engine/SCHEMA.md`.

## Milestone 2: Desktop Shell & System Tray Integration (Completed)
- Tauri v2 desktop integration with native system tray icon and background server quit controls.
- Consolidated single-page multi-pane React dashboard prioritizing highest-value messaging, cross-protocol routing, and bridge management.
- Live bridge status control deck and routing monitor.

## Milestone 3: Protocol Bridges & Multipath Routing Integration (Skeleton complete — NO live delivery)
> **Corrected 2026-11-19 (v1.20.2):** this milestone previously said
> "Completed." What is complete is the bridge *skeletons* and the router
> that cascades between them. No bridge has a live transport: Matrix and
> Discord construct SDK clients that are never logged in or called, and
> the other six never contacted anything at all. As of v1.20.2 the
> production bridges return errors instead of faking deliveries, mock
> transports live behind explicit `new_mock()` constructors, and the
> remaining work — one real bridge, then a second — is the open
> milestone at the end of this roadmap.
- Matrix homeserver bridge skeleton (`matrix-sdk`; client constructed, never logged in, no sync).
- Signal Protocol IPC daemon bridge skeleton (`signald`; socket connect exists, send protocol not wired).
- Discord REST and gateway bridge skeleton (`serenity`; HTTP client constructed, never called).
- SimpleX Chat queue bridge skeleton (`simplex.rs`; mock only).
- Tox DHT P2P transport skeleton (`tox.rs`; mock only).
- GSM/LTE Cellular SMS modem bridge skeleton (`sms.rs`; mock only, no modem ever opened).
- macOS AppleScript / BlueBubbles iMessage relay bridge skeleton (`imessage.rs`; mock only).
- Dynamic `BridgeRegistry` and `MultipathRouter` executing sequential fallback cascades (real, tested — against mock transports).
- WebRTC & Matrix VoIP cross-protocol call session negotiation (`call.rs`).
- Standalone hardware appliance power and health telemetry (`telemetry.rs`).
- Offline outbox queue with exponential backoff and forward secrecy ratchet (`outbox.rs`).
- Tor onion service routing and SOCKS5 proxy adapter (`tor.rs`).
- Decentralized cryptographic identity cards and signature verification (`identity.rs`).
- Zero-knowledge encrypted cloud backup provider (`backup.rs`).
- Federated group channel synchronization with causal vector clocks (`federation.rs`).

## Milestone 4: Cross-Platform Shells, LAN Discovery & Mobile Deployment (Completed)
- React Native / Expo mobile application shell (`omnicore-mobile/`).
- Local P2P network peer discovery and beacon synchronization (`discovery.rs`).
- Multi-target bundling (Desktop + Android + iOS) with automated packaging pipeline (`scripts/bundle.sh`).
- Mobile daemon settings, Tor SOCKS5 proxy, and cryptographic identity pairing.

## Milestone 5: Production Hardening, Key Ratchets & Native Performance (Partially completed)
- Double Ratchet session persistence and X3DH-inspired pre-key bundles in SQLCipher key_store (`ratchet.rs`) — real crypto since v1.20.22: HMAC-SHA256 one-way chain stepping + HKDF-SHA256 chain derivation, 32-byte getrandom pre-keys signed by the publisher's Ed25519 identity key. Not yet full X3DH: the signed pre-key is not an X25519 DH key, so the handshake derives from a shared secret supplied by the transport rather than an asymmetric DH exchange (tracked below).
- WebSocket IPC daemon server with session-targeted event broadcasting (`server.rs`).
- Cross-platform federation and multi-tier cascade routing with circuit breakers (`router.rs`, `federation.rs`) — in-memory, tested against mock transports.
- ~~Matrix and Discord bridge delivery reliability and retry loops (`bridges/`)~~ — **removed as a claim (2026-11-19):** the "retry loops" printed an attempt line and returned success without sending anything. There is no live delivery to be reliable about yet; see the open milestone below.

## Milestone 6: Autonomous Hardware Appliance & Mesh Expansion (In Progress)
> Note (2026-11-19): the checked items below are in-memory implementations
> with tests — mesh relay, call/media pipelines, and appliance telemetry
> are simulations. None has run against live hardware or a live network,
> and the native drivers item below remains unchecked.
- [x] Standalone compute module appliance telemetry evaluation with automated cellular LTE failover and safe shutdown policies (`telemetry.rs`).
- [x] Multi-hop P2P mesh announcement format with hop limit decrement and transport tagging (`MeshTransportType`).
- [x] In-memory neighbor peer discovery caching (`PeerDiscovery::cache_peer`, `get_cached_peers`).
- [x] Multi-hop store-and-forward mesh packet relay across BLE and Wi-Fi Direct transports (`mesh.rs`).
- [x] BLE background GATT service and Wi-Fi Direct socket daemon coordinator (`MeshTransportDaemon` in `mesh.rs`).
- [ ] Physical Bluetooth HCI adapter binding and Android Wi-Fi P2P JNI drivers.
- [x] End-to-end audio/video call aggregation across WebRTC, Matrix VoIP, and Discord voice gateways (`call.rs`).
- [x] Multi-bridge optimal cascade execution with automated circuit-breaker bypass and metric updates (`router.rs`).
- [x] Starvation prevention and dynamic probe discovery across candidate bridges (`router.rs`).
- [x] Cryptographic payload digest integrity verification during cascading fallbacks (`router.rs`).
- [x] Cryptographic replay attack protection and nonce caching across cascading routes (`router.rs`).
- [x] Protocol bridge reliability hardening across iMessage and SMS Hayes AT modem drivers (`bridges/`).
- [x] Real-time bridge health diagnostics and anomaly detection for routing latency spikes and circuit locks (`telemetry.rs`).
- [x] Advanced RTP jitter buffer with sequence reordering and packet loss concealment pipeline (`call.rs`).
- [x] Native WebRTC audio track encoding and dynamic bit-rate adaptation (`call.rs`).
- [x] Video track simulcast and VP8/VP9 temporal layer switching (`VideoSimulcastController` in `call.rs`).
- [x] End-to-end encrypted screen sharing stream pipeline (`ScreenSharePipeline` in `call.rs`).
- [x] Hardware-accelerated zero-copy video frame buffer pool and format grabber (`VideoFramePool` in `call.rs`).
- [x] Dynamic spatial downsampling and color conversion pipeline (`VideoColorConverter` in `call.rs`).
- [x] Hardware-accelerated VAAPI/VideoToolbox encoder backend drivers (`HardwareVideoEncoder` in `call.rs`).
- [x] Hardware-accelerated NVDEC/V4L2 hardware video decoder pipeline (`HardwareVideoDecoder` in `call.rs`).
- [x] Hedged multi-path racing router (`route_hedged_racing`) with tail-latency hedging cutoff and circuit breaker dynamic cooldown jitter (`router.rs`).
- [x] Multi-bridge mesh relay hedged broadcast across federated multi-platform channels (`broadcast_event_via_hedged_racing` in `federation.rs`).
- [x] Adaptive multi-pass fallback retry router (`route_with_adaptive_fallback_retry` in `router.rs`).
- [x] Flapping network resilience with exponential circuit cooldown backoff (`route_with_flapping_resilience` in `router.rs`).
- [x] Federated batch event broadcast with concurrency rate limiting under heavy load (`broadcast_batch_events_via_router` in `federation.rs`).
- [x] Penalty-weighted route selection and proactive degradation avoidance (`route_with_penalty_weighted_cascade` in `router.rs`).
- [x] Cross-protocol address book translation and unified contact routing (`route_unified_message` in `router.rs`).
- [x] Store-and-forward mesh relay bridge gateway adapter (`MeshRelayBridgeAdapter` in `mesh.rs`).
- [x] Dynamic cross-protocol packet fragmentation and MTU adaptation (`route_with_fragmentation_adaptive_cascade` in `router.rs`).
- [x] Nostr censorship-resistant relay bridge (`NostrBridge` in `bridges/nostr.rs`).
- [x] Cross-protocol content transcoding and format sanitization (`route_with_transcoding_cascade` in `router.rs`).
- [x] Asymmetric network partition resilient broadcasting (`broadcast_event_with_partition_resilience` in `federation.rs`).
- [x] End-to-end cryptographic delivery receipt tracking and silent-drop cascade (`route_with_confirmed_receipt` in `router.rs`).
- [x] Bridge concurrency permit bounding and saturation-aware fallback cascade (`route_with_concurrency_bounded_cascade` in `router.rs`).
- [x] Route anomaly latency spike filtering and damped cascade routing (`route_with_anomaly_damped_cascade` in `router.rs`).
- [x] Multi-bridge egress deduplication ledger and exact-once delivery enforcement (`route_with_exact_once_deduplication` in `router.rs`).
- [ ] Full Milestone 6 verification and multi-node hardware test suite.

## Milestone 7: Consolidated Dashboard & Full Engine Representation (Completed, v1.1.0; Tier-3 backlog verified + committed v1.20.25)

> **2026-12-22 sync:** the Tier-3 parity backlog below passed the full gate green and committed as 1.20.25 (174 engine + 24 desktop + mobile/conformance/audit green). Remaining: live delivery (Milestone 8), native drivers, design-call leaves.
- [x] Single-page dashboard: former Bridges / Routing Monitor tab pages merged into the main page; layout ordered by value (Conversation center, People left, Bridges/Routing/Activity right rail, Security + Groups/Mesh/Calls + Engine bottom band).
- [x] Full engine representation: all omnicore-engine modules (23 MultipathRouter cascades, federation, calls/media, mesh/discovery, ratchet/identity/backup/Tor/reputation, outbox/telemetry/daemon/SQLCipher) surfaced with labels, tooltips, and engine-symbol citations.
- [x] Tauri commands for capabilities, routing profiles, security/Tor/identity export, network status, activity log, channels, and bridge probing; Nostr added as 8th desktop bridge.
- [x] System tray completed: show/hide, pause/resume workers, probe bridges (skeletons on mock transports), quit-servers-only, quit all.
- [x] Routing-profile selection wired into actual MultipathRouter execution (v1.1.1) and daemon subscriptions wired to WebSocketServer events (v1.2.0, live listener v1.3.0) — these two "Next" items were stale at the 2026-12-07 audit and are now closed.
- [x] Tier-3 parity backlog landed in tree 2026-12-21 (unverified, shell gate down, no version bump): engine thread replies (`reply_to_message_id` + quoted preview), per-thread disappearing TTLs (`thread_ttls` + `expires_at` + prune-on-read), pinned grid (`thread_pins`), 24h stories (`stories`), layout-variant program (`layout.ts` twins + `index.css` geometry), competitor geometry (avatar+name+preview+time+unread), brand token application, 5 new parity registry elements, 4 new engine tests, 7 new daemon RPCs, 7 new Tauri commands, web + mobile surfaces. Still missing: full gate (tsc + tests + smoke/conformance/reality-audit) + version bump + commit.

## Milestone 9: In-Messenger Payments — Monero + bobcoin (Shipped v1.20.5, hardening open)
- [x] Engine `payments.rs`: PaymentManager + MoneroWalletClient (monero-wallet-rpc JSON-RPC) + BobcoinClient (local Ed25519 block signing, consensus-exact incl. demurrage) + honest mocks/unconfigured placeholder.
- [x] SQLCipher `payment_requests` ledger with verbatim failure reasons (SCHEMA.md).
- [x] Desktop UI: Pay/Request form, thread payment cards, Payments & wallets panel, integer-only amount parsing.
- [x] Daemon JSON-RPC `GetWalletStatus` / `SendPayment` with honest 503/400 errors.
- [x] First live payment proof on a private regtest chain (v1.20.12): real monero-wallet-rpc (official v0.18.4.0 suite) built and broadcast real txs through the daemon surface; ledger rows written by `SendPayment` and promoted `sent → confirmed` by `CheckPaymentConfirmations` after real on-chain confirmations. Honest failure path proven live too (real wallet `error -19` surfaced verbatim as 502). Rig runbook + repeatable scripts (`daemon-smoke.mjs` / `daemon-send.mjs`) in DEPLOY.md. Public testnet attempted first and honestly unreachable from this network — documented.
- [ ] Mainnet / public-network payment proof (needs user: a staged mainnet `monero-wallet-rpc` + a second receiving address). Everything up to the wallet boundary is proven by the regtest rig.
- [x] Confirmation polling: observe XMR txs via `get_transfers` and bobcoin lattice blocks via `/blocks`, advancing ledger rows Requested→Sent→Confirmed automatically (v1.20.6; UI: “Check confirmations” button + activity feed).
- [x] Mobile payments UI (v1.20.7): `💸 Pay` tab in omnicore-mobile — wallet status, send/request forms, shared ledger view, Check confirmations — over daemon RPC `GetWalletStatus`/`SendPayment`/`GetPayments`/`CreatePaymentRequest`/`CheckPaymentConfirmations`.
- [x] Daemon-side ledger persistence (v1.20.7): `set_ledger` shares the SQLCipher `payment_requests` table with the daemon RPCs; desktop and mobile see the same rows.

## Milestone 8: First Live Bridge (Open — the actual product)
- [ ] Matrix bridge: real login (access token), sync, join room, send + receive against a real homeserver, proven end-to-end with a second account.
- [ ] Discord bot bridge: real bot token, send + receive in a real server.
- [ ] Re-run the MultipathRouter fallback cascade against the two live bridges and record a real cross-network delivery (e.g. Matrix → Discord) as the first live delivery proof.
- [ ] Only after the above: revisit Signal (signald JSON protocol), then SimpleX / SMS / others in priority order.

### Status after the 2026-12-07 E2E audit (v1.20.4)
Everything short of a live bridge is now verified end-to-end on the Windows host: live desktop app (WebView2 CDP) send path fails honestly instead of faking delivery, pre-keys round-trip through SQLCipher, backup create/verify round-trips (ChaCha20-Poly1305), identity import rejects tampered/malformed cards, group/person creation, LAN beacon discovery, tray lifecycle menu, and the daemon JSON-RPC answers real external WebSocket clients on ws://127.0.0.1:18765. Local suite green: 164 tests (142 engine + 22 UI) + frontend build + mobile typecheck, zero warnings. Remaining blockers are external: user credentials for the Matrix live bridge (Milestone 8), GitHub Actions billing lock (CI unverified upstream), and a human glance at native tray click-through. Muse.ai multi-model consensus on the Matrix-first plan was dispatched to the bobble main side chat (its internal browser began the sweep) but collection is blocked on muse.ai re-authentication.
