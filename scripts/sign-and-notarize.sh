#!/usr/bin/env bash
# sign-and-notarize.sh — macOS Developer ID 代码签名 + Apple 公证 + 装订验真
#
# 用法:
#   bash scripts/sign-and-notarize.sh <app-path> [dmg-path]
#
# 环境变量:
#   APPLE_SIGNING_IDENTITY  — Developer ID Application 证书名称（必须）
#
#   公证凭据（二选一，优先使用 App Store Connect API Key）：
#   方式 1（推荐，App Store Connect API Key .p8）:
#     APPLE_API_KEY_PATH  (或 APP_STORE_CONNECT_API_KEY_PATH) — .p8 私钥路径
#     APPLE_API_KEY       (或 APP_STORE_CONNECT_API_KEY_ID)   — Key ID
#     APPLE_API_ISSUER    (或 APP_STORE_CONNECT_API_ISSUER_ID) — Issuer ID
#
#   方式 2（传统 Apple ID + App-Specific Password）:
#     APPLE_ID            — Apple ID 邮箱
#     APPLE_TEAM_ID       — Apple Developer Team ID
#     APPLE_PASSWORD      — App-Specific Password（或 @keychain: 引用）
#
# 如果证书或公证凭据未配置，脚本输出提示后优雅退出（码 0），不阻塞开源贡献者本地构建。

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
AI_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"

APP_PATH="${1:-}"
DMG_PATH="${2:-}"

if [ -z "$APP_PATH" ]; then
    echo "用法: $0 <app-path> [dmg-path]"
    echo "示例: $0 app/src-tauri/target/release/bundle/macos/AgentSense.app"
    echo "      $0 AgentSense.app AgentSense.dmg"
    exit 1
fi

IDENTITY="${APPLE_SIGNING_IDENTITY:-}"
ENTITLEMENTS="${APPLE_ENTITLEMENTS:-$AI_DIR/app/src-tauri/Entitlements.plist}"

# 公证鉴权模式检测（绝不打印任何凭据明文）
API_KEY_PATH="${APPLE_API_KEY_PATH:-${APP_STORE_CONNECT_API_KEY_PATH:-}}"
API_KEY_ID="${APPLE_API_KEY:-${APP_STORE_CONNECT_API_KEY_ID:-}}"
API_ISSUER="${APPLE_API_ISSUER:-${APP_STORE_CONNECT_API_ISSUER_ID:-}}"

APPLE_ID_VAL="${APPLE_ID:-}"
TEAM_ID_VAL="${APPLE_TEAM_ID:-}"
APPLE_PASS_VAL="${APPLE_PASSWORD:-}"

AUTH_MODE=""
NOTARY_AUTH_ARGS=()

if [ -n "$API_KEY_PATH" ] && [ -f "$API_KEY_PATH" ] && [ -n "$API_KEY_ID" ] && [ -n "$API_ISSUER" ]; then
    AUTH_MODE="api-key"
    NOTARY_AUTH_ARGS=(--key "$API_KEY_PATH" --key-id "$API_KEY_ID" --issuer "$API_ISSUER")
elif [ -n "$APPLE_ID_VAL" ] && [ -n "$TEAM_ID_VAL" ] && [ -n "$APPLE_PASS_VAL" ]; then
    AUTH_MODE="apple-id"
    NOTARY_AUTH_ARGS=(--apple-id "$APPLE_ID_VAL" --team-id "$TEAM_ID_VAL" --password "$APPLE_PASS_VAL")
fi

if [ -z "$IDENTITY" ] || [ -z "$AUTH_MODE" ]; then
    echo "⚠️  签名或公证环境变量未完整配置，跳过签名与公证。"
    echo ""
    echo "   当前缺失:"
    [ -z "$IDENTITY" ]  && echo "   - APPLE_SIGNING_IDENTITY"
    if [ -z "$AUTH_MODE" ]; then
        echo "   - 公证凭据（推荐 APPLE_API_KEY_PATH + APPLE_API_KEY + APPLE_API_ISSUER，或 APPLE_ID + APPLE_TEAM_ID + APPLE_PASSWORD）"
    fi
    exit 0
fi

