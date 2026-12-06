#!/usr/bin/env bash
# sign-and-notarize.sh — macOS 代码签名 + 公证
#
# 用法:
#   bash scripts/sign-and-notarize.sh <app-path> [dmg-path]
#
# 环境变量（必须）:
#   APPLE_SIGNING_IDENTITY  — Developer ID Application 证书名称
#   APPLE_TEAM_ID           — Apple Developer Team ID
#   APPLE_ID                — Apple ID 邮箱
#   APPLE_PASSWORD          — App-Specific Password（或 @keychain: 引用）
#
# 如果证书未就绪（签名身份为空），脚本输出警告后优雅退出（码 0）。

set -euo pipefail

# ── 参数 ──────────────────────────────────────────

APP_PATH="${1:-}"
DMG_PATH="${2:-}"

if [ -z "$APP_PATH" ]; then
    echo "用法: $0 <app-path> [dmg-path]"
    echo "示例: $0 app/src-tauri/target/release/bundle/macos/AgentSense.app"
    echo "      $0 AgentSense.app AgentSense.dmg"
    exit 1
fi

# ── 环境变量检查 ──────────────────────────────────

IDENTITY="${APPLE_SIGNING_IDENTITY:-}"
TEAM_ID="${APPLE_TEAM_ID:-}"
APPLE_ID="${APPLE_ID:-}"
APPLE_PASSWORD="${APPLE_PASSWORD:-}"

if [ -z "$IDENTITY" ] || [ -z "$TEAM_ID" ] || [ -z "$APPLE_ID" ] || [ -z "$APPLE_PASSWORD" ]; then
    echo "⚠️  签名环境变量未完整配置，跳过签名与公证。"
    echo ""
    echo "   缺少的变量:"
    [ -z "$IDENTITY" ]   && echo "   - APPLE_SIGNING_IDENTITY"
    [ -z "$TEAM_ID" ]    && echo "   - APPLE_TEAM_ID"
    [ -z "$APPLE_ID" ]   && echo "   - APPLE_ID"
    [ -z "$APPLE_PASSWORD" ] && echo "   - APPLE_PASSWORD"
    echo ""
    echo "   Apple Developer 审核通过后，在 CI 中配置这些 Secrets 即可自动签名。"
    exit 0
fi

echo "=== AgentSense 代码签名 ==="
echo "  签名身份: $IDENTITY"
echo "  Team ID:   $TEAM_ID"
echo ""

# ── Step 1: 签名 .app ──────────────────────────────

if [ -d "$APP_PATH" ]; then
    echo "→ 签名 $APP_PATH ..."
    codesign --deep --force --verify --verbose \
        --sign "$IDENTITY" \
        --options runtime \
        --timestamp \
        "$APP_PATH"
    echo "  ✓ .app 签名完成"
else
    echo "✗ 找不到 .app: $APP_PATH"
    exit 1
fi

# ── Step 2: 公证 .app ──────────────────────────────

echo ""
echo "→ 提交公证（.app zip，这可能需要几分钟）..."

# 把 .app 打包成 zip 提交公证
APP_ZIP="${APP_PATH}.notarize.zip"
ditto -c -k --keepParent "$APP_PATH" "$APP_ZIP"

NOTIFY_RESULT=$(xcrun notarytool submit "$APP_ZIP" \
    --apple-id "$APPLE_ID" \
    --team-id "$TEAM_ID" \
    --password "$APPLE_PASSWORD" \
    --wait 2>&1)
NOTIFY_EXIT=$?

rm -f "$APP_ZIP"

echo "$NOTIFY_RESULT"

if [ $NOTIFY_EXIT -ne 0 ]; then
    echo ""
    echo "✗ 公证失败。尝试获取详细日志..."
    SUBMISSION_ID=$(echo "$NOTIFY_RESULT" | grep -o 'id: [a-z0-9-]*' | head -1 | awk '{print $2}')
    if [ -n "${SUBMISSION_ID:-}" ]; then
        xcrun notarytool log "$SUBMISSION_ID" \
            --apple-id "$APPLE_ID" \
            --team-id "$TEAM_ID" \
            --password "$APPLE_PASSWORD"
    fi
    exit 1
fi

echo "  ✓ .app 公证通过"

# ── Step 3: 装订公证票据 ───────────────────────────

echo ""
echo "→ 装订公证票据..."
xcrun stapler staple "$APP_PATH"
echo "  ✓ 票据装订完成"

# ── Step 4: DMG（可选）─────────────────────────────

if [ -n "$DMG_PATH" ] && [ -f "$DMG_PATH" ]; then
    echo ""
    echo "→ 签名 DMG: $DMG_PATH ..."
    codesign --force --verify --verbose \
        --sign "$IDENTITY" \
        --timestamp \
        "$DMG_PATH"
    echo "  ✓ DMG 签名完成"

    echo ""
    echo "→ 公证 DMG（这可能需要几分钟）..."
    xcrun notarytool submit "$DMG_PATH" \
        --apple-id "$APPLE_ID" \
        --team-id "$TEAM_ID" \
        --password "$APPLE_PASSWORD" \
        --wait
    echo "  ✓ DMG 公证通过"

    echo ""
    echo "→ 装订 DMG 票据..."
    xcrun stapler staple "$DMG_PATH"
    echo "  ✓ DMG 票据装订完成"
fi

echo ""
echo "=== 签名公证全部完成 ==="
