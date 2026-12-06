#!/usr/bin/env bash
# build.sh — Full AgentSense build: sidecar + Tauri app + DMG
# Usage: bash app/build.sh
set -euo pipefail

export PATH="$HOME/.cargo/bin:$PATH"

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
AI_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

echo "=== Step 1/3: Build sidecar binary ==="
bash "$AI_DIR/scripts/build-sidecar.sh"

echo "=== Step 2/3: Copy sidecar into Tauri binaries ==="
ARCH=$(uname -m)
case "$ARCH" in
    arm64) TRIPLE="aarch64-apple-darwin" ;;
    x86_64) TRIPLE="x86_64-apple-darwin" ;;
    *) echo "Unknown arch: $ARCH"; exit 1 ;;
esac

SIDECAR_SRC="$AI_DIR/dist/agentsense-sidecar"
SIDECAR_DST="$AI_DIR/app/src-tauri/binaries/agentsense-sidecar-$TRIPLE"

mkdir -p "$(dirname "$SIDECAR_DST")"
cp "$SIDECAR_SRC" "$SIDECAR_DST"
chmod +x "$SIDECAR_DST"
echo "  Sidecar: $SIDECAR_DST"

echo "=== Step 3/3: Build Tauri app (DMG) ==="
cd "$AI_DIR/app"
pnpm tauri build --bundles dmg

echo "=== Build complete ==="