submit_and_verify_notarization() {
    local target_file="$1"
    local label="$2"

    echo "→ 提交公证 ($label)，等待 Apple 审核..."
    local result=""
    local exit_code=0
    set +e
    result=$(xcrun notarytool submit "$target_file" "${NOTARY_AUTH_ARGS[@]}" --wait 2>&1)
    exit_code=$?
    set -e

    echo "$result"

    local submission_id=""
    submission_id=$(echo "$result" | awk '/^[[:space:]]*id:/ {print $2; exit}')

    if [ "$exit_code" -ne 0 ] || ! echo "$result" | grep -q "status: Accepted"; then
        echo ""
        echo "✗ 公证未通过 ($label)。获取 notarytool 详细日志..."
        if [ -n "$submission_id" ]; then
            xcrun notarytool log "$submission_id" "${NOTARY_AUTH_ARGS[@]}" || true
        fi
        exit 1
    fi
    echo "  ✓ 公证通过 ($label, id: ${submission_id:-unknown})"
}

echo "=== AgentSense macOS 签名与公证 ==="
echo "  签名身份: $IDENTITY"
echo "  公证模式: $AUTH_MODE"
[ -n "$TEAM_ID_VAL" ] && echo "  Team ID:  $TEAM_ID_VAL"
echo ""

# ── Step 1: 签名并公证 .app ──────────────────────────────

if [ ! -d "$APP_PATH" ]; then
    echo "✗ 找不到 .app: $APP_PATH"
    exit 1
fi

APP_ALREADY_VALID=0
CODESIGN_INFO=$(codesign -dvv "$APP_PATH" 2>&1 || true)
if codesign --verify --deep --strict "$APP_PATH" >/dev/null 2>&1 \
   && [[ "$CODESIGN_INFO" == *"Authority=$IDENTITY"* ]] \
   && [[ "$CODESIGN_INFO" == *"flags="*runtime* ]] \
   && xcrun stapler validate "$APP_PATH" >/dev/null 2>&1; then
    APP_ALREADY_VALID=1
fi

if [ "$APP_ALREADY_VALID" -eq 1 ]; then
    echo "✓ $APP_PATH 已由当前证书完成签名、Hardened Runtime 及公证装订，跳过重复提交。"
else
    echo "→ 签名 $APP_PATH ..."
    SIGN_ARGS=(--deep --force --verify --verbose --sign "$IDENTITY" --options runtime --timestamp)
    if [ -f "$ENTITLEMENTS" ]; then
        SIGN_ARGS+=(--entitlements "$ENTITLEMENTS")
    fi
    codesign "${SIGN_ARGS[@]}" "$APP_PATH"
    codesign --verify --deep --strict --verbose=2 "$APP_PATH"
    echo "  ✓ .app 签名完成"

    echo ""
    APP_ZIP="${APP_PATH}.notarize.zip"
    rm -f "$APP_ZIP"
    ditto -c -k --keepParent "$APP_PATH" "$APP_ZIP"
    trap 'rm -f "$APP_ZIP"' EXIT
    submit_and_verify_notarization "$APP_ZIP" "$(basename "$APP_PATH")"
    rm -f "$APP_ZIP"
    trap - EXIT

    echo ""
    echo "→ 装订 .app 公证票据..."
    xcrun stapler staple "$APP_PATH"
fi

echo "→ 验真 .app（codesign / stapler / spctl）..."
codesign --verify --deep --strict --verbose=2 "$APP_PATH"
xcrun stapler validate "$APP_PATH"
spctl --assess --type execute -vv "$APP_PATH"
echo "  ✓ .app 全项验真通过"

# ── Step 2: 签名、公证、装订并验真 DMG（可选）────────────────

if [ -n "$DMG_PATH" ]; then
    if [ ! -f "$DMG_PATH" ]; then
        echo "✗ 找不到 DMG: $DMG_PATH"
        exit 1
    fi

    echo ""
    echo "→ 签名 DMG: $DMG_PATH ..."
    codesign --force --verify --verbose \
        --sign "$IDENTITY" \
        --timestamp \
        "$DMG_PATH"
    echo "  ✓ DMG 签名完成"

    echo ""
    submit_and_verify_notarization "$DMG_PATH" "$(basename "$DMG_PATH")"

    echo ""
    echo "→ 装订 DMG 公证票据..."
    xcrun stapler staple "$DMG_PATH"

    echo "→ 验真 DMG（codesign / stapler / spctl）..."
    codesign --verify --strict --verbose=2 "$DMG_PATH"
    xcrun stapler validate "$DMG_PATH"
    spctl --assess --type open --context context:primary-signature -vv "$DMG_PATH"
    echo "  ✓ DMG 全项验真通过"
fi

echo ""
echo "=== 签名、公证与验真全部完成 ==="
