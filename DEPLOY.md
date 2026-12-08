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
