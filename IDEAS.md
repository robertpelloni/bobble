# OmniCore Ideas

For each repo, think creatively to generate aggressive ideas for pivots, refactoring, re-architecting, language porting, or feature expansions. Go nuts.

- Payments-as-a-routing-layer: fee-estimating multipath value transfer — split one payment across XMR + BOB + (future) BTC/LN legs with atomic-ish settle-or-refund per leg, the payment twin of the multipath router.
- Pay-to-DHT / pay-to-discover: micropay-gated contact introducers and spam-proof group invites (a 0.0001 XMR bond per unsolicited DM, refunded on accept).
- Demurrage-aware treasury bots for bobcoin's dance economy: auto-rebalance, gift-dropping, and scripted "pay what you feel" shows where receipts ARE the applause.
- Stealth-address payments threaded through messaging metadata: pay any contact by their verified safety number, no address exchange at all (Monero subaddresses derived per-thread).
- Payment proofs as a first-class attachment type: signed Merkle receipts over SQLCipher ledger rows, exportable and independently auditable.
- Cross-device payment intents over the federation mesh: approve on phone, settle on desktop, ledger synced via the SAME delta-sync algorithm as events.

- Implement LLM-based intelligent auto-reply system with local models (llama.cpp or Ollama).
- Build custom hardware appliance for standalone 24/7 routing (Raspberry Pi CM4 compute module with cellular modem hat).
- Automated P2P Mesh Routing fallback when WAN is severed (using Libp2p or Tox DHT).
- Zero-Knowledge multi-device key ratchet synchronization via encrypted Matrix state events.
- Audio / Video call aggregation bridging WebRTC, Discord Voice, Matrix VoIP, and Signal calling.
- Port the consolidated dashboard layout to the mobile shell (People/Conversation/Bridges stack with the same routing-profile picker).
- Make routing profiles executable presets: map each dashboard profile to a concrete MultipathRouter strategy chain and show per-message which strategy delivered it.
- Tray v2: dynamic tray title showing connected-bridge count and paused state; per-bridge submenu toggles.
- One-click diagnostics bundle: export Activity log + capability map + telemetry as a shareable support report.

## Aggressive ideas — 2026-12-08 brainstorm (post v1.20.12, ground truth: payments proven live on regtest)

**Ports & re-architecture:**
- **WASM core**: compile `omnicore-engine` (money math, router, ledger) to WASM and drive desktop, mobile, and a web client from ONE core. Kills the parity-test tax forever — the mobile `amounts.ts` twin becomes an FFI call instead of a mirror.
- **KMM shared payments module** (lighter than WASM): Kotlin/Swift bindings over the Rust payments core via uniffi, so iOS/Android money code stops being hand-mirrored TypeScript.
- **Request-correlated RPC envelope**: today the mobile daemon client resolves responses FIFO because the protocol has no ids. Add an optional `id` to the envelope (echoed in responses) — backward compatible, removes the queue-ordering fragility entirely.
- **Value-first pivot**: make the payment card THE primitive message type — a "paywalled thread" where access is a micropayment, receipts are attachments, and the conversation list doubles as a balance sheet. The messenger becomes the wallet UI, not a chat app with a pay button.

**Rigs, proofs, and honesty tooling:**
- **Bobcoin live-proof rig** (mirror of the Monero regtest rig): spin a local `bobcoin-consensus` node, prove `BobcoinClient` end-to-end — lattice block signing → `/blocks` confirmation — so the second asset gets the same live pedigree XMR now has.
- **`scripts/rig-up.ps1`**: one-command provisioning of the whole live-payment rig (monerod --regtest, 2 wallet-rpcs, funded via generateblocks). Turns the DEPLOY.md runbook into an executable; makes "can I trust this payment code?" a 3-minute question.
- **Honesty-pact fuzz harness**: property tests that feed wallet backends malformed/fraudulent responses (lying balances, truncated txids, 200-with-garbage) and assert every failure surfaces verbatim — a regression gate for the honesty contract itself.
- **Malicious-node simulation**: point the rig at a stub daemon that lies about confirmations and prove the ledger never promotes a row without real evidence.

