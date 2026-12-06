#!/usr/bin/env bash
# build-app.sh — Unified pure-Rust build entry for AgentSense v2
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
AI_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

echo "=== Step 1/3: Contract & quality gate ==="
bash "$SCRIPT_DIR/check.sh"

echo "=== Step 2/3: Build Tauri app (pure Rust, zero Python sidecar) ==="
cd "$AI_DIR/app"
if [ -n "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  pnpm tauri build
else
  echo "  [INFO] TAURI_SIGNING_PRIVATE_KEY not set — building local .app & .dmg without updater signature"
  pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
fi

echo "=== Step 3/3: Verify bundle ==="
bash "$SCRIPT_DIR/verify-app-bundle.sh" "$AI_DIR/app/src-tauri/target/release/bundle/macos/AgentSense.app"
