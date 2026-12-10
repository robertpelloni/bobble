# OmniCore TODO

Granular short-term features, immediate bug fixes, and explicit tasks.

> **Honesty pass (v1.20.2, 2026-11-19):** this list previously checked off
> "complete" bridges and live-sounding features that are in-memory
> simulations running against mock transports. Corrections below: bridge
> "complete" items are unchecked, simulated implementations are labeled
> *(simulated / in-memory only — not live-verified)*, and the one task
> that is the actual product is now at the top. Checked items without
> that label are engine/UI code that exists and is covered by tests
> against mock transports.

## Next — the actual product

- [ ] **Live-network credentialled delivery proof** (needs user: Matrix homeserver / signald / Discord token + host choice). Until this lands, bobble has never delivered a real message on any network. Planned order: Matrix first (SDK already a dependency), then a Discord bot as the second real bridge so fallback routing becomes meaningful.
- [x] **Regtest payment proof** (v1.20.12): real monero-wallet-rpc transactions ran end-to-end through the daemon surface — real txids broadcast and confirmed on a private regtest chain, ledger rows recorded and promoted `sent → confirmed`. Re-runnable via `scripts/daemon-send.mjs`; rig runbook in DEPLOY.md.
- [ ] **Mainnet payment proof** (needs user: a staged *mainnet* `monero-wallet-rpc` + a second receiving address). The regtest rig proves every code path up to the wallet boundary; public testnet was unreachable from this network (documented in DEPLOY.md).
- [x] Payment confirmation polling (v1.20.6): XMR via `get_transfers`, bobcoin via `/blocks` → auto-advance ledger rows Sent→Confirmed via the new **Check confirmations** action.
- [x] Mobile payments UI (v1.20.7): `💸 Pay` tab in omnicore-mobile — wallet status, send/request forms, shared ledger + confirmation check over the daemon payment RPCs.
- [x] Daemon-side ledger persistence (v1.20.7): `WebSocketServer::set_ledger` shares the SQLCipher `payment_requests` table; `GetPayments`/`CreatePaymentRequest`/`CheckPaymentConfirmations` RPCs serve mobile + CLI clients.

