#!/usr/bin/env bash
# verify-app-bundle.sh — Validate AgentSense v2 pure-Rust .app bundle
set -euo pipefail

APP="${1:?Usage: verify-app-bundle.sh <path-to-.app>}"

echo "=== Verifying: $APP ==="

# 1. Bundle structure
if [ ! -d "$APP" ]; then
    echo "FAIL: .app bundle not found at $APP"
    exit 1
fi

MACOS_DIR="$APP/Contents/MacOS"
RESOURCES_DIR="$APP/Contents/Resources"

if [ ! -d "$MACOS_DIR" ]; then
    echo "FAIL: Contents/MacOS/ missing"
    exit 1
fi

echo "  [OK] Bundle structure"

# 2. Main binary
MAIN_BIN=$(find "$MACOS_DIR" -type f -perm +111 -not -name "*.dylib" | head -1)
if [ -z "$MAIN_BIN" ]; then
    echo "  [FAIL] No executable found in MacOS/"
    exit 1
else
    MAIN_ARCH=$(file "$MAIN_BIN" 2>/dev/null | grep -o 'arm64\|x86_64' | head -1 || echo "unknown")
    echo "  [OK] Main binary: $(basename "$MAIN_BIN") ($MAIN_ARCH)"
fi

# 3. Ensure zero Python sidecar residue (ADR 0008)
SIDECAR=$(find "$MACOS_DIR" -name "agentsense-sidecar*" -type f 2>/dev/null | head -1 || true)
if [ -n "$SIDECAR" ]; then
    echo "  [FAIL] Unexpected legacy sidecar found: $SIDECAR"
    exit 1
else
    echo "  [OK] Pure Rust bundle (no Python sidecar)"
fi

# 4. Bundled curated-upgrades.json
if [ -f "$RESOURCES_DIR/data/curated-upgrades.json" ]; then
    echo "  [OK] data/curated-upgrades.json present"
else
    echo "  [WARN] data/curated-upgrades.json missing"
fi

# 5. Entitlements
ENTITLEMENTS="$APP/Contents/entitlements.plist"
if [ -f "$ENTITLEMENTS" ]; then
    echo "  [OK] Entitlements present"
else
    echo "  [INFO] No embedded entitlements (may be ad-hoc signed)"
fi

echo "=== Verification complete ==="
