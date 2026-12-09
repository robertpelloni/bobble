# OmniCore Vision

Comprehensive, extreme-detail outline of the project's ultimate goal, core foundational concepts, and user-satisfaction design.

OmniCore is a universal, fully featured next-generation universal messaging client that bridges Signal, Simplex, Molly, LINE, Matrix, Tox, Discord, iMessage, RCS, Android Messaging, and SMS.
It uses a Headless Core + Multi-Client UI Architecture built on a Rust universal abstraction layer.

## The Ultimate Goal

One app where a person reaches anyone on any network — and pays anyone on any asset — without fragmentation, without custodians, and without the software ever lying to them about what happened.

Two halves of the same promise:

1. **Universal messaging**: a message to "my friend" routes over whatever network reaches them (Signal → Matrix → SMS fallback), arriving in one thread regardless of transport.
2. **Universal value**: a payment to "my friend" settles on the asset's real chain (Monero, bobcoin, and future assets), with a verifiable trail — and zero custodians between the user and their keys.

The unifying principle is **honesty of the interface**: the software says exactly what is true. The wallet shows a real balance or an explicit error, never a placeholder. A payment shows a real txid or a verbatim backend error, never a fabricated hash. A bridge shows its actual connection state. If the backend is down, the UI says so — it does not improvise.

## Core Foundational Concepts

### 1. The Honesty Contract (architecture-level, not policy-level)

Honesty is enforced by construction, not by discipline:

- **All money is integer base units (`u64`)** end to end. No `f64` in the money path, ever — floating point loses satoshis/piconeros and prints lossy numbers. Formatting happens at the edge, and `formatBase` refuses to render amounts beyond `Number.MAX_SAFE_INTEGER` rather than printing fabricated values.
- **One parser, parity-locked**: `parse_amount` is the single amount parser; mobile `amounts.ts` mirrors it in BigInt digit-string math with byte-identical test vectors (v1.20.10), so desktop/mobile drift turns one suite red.
- **Verbatim error surfacing**: backend errors reach the user un-sanitized (Rust → JSON-`Error` variant → TypeScript `text` field, no truncation). A 502 says "Payment failed: wallet RPC error 400: not enough outputs" — the real reason — not "something went wrong".
- **Never fabricate artifacts**: txids, receipts, block hashes, and balances come from tool/live-system output or the response plainly says none exists. This is enforced in tests (`daemon-smoke.mjs` asserts no `Ok` payment response lacks a ledger row + real txid).
- **Proof over claim**: milestone achievements are demonstrated live (Monero tx `c35051bf…` and bobcoin block `542c158d…`, both `sent → confirmed` through the daemon surface), not asserted. "Live" means a fresh tool call returned it this session.

### 2. Headless Core + Multi-Client UI

The Rust engine (`omnicore-engine`) is the product's truth: message-store model, provider abstraction, amounts, payments, chains, contacts, channels, hops, ports. The desktop (Tauri) and mobile clients are views onto it. A daemon (WS JSON-RPC, port 18765) exposes the same engine to any client — the mobile app talks to the same ledger the desktop shows.

Corollary: **cross-surface parity is a contract**. Same numbers, same errors, same semantics on desktop, mobile, and daemon. Where surfaces must duplicate logic (TS vs Rust), parity is enforced by shared byte-identical vectors, not hope.

### 3. Unhosted Cryptography (VRL-1)

Keys belong to the user. No custodian, no admin key, no server-side re-encryption, no privileged operator path. Every primitive traces to a user-held key: the lock screen opens the encrypted store; the signature chain signs with the unlocked key; bobcoin derives from mnemonic → SHA-256 → nacl → base58 exactly as the node does. The trust architecture is documented in `TRUST_ARCHITECTURE.md` (VRL-1: runtime-verifiable claims only).

### 4. Plan/Apply Split

Operations that must touch both a network and the database plan first (no locks held across `await`) then apply. The `Database` is `Send + !Sync`; holding a mutex across a network call both deadlocks-by-design and poisons-on-panic. Restore paths recover poisoned locks via `into_inner()` — a poisoned mutex still holds recoverable data, and partial rows are tolerated (v1.20.11).

### 5. Zero-Dependency Verification Tooling

The audit scripts (`daemon-smoke.mjs`, `daemon-send.mjs`, `cdp-sweep.mjs`, money-math tests) are deliberately dependency-free Node. They must run on a bare machine against a live daemon and cannot themselves be compromised by supply-chain drift. Honesty tooling that depends on the thing it audits is theater.

### 6. Demo Theater Is Documented, Not Trusted

The bobcoin workspace ships demo services whose outputs are fake by design (game-server `/mint` hashes are `Math.random()`; its wallet is per-boot random). The vision includes *recognizing* theater: rig documentation names every fake surface explicitly so no agent or human mistakes display hashes for real sends.

## User-Satisfaction Architecture

1. **Zero Fragmentation**: Users communicate with a single person across any platform without needing to switch apps or guess where the recipient is active.
2. **Autonomous Fallback Routing**: When primary transmission fails or times out, the dispatcher transparently falls back to secondary and tertiary networks (e.g. Signal -> Matrix -> SMS).
3. **Consolidated High-Value Dashboard**: A unified single-page interface gives immediate access to active conversations, contact routing rules, and bridge health without buried menus or scattered windows.
4. **Desktop Native Presence**: An integrated system tray service keeps routing workers running continuously in the background while providing quick window toggles and server management.
5. **Consolidated High-Value Dashboard (v1.1.0)**: A unified single-page interface gives immediate access to active conversations, contact routing rules, and bridge health without buried menus or scattered windows. Former Bridges and Routing Monitor pages were merged into the main page; the bottom band carries Security, Groups/Mesh/Calls, and the full Engine capability map. Ordering principle: the conversation is the product — everything else on the page exists to make one person's message arrive.
6. **Explain Everything In Place**: Every control carries a descriptive label and an accessible tooltip naming what it does, what happens on failure, and (for engine features) the exact Rust symbol that implements it. No feature may exist only in the backend.
7. **Quit What You Started**: The system tray can pause workers, probe bridges, quit servers without closing the window, or quit everything — from the OS tray or the in-app Tray menu.
8. **Never Lie About Money (v1.20.x)**: Balances, sends, and confirmations show real chain state or an explicit error. A send button that cannot reach the backend disables itself with the reason attached. Amounts are exact to the base unit on every surface.
9. **Payments Are a Conversation**: Send/receive lives where the conversation is — the send button is docked to the thread by default (v1.20.4) — because paying a friend is part of talking to them.
10. **Real Errors Beat Polite Ones**: When a wallet RPC fails, the user sees the wallet RPC's actual complaint. A sanitized lie costs the user a wrong decision; the truth costs one frown.

## Where This Lands

The end state is an app a person installs, adds their accounts and keys to, and then *stops noticing the plumbing*: messages reach people, payments settle with receipts, and the interface never invents a result. Everything in `ROADMAP.md` — live bridge delivery, mainnet payments, CI, mobile release — is a step toward that seamlessness, and every step is proven live before it is called done.
