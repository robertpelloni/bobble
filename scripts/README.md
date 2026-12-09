# OmniCore scripts

**Use the unified launcher.** The five original single-purpose scripts still work, but everything they do is now available through one entry point (originals backed up in `archive/` — nothing was deleted).

| Task | Windows | Linux / macOS |
|---|---|---|
| Build frontend + Rust workspace | `.\scripts\omnicore.ps1 build` | `./scripts/omnicore.sh build` |
| Test (frontend build + mobile typecheck + amounts tests + wire-contract conformance + `cargo test --workspace`) | `.\scripts\omnicore.ps1 test` | `./scripts/omnicore.sh test` |
| Dev preview (Vite, port 1420) | `.\scripts\omnicore.ps1 dev` | `./scripts/omnicore.sh dev` |
| Run desktop app + system tray | `.\scripts\omnicore.ps1 run` | `./scripts/omnicore.sh run` |
| Package bundles | `.\scripts\omnicore.ps1 bundle all` | `./scripts/omnicore.sh bundle all` |
| Status (version, tools, git) | `.\scripts\omnicore.ps1 status` | `./scripts/omnicore.sh status` |

Legacy single-purpose scripts (`build.sh`, `test.sh`, `dev.sh`, `run.sh`) were byte-identical duplicates of the launcher commands; the top-level copies were removed in v1.18.1 and the originals remain in `archive/`. `bundle.sh` is NOT legacy — it is the active multi-target bundler invoked by both launchers' `bundle` command (its older version is in `archive/`).

## Windows build prerequisite (found 2026-11-13)

`rusqlite` with `bundled-sqlcipher` fails with `Missing environment variable OPENSSL_DIR` unless OpenSSL is discoverable. The PowerShell launcher auto-sets `OPENSSL_DIR=C:\Program Files\OpenSSL-Win64` when present. For raw `cargo` commands, set it first:

```powershell
$env:OPENSSL_DIR = 'C:\Program Files\OpenSSL-Win64'
# This OpenSSL layout keeps its import libs in lib\VC\x64\MD — without these
# two, a fresh target dir dies at link time with LNK1181 (libcrypto.lib).
$env:OPENSSL_LIB_DIR = 'C:\Program Files\OpenSSL-Win64\lib\VC\x64\MD'
$env:OPENSSL_INCLUDE_DIR = 'C:\Program Files\OpenSSL-Win64\include'
cargo test --workspace
```

Heavy builds are throttled so the machine stays responsive: Windows runs them at BelowNormal priority (`Invoke-BelowNormal`), the POSIX launcher uses `nice -n 10`. The two launchers are platform twins by design — Windows-only helpers (OpenSSL VC linker setup, BelowNormal) and POSIX equivalents (nice) intentionally differ.

| Full RPC command coverage (every daemon command + envelope abuse) | — | `node scripts/daemon-commands.mjs [ws://127.0.0.1:18765]` |
| Wire-contract conformance (enum ↔ MANUAL table ↔ smoke coverage, CI-safe) | `node scripts/wire-contract-conformance.mjs` | `node scripts/wire-contract-conformance.mjs` |
| Reality audit (theater detector — synthetic crypto / fake data / doc overclaim) | `node scripts/reality-audit.mjs` | `node scripts/reality-audit.mjs` |
| Cross-implementation consensus fuzz (Rust ↔ node Block.js oracle) | — | `node scripts/consensus-fuzz.mjs 300` |
