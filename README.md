# bobble (OmniCore)

A messaging aggregator that aims to unify multiple platforms — Signal, SimpleX, Matrix, Tox, Discord, iMessage, and SMS — into a single desktop and mobile client, with multi-path fallback routing across networks (e.g. Signal → Matrix → SMS).

## Status

**Active development (v1.20.28).** Last significant activity: **2026-12-22** — stale dashboard counts fixed after the first desktop CDP crawl (v1.20.28); bridge toggles probe the real transport (v1.20.27); typing indicators shipped (v1.20.26); Tier-1 parity pile gate green (threads, pins, TTLs, stories, layout variants, brand plumbing, honesty defaults) plus uiMode-twin, pin-ordering, and self-reply fixes (v1.20.25); message reactions end to end (v1.20.24), Ed25519-signed federation events + receipts (v1.20.21), HMAC-SHA256/HKDF-SHA256 ratchet stepping + signed pre-keys with an empty reality-audit ledger (v1.20.22), 5-platform hedged-racing fix (v1.20.23), plus in-messenger **payments (Monero + bobcoin)** across every surface (v1.20.5–v1.20.8, v1.20.12–v1.20.13 live proofs) and repeatable audit tooling (`scripts/daemon-smoke.mjs`, `scripts/cdp-sweep.mjs`, wire-contract conformance, reality-audit). Earlier: attachments over SQLCipher (v1.19.0), LAN peer discovery (v1.20.0), and the v1.20.2 honesty pass — the bridges no longer fake delivery (see below). See `CHANGELOG.md` and `MANUAL.md` for the full history back to the consolidated single-page dashboard in v1.1.0.

This is an ambitious, early-stage project. A standalone release binary is verified to launch, serve its embedded UI, and route messages through the engine's router over the local daemon (ws://127.0.0.1:18765); **no live cross-platform network delivery has been proven yet** — all 8 protocol bridges are mocks/skeletons without credentialled transports. As of v1.20.2 the production bridges say so in code: they return errors instead of reporting success for messages that never left the machine, and simulated transports exist only behind explicit `new_mock()` constructors used by tests. Desktop/daemon sends therefore now fail or queue to the outbox honestly until the first live bridge lands (Matrix is the planned first one).

## Architecture

Headless Rust core + multi-target UI:

- **`omnicore-engine`** — Rust core: SQLCipher encrypted storage (AES-256-GCM, PBKDF2-HMAC-SHA512), multi-path protocol fallback router, federation with vector clocks and deterministic conflict resolution, Double Ratchet sessions and pre-keys, Tor SOCKS5 routing, zero-knowledge cloud backup, QR identity pairing, and **payments** (`payments.rs`: monero-wallet-rpc client, bobcoin lattice client with consensus-exact Ed25519 block signing, SQLCipher `payment_requests` ledger). Schema documented in `omnicore-engine/SCHEMA.md`. Note: the router, federation, call, and mesh modules are real code with tests, but they operate in-memory / against mock transports — none of it is verified against live networks or hardware. Payments uphold the same honesty contract: `Ok`/txid only for a real wallet-backend handoff; bobcoin is experimental (no live chain or value).
- **`omnicore-ui`** — Tauri v2 + React 19 desktop client with system tray; one consolidated dashboard page (People | Conversation | Bridges/Routing/Activity | Security incl. Payments & wallets, Groups/Mesh/Calls, Engine). User guide: `MANUAL.md`.
- **`omnicore-mobile`** — React Native + Expo app with conversation feeds, bridge status cards, a `💸 Pay` payments tab (wallet status, send/request, ledger, confirmations — all over the daemon RPC), and settings.

Protocol bridges (all 8 are mock/skeleton — no live transport yet): Signal (signald IPC), Matrix (SDK client constructed, never logged in), Discord (bot HTTP client constructed, never called), SimpleX (queue), Tox (DHT), SMS (modem), Nostr (relay pool), and a macOS iMessage relay.

## Build & run

Unified launchers in `scripts/` (see `scripts/README.md`; legacy scripts kept in `scripts/archive/`):

```powershell
.\scripts\omnicore.ps1 build   # frontend + Rust workspace
.\scripts\omnicore.ps1 test    # frontend build + cargo test --workspace
.\scripts\omnicore.ps1 dev     # Vite preview on http://localhost:1420
.\scripts\omnicore.ps1 run     # desktop Tauri app + system tray
```