**Product surface:**
- **QR payment intents**: generate a payment request (address + amount + memo + expiry) as a QR for in-person settling; scan-to-pay from mobile; works over the existing `CreatePaymentRequest` rows.
- **Offline deferred settlement**: queue payments when all bridges are down (the router already knows), flush on reconnect with per-payment receipts — messaging-grade store-and-forward applied to money.
- **Per-bridge circuit breakers with visible telemetry**: exponential backoff + health score per bridge, surfaced in the tray tooltip and dashboard (Tray v2 idea above, upgraded: the tray becomes the honest-liveness dashboard).
- **Agent-facing payment tools**: expose the daemon RPC as a tool schema (MCP-style) so assistants can draft/request payments under explicit user approval — the daemon surface is already 90% of the contract.
- **Air-gapped signing for bobcoin keys**: QR-based PSBT-style flow so the signing key never touches a networked process — the in-memory key policy, made hardware-grade.

## v1.20.13-era aggressive ideas (post live-proof brainstorm)

1. **Cross-implementation consensus fuzzer.** The JS `consensusReplica` proved the Rust
   block-builder byte-compatible once, by hand. Turn that into a property fuzzer: generate
   thousands of random block shapes in Rust, hash them with both implementations, assert
   byte-equality every time. A drift bug in consensus code is the one bug class that
   loses real money silently — hunt it mechanically.
   **→ SHIPPED (v1.20.14):** `scripts/consensus-fuzz.mjs` + 300 pinned vectors +
   `test_consensus_fuzz_vectors_match_node_block_js`. It found 3 real drift bugs
   on first contact (float formatting, key order, float-parse ULP). Keep it
   running; regenerate vectors only with the same seed/shape matrix.
2. **Theater detector (productizable).** This session got burned by demo surfaces returning
   `Math.random()` hashes and per-boot random wallets. Build a static+dynamic "reality
   audit" CLI that flags: random-valued "hashes", unbacked balances, keys regenerated per
   boot, endpoints returning constants. Every crypto project ships rigs like this; a
   reusable truth-auditor is honestly a product in itself.
3. **Generated wire-contract conformance kit.** `daemon-commands.mjs` enumerates commands by
   hand; the enum in server.rs is the truth. A build-step that derives the command table
   (and the MANUAL's contract table!) from the serde types would make docs/tests
   undeceivable — they regenerate or the build fails.
   **→ SHIPPED (v1.20.15):** `scripts/wire-contract-conformance.mjs` parses the
   `DaemonRequest`/`DaemonResponse` enums out of `server.rs` and fails the build on any
   drift against the MANUAL table (commands, payload field names, optionality) and the
   smoke's coverage (phantom commands/keys included). Negative-tested; `--write` appends
   missing rows without clobbering curated annotations. Wired into both gates' `test`.
4. **Tamper-evident ledger receipts.** Hash-chain the ledger rows (row N commits to row
   N-1's hash) and export portable receipt files. "Verify my payment" becomes a
   self-contained artifact anyone can check offline, no daemon trust required.
5. **WASM engine core for mobile.** Compile the pure functions (amounts, hashing, block
   building) to WASM and load them in Expo — mobile runs the SAME Rust, so the TS parity
   vectors eventually retire by construction rather than by maintenance.
6. **Adaptive bridge routing (contextual bandit).** The activity ledger already records
   per-contact per-bridge delivery outcomes. Learn success rates and route adaptively
   instead of the static primary→fallback order; the dispatcher's fallback tree becomes
   a ranked policy that improves with use.
7. **Demurrage-aware BOB UX.** BOB balances decay live (we watched 999M → 999.9M drift).
   Show projected balance-at-send-time, auto-refresh timers, and a tooltip explaining
   demurrage — nobody expects a balance that shrinks while they look at it.
8. **Multi-model consensus harness as a script.** Codify the decision-debate pattern: a
   doc goes to N models, critiques are collected and diffed, consensus vs dissent gets
   filed as an ADR. Make the "go ask other models" discipline reproducible instead of
   ad-hoc.
9. **Mesh outbox propagation.** The offline outbox plus the mesh daemon compose naturally:
   queued messages could propagate peer-to-peer over BLE/Wi-Fi Direct when a bridge is
   unreachable — disaster-tolerant messaging with the pieces we already have.
10. **Portable identity cards v2 (QR + safety numbers).** Signal-style cross-bridge
    fingerprints, scannable in person, making identity verification a first-class UX
    moment rather than a settings-panel afterthought.
