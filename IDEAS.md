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