> **2026-12-07 E2E audit (v1.20.3→v1.20.4):** full sweep of the live desktop
> app (WebView2 CDP) + preview UI + daemon socket passed. Verified live:
> send fails honestly ("all candidate protocols exhausted" — no fake
> delivery), pre-key generate/consume decrements for real (10→9), backup
> create+verify round-trips (ChaCha20-Poly1305, checksums OK), identity
> import rejects garbage with a real parse error, person/group creation,
> LAN discovery (honest "no peers heard"), tray lifecycle menu, and all
> Tauri IPC calls return 200. Daemon JSON-RPC (ws://127.0.0.1:18765)
> answered GetStatus/SubscribeEvents/SyncFederation over a real external
> socket; SendMessage honest-errors 502. Fixed: `Some("ops-room")` Rust
> Debug leak in subscribe notices (engine server.rs + desktop main.rs).
> Found and repaired corrupt node_modules (typescript `_tsc.js`,
> lightningcss `.node`) in both UI and mobile. Test gate now includes
> mobile typecheck. Muse.ai multi-model consensus dispatch landed in the
> bobble main side chat and its internal browser began working, but the
> muse.ai session logged out mid-run (OTP wall) — response uncollected;
> user needs to log back in. GitHub Actions remains billing-locked, so CI
> is still unverified upstream (local suite is green: 164 passed).

- [x] Initialize core engine in Rust.
- [x] Implement secure database with SQLCipher.
- [x] Build dispatcher for cross-protocol message routing.
- [x] Implement ProtocolBridge trait and skeleton bridges (Matrix, Signal, Discord).
- [x] Initialize Tauri desktop UI and configure Cargo workspace.
- [x] Build full UI in React instead of raw HTML.
- [ ] Complete matrix bridge implementation. (Skeleton only: SDK client is constructed but never logged in; production send returns not-implemented as of v1.20.2. Completion = the live delivery proof above.)
- [ ] Complete signal bridge implementation. (Skeleton only: signald socket connect exists, JSON send protocol never wired; production send returns not-implemented as of v1.20.2.)
- [ ] Complete discord bridge implementation. (Skeleton only: bot HTTP client is constructed but never called; production send returns not-implemented as of v1.20.2.)
- [x] Implement native system tray icon and menu with server management in Tauri.
- [x] Consolidate dashboard UI into an intuitive single-page multi-pane layout.
- [x] Wire all backend bridges and metrics to frontend React dashboard.
- [x] Standardize global version tracking via VERSION.md (v0.4.0).
- [x] Organize build, dev, and test scripts in `scripts/`.
- [x] Define domain models (`ProtocolKind`, `UnifiedContact`, `DeliveryState`) and thread querying in `omnicore-engine`.
- [x] Implement automated timeout-driven fallback dispatching in `omnicore-engine`.
- [x] Harden SQLCipher pragmas and implement `threads`, `attachments`, and `key_store` tables.
- [x] Author comprehensive database schema document (`omnicore-engine/SCHEMA.md`).
- [x] Implement SimpleX Chat bridge in `omnicore-engine/src/bridges/simplex.rs`. *(skeleton/mock only — no live transport; production initialize returns not-implemented as of v1.20.2)*
- [x] Implement Tox DHT P2P bridge in `omnicore-engine/src/bridges/tox.rs`. *(skeleton/mock only — no live transport; production initialize returns not-implemented as of v1.20.2)*
- [x] Implement Cellular GSM/LTE SMS bridge in `omnicore-engine/src/bridges/sms.rs`. *(skeleton/mock only — no modem was ever opened; production initialize returns not-implemented as of v1.20.2)*
- [x] Establish React Native / Expo cross-platform mobile shell in `omnicore-mobile/`.
- [x] Implement `BridgeRegistry` and `MultipathRouter` integration across bridges.
- [x] Implement macOS AppleScript / BlueBubbles relay bridge in `omnicore-engine/src/bridges/imessage.rs`. *(skeleton/mock only — no relay was ever contacted; production initialize returns not-implemented as of v1.20.2)*
- [x] Implement local area network P2P peer discovery and beacon handling in `omnicore-engine/src/discovery.rs`.
- [x] Implement cross-protocol voice/video call session negotiation and WebRTC signaling in `omnicore-engine/src/call.rs`.
- [x] Implement standalone hardware power telemetry daemon in `omnicore-engine/src/telemetry.rs`.
- [x] Implement offline outbox queue with exponential backoff and forward secrecy ratchet in `omnicore-engine/src/outbox.rs`.
- [x] Implement Tor onion service routing and SOCKS5 proxy adapter in `omnicore-engine/src/tor.rs`. *(simulated / in-memory only — not live-verified; endpoint validation logic, no live Tor circuit proven)*
- [x] Implement decentralized cryptographic identity card export and signature verification in `omnicore-engine/src/identity.rs`.
- [x] Implement zero-knowledge encrypted cloud backup provider in `omnicore-engine/src/backup.rs`.
- [x] Implement federated group channel state replication with causal vector clocks in `omnicore-engine/src/federation.rs`.
- [x] Implement mobile shell settings with Tor, daemon connection, and cryptographic identity card management in `omnicore-mobile/src/screens/SettingsScreen.tsx`.
- [x] Add decentralized reputation scoring and spam defense heuristics in `omnicore-engine/src/reputation.rs`.
- [x] Implement end-to-end WebSocket proxy bridge connecting omnicore-mobile and omnicore-ui to omnicore-engine daemon in `omnicore-engine/src/server.rs`.
- [x] Implement decentralized key ratchets and pre-key bundles in `omnicore-engine/src/ratchet.rs`.
- [x] Implement compute module appliance telemetry evaluation with cellular failover and safe shutdown triggers in `omnicore-engine/src/telemetry.rs`. *(simulated / in-memory only — not live-verified; policy evaluation logic, no appliance hardware involved)*
- [x] Implement multi-hop mesh announcement with hop decrement and neighbor peer caching in `omnicore-engine/src/discovery.rs`.
- [x] Implement multi-hop packet store-and-forward mesh relay protocol over BLE and Wi-Fi Direct in `omnicore-engine/src/mesh.rs`. *(simulated / in-memory only — not live-verified; no BLE or Wi-Fi Direct transport exists, see the unchecked native-driver item below)*
- [x] Implement BLE GATT peripheral/central service daemon coordinator and TTL cache pruning in `omnicore-engine/src/mesh.rs`. *(simulated / in-memory only — not live-verified)*
- [ ] Implement native Bluetooth HCI adapter driver and Android Wi-Fi Direct socket listener.
- [x] Implement cross-protocol voice and video media gateway aggregation bridging WebRTC, Matrix VoIP, and Discord voice in `omnicore-engine/src/call.rs`. *(simulated / in-memory only — not live-verified; signaling state machine only, no media ever flowed)*
- [x] Implement optimal cascade routing with automated circuit-breaker bypass and metric updates in `omnicore-engine/src/router.rs`.
- [x] Implement RTP jitter buffer with sequence reordering and packet loss concealment in `omnicore-engine/src/call.rs`.
- [x] Harden `IMessageBridge` and `SmsBridge` with validation, retry loops, and iMessage-to-SMS fallback tests. *(validation and routing logic only — all tests run against mock transports)*
- [x] Implement dynamic bit-rate scaling and frame duration adaptation in `omnicore-engine/src/call.rs`.
- [x] Implement bridge health diagnostics and anomaly detection in `omnicore-engine/src/telemetry.rs`.
- [x] Implement starvation prevention and probe discovery in `omnicore-engine/src/router.rs`.
- [x] Implement cryptographic payload digest integrity verification across cascading fallbacks in `omnicore-engine/src/router.rs`.
- [x] Implement replay attack protection and nonce caching in `omnicore-engine/src/router.rs`.
- [x] Implement video simulcast and temporal resolution adaptation in `omnicore-engine/src/call.rs`. *(simulated / in-memory only — not live-verified)*
- [x] Implement end-to-end encrypted screen sharing pipeline in `omnicore-engine/src/call.rs`. *(simulated / in-memory only — not live-verified)*
- [x] Implement zero-copy video frame buffer pooling in `omnicore-engine/src/call.rs`. *(simulated / in-memory only — not live-verified)*
- [x] Implement dynamic spatial downsampling and YUV color space conversion in `omnicore-engine/src/call.rs`. *(simulated / in-memory only — not live-verified)*
- [x] Implement hardware-accelerated video encoder drivers and software fallback in `omnicore-engine/src/call.rs`. *(simulated / in-memory only — not live-verified; no hardware encoder was ever driven)*
- [x] Implement hardware-accelerated video decoder pipeline and IDR synchronization in `omnicore-engine/src/call.rs`. *(simulated / in-memory only — not live-verified; no hardware decoder was ever driven)*
- [x] Implement hedged multi-path racing router and circuit dynamic cooldown jitter in `omnicore-engine/src/router.rs`.
- [x] Implement multi-bridge mesh relay hedged broadcast in `omnicore-engine/src/federation.rs`. *(in-memory implementation + tests)*
- [x] Verify multi-bridge mesh relay hedged broadcast across 5 platforms. *(v1.20.23: two engine tests — mesh relay deep cascade (4 dead bridges + 1 live) and hedged racing across 5 registered bridges. Mock transports: this verifies routing/cascade logic, not live delivery to real networks — that still needs the credentialled delivery proof above. The racing test caught a real bug: `route_hedged_racing` only ever raced 2 candidates regardless of `max_parallel_candidates`, silently ignoring platforms 3-5; now it races the full candidate set and drains in completion order.)*
- [x] Implement adaptive multi-pass fallback retry routing with half-open circuit recovery in `omnicore-engine/src/router.rs`.
- [x] Implement flapping network resilience with exponential circuit cooldown backoff in `omnicore-engine/src/router.rs`.
- [x] Implement federated batch broadcast with concurrency rate limiting under heavy load in `omnicore-engine/src/federation.rs`.
- [x] Implement penalty-weighted route prioritization and degradation cascade in `omnicore-engine/src/router.rs`.
- [x] Implement cross-protocol dynamic address translation and unified message routing in `omnicore-engine/src/router.rs`.
- [x] Implement store-and-forward mesh relay bridge gateway adapter in `omnicore-engine/src/mesh.rs`.
- [x] Implement dynamic cross-protocol packet fragmentation and MTU adaptation in `omnicore-engine/src/router.rs`.
- [x] Implement Nostr decentralized relay protocol bridge in `omnicore-engine/src/bridges/nostr.rs`. *(skeleton/mock only — no relay was ever contacted and the "public key" is a hardcoded synthetic string; production initialize returns not-implemented as of v1.20.2)*
- [x] Implement dynamic content transcoding and format sanitization in `omnicore-engine/src/router.rs`.
- [x] Implement asymmetric network partition broadcast routing in `omnicore-engine/src/federation.rs`.
- [x] Implement end-to-end cryptographic delivery receipt tracking and silent-drop cascade in `omnicore-engine/src/router.rs`.
- [x] Implement bridge concurrency permit bounding and saturation fallback in `omnicore-engine/src/router.rs`.
- [x] Implement latency anomaly spike filtering and damped cascade routing in `omnicore-engine/src/router.rs`.
- [x] Implement multi-bridge egress deduplication ledger and exact-once delivery enforcement in `omnicore-engine/src/router.rs`.
- [x] Consolidate dashboard into a single page (no tabs) with every engine feature represented, labeled, and tooltip-explained (v1.1.0).
- [x] Add Nostr to the desktop bridge deck (was engine-only).
- [x] Complete system tray menu (pause/resume workers, probe, quit-servers-only, quit all).
- [x] Fix Tailwind v4 PostCSS build break; fix Windows OpenSSL/SQLCipher build guidance; add missing icon.ico and mobile tsconfig.
- [x] Unify scripts under scripts/omnicore.ps1 / omnicore.sh (originals archived).
- [x] Wire selected routing profile into MultipathRouter execution (v1.1.1: send_message executes the chosen strategy and reports the delivering protocol/state).
- [x] Subscribe desktop/mobile to WebSocketServer events (v1.2.0: desktop in-process session + RPC subscribe + send broadcasts; mobile WebSocket daemon client). Real TCP/WebSocket listener shipped in v1.3.0.
- [ ] Native Bluetooth HCI adapter + Android Wi-Fi Direct JNI (carried over; mesh shows 0 peers until then).
- [ ] Live-test native tray on Windows (left-click show, quit-servers-only) on a real desktop session.
- [ ] Restore direct registry.npmjs.org installs (TLS alert seen 2026-11-13; mirror registry used as workaround — environment/network issue, see HANDOFF).

- [ ] Human tray click-through check on Windows (left-click show, Pause workers, Quit servers only) while the app runs.
- [x] Expo 58 / React Native 0.88 migration (shipped in v1.17.0; dependabot PR #5 superseded, no longer open).
- [x] Identity card import + pairing in the Security panel (v1.18.0: QR/JSON import verifies the signature, adds the peer to People deduped by unified_id, tampered cards rejected).
- [x] Interactive pre-key bundles in the Security panel (v1.18.0: generate ephemeral PreKeyBundle, consume one-time prekeys singly, exhaustion errors).
- [x] Sign IdentityCard display_name (v1.18.0 security fix: re-labeled cards now fail verification).
- [x] Real attachments in the composer (v1.19.0: file picker, SHA-256, SQLCipher attachments row linked to a message, restore on launch; 2 MiB IPC limit).
- [x] Live LAN peer discovery (v1.20.0: UDP 47654 beacon broadcast + listen, PeerDiscovery cache, heard peers listed in Groups/mesh; native BT/Wi-Fi drivers still pending below).
