#!/usr/bin/env bash
# verify-app-bundle.sh — Validate AgentSense v2 pure-Rust .app bundle
#
# Usage:
#   bash scripts/verify-app-bundle.sh <path-to-.app> [--require-notarized]
set -euo pipefail

APP="${1:?Usage: verify-app-bundle.sh <path-to-.app> [--require-notarized]}"
REQUIRE_NOTARIZED=0
if [ "${2:-}" = "--require-notarized" ]; then
    REQUIRE_NOTARIZED=1
fi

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
    MAIN_ARCH=$(file "$MAIN_BIN" 2>/dev/null | grep -oE 'arm64|x86_64' | sort -u | paste -sd ',' - || echo "unknown")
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

# 5. Embedded entitlements & code signature
codesign --verify --deep --strict "$APP"
SIGN_INFO=$(codesign -dvv "$APP" 2>&1 || true)
if echo "$SIGN_INFO" | grep -q "Authority=Developer ID Application:"; then
    AUTHORITY=$(echo "$SIGN_INFO" | grep "Authority=Developer ID Application:" | head -1 | sed 's/^Authority=//')
    echo "  [OK] Code signature valid (Developer ID: $AUTHORITY)"
    IS_DEV_ID=1
else
    echo "  [OK] Code signature valid (ad-hoc / local build)"
    IS_DEV_ID=0
fi

if codesign -d --entitlements - "$APP" 2>/dev/null | grep -q "com.apple.security"; then
    echo "  [OK] Embedded entitlements present"
else
    echo "  [INFO] No embedded entitlements (local ad-hoc build)"
fi

# 6. Strict notarization check (optional flag)
if [ "$REQUIRE_NOTARIZED" -eq 1 ]; then
    if [ "$IS_DEV_ID" -ne 1 ]; then
        echo "  [FAIL] --require-notarized specified, but bundle is not Developer ID signed"
        exit 1
    fi
    xcrun stapler validate "$APP"
    spctl --assess --type execute -vv "$APP"
    echo "  [OK] Stapler ticket & Gatekeeper spctl assessment passed"
fi

echo "=== Verification complete ==="
