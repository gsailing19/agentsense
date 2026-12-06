#!/usr/bin/env bash
# build-app.sh — Unified pure-Rust build entry for AgentSense v2
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
AI_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

echo "=== Step 1/3: Contract & quality gate ==="
bash "$SCRIPT_DIR/check.sh"

echo "=== Step 2/3: Build Tauri app (pure Rust, zero Python sidecar) ==="
cd "$AI_DIR/app"

CONFIG_OVERRIDES=()

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  echo "  [INFO] Using APPLE_SIGNING_IDENTITY: $APPLE_SIGNING_IDENTITY"
else
  echo "  [INFO] APPLE_SIGNING_IDENTITY not set — falling back to local ad-hoc signature (\"-\")"
  CONFIG_OVERRIDES+=('{"bundle":{"macOS":{"signingIdentity":"-"}}}')
fi

if [ -z "${TAURI_SIGNING_PRIVATE_KEY:-}" ]; then
  echo "  [INFO] TAURI_SIGNING_PRIVATE_KEY not set — building local .app & .dmg without updater signature"
  CONFIG_OVERRIDES+=('{"bundle":{"createUpdaterArtifacts":false}}')
fi

BUILD_ARGS=()
for cfg in "${CONFIG_OVERRIDES[@]+"${CONFIG_OVERRIDES[@]}"}"; do
  BUILD_ARGS+=(--config "$cfg")
done

pnpm tauri build "${BUILD_ARGS[@]+"${BUILD_ARGS[@]}"}"

echo "=== Step 3/3: Verify bundle ==="
bash "$SCRIPT_DIR/verify-app-bundle.sh" "$AI_DIR/app/src-tauri/target/release/bundle/macos/AgentSense.app"
