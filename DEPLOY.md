# OmniCore Deployment

The latest, highly detailed deployment and environment setup instructions.

## Prerequisites
- Rust toolchain (1.78+ recommended, 2021 edition)
- Node.js (v18+ or v20+) and npm
- Linux System Packages (Debian/Ubuntu):
  `sudo apt-get install -y libglib2.0-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev`

## Build
Run the automated build script:
```bash
./scripts/omnicore.sh build
```
Or build components individually:
```bash
cd omnicore-ui/ui && npm install && npm run build
cargo build --workspace
```

### Debug runs need the Vite server (learned v1.20.8)
The debug binary loads `devUrl: http://localhost:1420` — it does NOT embed
the built UI. If nothing is serving port 1420, the window renders an
`ERR_CONNECTION_REFUSED` page, `init_engine` never runs, and the daemon
never binds `:18765` (silent failure!). Always start the frontend first:

```powershell
.\scripts\omnicore.ps1 dev     # Vite preview on :1420 (serves ui/dist)
.\scripts\omnicore.ps1 run     # then the desktop app
```
A release build (`omnicore.ps1 bundle desktop`) embeds `ui/dist` and needs
no Vite. Audit tooling: `node scripts/daemon-smoke.mjs` (daemon RPC
honesty assertions) and `node scripts/cdp-sweep.mjs` (UI sweep via WebView2
CDP; launch the app with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9223`).

## Payments configuration (Monero + bobcoin)
Payments work out of the box against local defaults and fail honestly when
backends are absent (every error is surfaced verbatim in the UI/daemon —
nothing is simulated in production). Optional environment variables:

| Variable | Default | Meaning |
|---|---|---|
| `OMNICORE_MONERO_WALLET_RPC` | `http://127.0.0.1:18083/json_rpc` | monero-wallet-rpc JSON-RPC endpoint. OmniCore never holds Monero keys — run your own wallet-rpc (`monero-wallet-rpc --wallet-file ... --rpc-bind-port 18083`). |
| `OMNICORE_BOBCOIN_ENDPOINT` | `http://127.0.0.1:3000` | bobcoin-consensus node base URL (`node server.js` in bobcoin/bobcoin-consensus). EXPERIMENTAL: no live chain, no economic value. |
| `OMNICORE_BOBCOIN_MNEMONIC` | *(unset)* | Bobcoin key material (seed = SHA-256(mnemonic)[0..32], same as bobcoin's cryptoUtils.js). Unset = bobcoin wallet "not configured" with setup hints. Held in memory only; never persisted to the ledger. |

Daemon JSON-RPC (ws://127.0.0.1:18765) payment methods: `GetWalletStatus`
and `SendPayment {asset, amount_base, to, memo}` (amount_base = integer
piconero for XMR, 1e-6 BOB for BOB). Ledger persistence lives in the
desktop payment commands; daemon sends are direct wallet handoffs that
return the txid only on real acceptance.

## Running
Run the desktop app:
```bash
./scripts/omnicore.sh run
```
Or start the frontend live preview:
```bash
./scripts/omnicore.sh dev
```

## Testing
Run the complete automated test suite:
```bash
./scripts/omnicore.sh test
```

## Windows notes (verified 2026-11-13)
- Set `$env:OPENSSL_DIR = 'C:\Program Files\OpenSSL-Win64'` before raw `cargo` commands (bundled SQLCipher), or use `scripts\omnicore.ps1` which auto-detects it.
- `omnicore-ui/icons/icon.ico` is required by tauri-build on Windows (generated from `icon.png`).
- If `npm install` fails with `ERR_SSL_TLSV1_ALERT_PROTOCOL_VERSION` against registry.npmjs.org, install with `--registry https://registry.npmmirror.com` and rewrite the lockfile `resolved` URLs back to registry.npmjs.org (integrity hashes are registry-independent).
- Verified: `npm run build` (tsc + Vite) passes; `cargo test --workspace` = 154 passed (v1.18.0); `cargo build -p omnicore-ui` produces `target/debug/omnicore-ui.exe`; Vite dev server serves HTTP 200 on port 1420 (allow ~7s startup).

## Live Payment Rig (Monero regtest) — proven 2026-12-08, v1.20.12

The payment path is proven end-to-end against a REAL monero-wallet-rpc on a
private regtest chain ("fakechain"). Public Monero **testnet** was attempted
first and is documented here as honestly unreachable from a filtered
workstation network: known public testnet nodes (ditatompel :28089/:443, rino
:28081) timed out while mainstream ports (18081, 443) answered fine, and the
testnet network itself has few stable public nodes. The regtest rig exercises
identical wallet-rpc code paths (real ring signatures, real blocks, real
confirmations) minus public-network delivery.

### Rig setup (all under workspace/tools/monero, outside the repo)

1. Official CLI suite v0.18.4.0 from downloads.getmonero.org (win64 zip).
2. `monerod.exe --regtest --fixed-difficulty 1 --offline --rpc-bind-ip 127.0.0.1 --disable-rpc-ban`
   — NOTE: `--regtest` binds RPC on **18081** (mainnet port), not 28081.
3. Two wallets via `monero-wallet-rpc.exe --daemon-address 127.0.0.1:18081
   --rpc-bind-port 28083|28084 --disable-rpc-login --trusted-daemon
   --allow-mismatched-daemon-version --wallet-dir <dir>` — wallets created via
   the `create_wallet` JSON-RPC method (wallet-rpc has NO --generate-new-wallet
   flag; that is wallet-cli only).
   - `--allow-mismatched-daemon-version` is REQUIRED: fakechain's collapsed
     hard-fork table (v16 @ height 1) trips wallet2's fork-version check
     ("Unexpected hard fork version v16 at height 1") — upstream monero issue
     #8600, fixed by this flag.
   - Wallets run WITHOUT `--testnet` (fakechain uses mainnet address format).
4. Fund: `generateblocks` on the daemon mines instantly to a wallet address.
   Coinbase unlock is 60 blocks; ring size 16 needs >=17 mature outputs before
   a send succeeds (otherwise the honest `error -19: not enough outputs`).
5. Point OmniCore at a wallet: `OMNICORE_MONERO_WALLET_RPC=http://127.0.0.1:28083/json_rpc`
   (the `/json_rpc` path is REQUIRED — the client posts to the URL verbatim).
6. Proof scripts: `node scripts/daemon-smoke.mjs` (read-only surface) then
   `OMNICORE_SEND_TO=<addr> node scripts/daemon-send.mjs` (real send; refuses
   without the env var) and `node scripts/daemon-send.mjs --check` (ledger +
   confirmation verification). Wallets must be `refresh`ed between mining and
   confirmation checks or the observer reports stale confirmation counts.

### Proven live (2026-12-08)

- GetWalletStatus: `connected:true`, real address, real balances.
- SendPayment: real txids `9cd2d7c9…707664` and `c35051bf…97e68` broadcast.
- Honest failure path: real wallet `error -19` surfaced verbatim as 502.
- Ledger row written by the daemon SendPayment (`ledger_row_id:7`) and
  promoted `sent → confirmed` by CheckPaymentConfirmations after 10+ confs.

### Windows launch gotchas (hit live)

- PowerShell `Start-Process` fails with a `Home`/`HOME` dictionary error when
  git-bash exported `HOME` — `Remove-Item Env:HOME` first.
- `--password ''` is rejected by PowerShell argument validation; use `--password=`.
- A running `omnicore-ui.exe` locks the binary: `cargo build` fails with
  "Access is denied (os error 5)" — kill the app before rebuilding.

## Bobcoin Live Rig — proven 2026-12-08 (v1.20.13)

BOB's payment path is proven end-to-end against a real `bobcoin-consensus`
lattice (Node-Lattice v8.97.0). Setup, honestly:

1. `node bobcoin-consensus/server.js` with `LATTICE_PORT=4200` (4000 is
   occupied by an unrelated service on this workstation).
2. SPoRA supernode: `node supertorrent/server.js` (:8081) — REQUIRED for
   open blocks (the verifier reads `spora.challenge`).
3. Open the QA account: `node <tools>/bobcoin-open.mjs` — on an empty
   lattice (chains==0) it uses the legitimate `SYSTEM_GENESIS` open path
   (Lattice.js:251); otherwise it follows the casino.js mint flow.
4. Point OmniCore: `OMNICORE_BOBCOIN_ENDPOINT=http://127.0.0.1:4200` +
   `OMNICORE_BOBCOIN_MNEMONIC=<any test phrase>` (derivation is
   SHA-256->nacl->base58, identical to the node's cryptoUtils.js).
5. Proof: `OMNICORE_SEND_ASSET=bobcoin OMNICORE_SEND_TO=<account>
   node scripts/daemon-send.mjs` then `--check`.

**Do not trust the demo game-server (:3001) `/mint`** — its hashes are
`Math.random()` display theater and its SYSTEM_WALLET is per-boot random
(`generateKeypair()`); it never creates a real lattice send.

**Two consensus-adjacent bugs found and fixed by this rig:**
- bobcoin-consensus/server.js `/process` dropped `height`/`staked_balance`
  during block reconstruction (constructor defaults 0) → every post-open
  block failed `height === frontier.height + 1` ("Invalid link") for ANY
  client. Fixed there (2 fields).
- omnicore-engine `build_send_block` sent `spora: null` → the verifier
  crashed reading `spora.challenge`. Fixed: the challenge is
  `parseInt(previousHash.substr(0,8),16)` and is derivable locally
  (Lattice.js:220-227 only enforces that field).

Note: bobcoin has live demurrage — stored block balances decay on read;
`bob_apply_demurrage` in payments.rs mirrors the node's formula so the
send-balance invariant holds exactly.
