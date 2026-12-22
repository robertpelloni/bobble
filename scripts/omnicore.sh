#!/usr/bin/env bash
# OmniCore unified launcher (Linux/macOS) — supersedes the five single-purpose
# scripts in this folder. Originals are kept and archived under scripts/archive/.
# Usage: ./scripts/omnicore.sh build|test|dev|run|bundle [target]|status
set -euo pipefail
cd "$(dirname "$0")/.."
cmd="${1:-status}"
case "$cmd" in
  build)
    # SQLCipher needs OpenSSL headers on some distros; fail early with guidance.
    (cd omnicore-ui/ui && npm install && npm run build)
    # Keep the host responsive during heavy Rust builds.
    if command -v nice >/dev/null 2>&1; then nice -n 10 cargo build --workspace; else cargo build --workspace; fi
    echo "=== OmniCore build successful ===" ;;
  test)
    (cd omnicore-ui/ui && npm run build)
    # Mobile typecheck (v1.20.3): tsc via node directly — npx from a
    # node_modules-only cwd fails to resolve its own CLI.
    (cd omnicore-mobile && node node_modules/typescript/bin/tsc --noEmit)
    # Mobile money-math unit tests (v1.20.10): node:test + Node type
    # stripping load amounts.ts directly. The vectors mirror the Rust
    # parse tests so cross-surface drift is caught.
    node --test omnicore-mobile/src/lib/amounts.test.mjs
    node --test omnicore-mobile/src/services/daemon.test.mjs
    # Surface-mode registry tests (v1.20.18): uiMode.ts web/mobile twins must
    # stay byte-identical and the parity/omni gating semantics are locked.
    node --test omnicore-mobile/src/lib/uiMode.test.mjs
    # White-label brand tokens (ui-parity.md §4): brand.ts web/mobile twins
    # must stay byte-identical and the fail-closed resolution is locked.
    node --test omnicore-mobile/src/lib/brand.test.mjs
    # Wire-contract conformance (v1.20.15): server.rs, MANUAL.md and
    # daemon-commands.mjs must agree or the build fails.
    node scripts/wire-contract-conformance.mjs
    # Reality audit (v1.20.19): the theater detector. Undocumented synthetic
    # crypto, Math.random data fabrication, or skeleton-overclaim in living
    # docs fails the build; documented theater stays green.
    node scripts/reality-audit.mjs
    if command -v nice >/dev/null 2>&1; then nice -n 10 cargo test --workspace; else cargo test --workspace; fi
    echo "=== All OmniCore tests passed ===" ;;
  dev) (cd omnicore-ui/ui && npm run dev) ;;
  run) cargo run -p omnicore-ui ;;
  bundle) bash scripts/bundle.sh "${2:-all}" ;;
  status)
    echo "OmniCore version: $(cat VERSION.md)"
    node --version; npm --version; cargo --version
    git status -sb; git log --oneline -3 ;;
  *) echo "Usage: $0 build|test|dev|run|bundle [target]|status"; exit 1 ;;
esac
