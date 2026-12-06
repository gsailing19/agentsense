#!/usr/bin/env bash
# check-env.sh — AgentSense v2 构建环境先决条件检查（纯 Rust + Tauri 2，零 Python 依赖）
# 用法: bash scripts/check-env.sh
# 如果所有检查通过，退出码 0；如果有任何工具缺失，退出码 1。

set -euo pipefail

# Include Rust toolchain in PATH
export PATH="$HOME/.cargo/bin:$PATH"

MISSING=0

check() {
  local tool="$1"
  local install_hint="$2"
  if command -v "$tool" &>/dev/null; then
    echo "  [OK] $tool ($(command -v "$tool"))"
  else
    echo "  [MISSING] $tool — $install_hint"
    MISSING=1
  fi
}

echo "=== AgentSense v2 环境检查 ==="
echo ""

echo "--- Rust & Tauri ---"
check rustup       "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y"
check cargo        "rustup 的一部分；安装 rustup 后自动可用"
check rustc        "rustup 的一部分；安装 rustup 后自动可用"

echo ""
echo "--- Node & Frontend ---"
check node         "brew install node 或从 https://nodejs.org 安装"
check npx          "随 Node 一起提供；检查 PATH"
check pnpm         "npm install -g pnpm"

echo ""
echo "--- macOS Packaging ---"
if command -v create-dmg &>/dev/null; then
  echo "  [OK] create-dmg ($(command -v create-dmg))"
else
  echo "  [INFO] create-dmg 未安装（Tauri 内置 DMG 打包仍可用，可选 brew install create-dmg）"
fi

echo ""
echo "--- Apple Code Signing & Notarization ---"

if xcrun notarytool --version &>/dev/null 2>&1; then
  echo "  [OK] notarytool ($(xcrun notarytool --version 2>&1 | head -1))"
else
  echo "  [INFO] notarytool 不可用 — macOS 13+ 自带，无需额外安装"
fi

CERT_COUNT=$(security find-identity -v -p codesigning 2>/dev/null | grep -c "Developer ID Application" || true)
if [ "$CERT_COUNT" -gt 0 ]; then
  echo "  [OK] Developer ID Application 证书已安装 ($CERT_COUNT 个)"
else
  echo "  [INFO] 未找到 Developer ID Application 证书 — 本地构建将使用 ad-hoc 签名"
fi

if [ -n "${CI:-}" ]; then
  echo "  [INFO] CI 环境 — 签名依赖 GitHub Secrets"
fi

echo ""
echo "--- GitHub CLI ---"
check gh           "brew install gh"

echo ""
echo "--- Tauri System Deps (macOS) ---"
if xcode-select -p &>/dev/null; then
  echo "  [OK] Xcode Command Line Tools"
else
  echo "  [MISSING] Xcode Command Line Tools — xcode-select --install"
  MISSING=1
fi

echo ""
if [ "$MISSING" -eq 0 ]; then
  echo "=== 所有检查通过 ==="
  exit 0
else
  echo "=== 存在 $MISSING 个问题。请在继续前安装缺失的工具。 ==="
  exit 1
fi
