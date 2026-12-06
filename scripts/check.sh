#!/usr/bin/env bash
# check.sh — AgentSense 代码质量统一检查
# 用法: bash scripts/check.sh [--frontend-only|--backend-only]
# 默认同时跑 TypeScript 和 Rust 检查。全部通过退出 0，任一失败退出 1。

set -uo pipefail

# Rust 工具链可能不在默认 PATH 中
export PATH="$HOME/.cargo/bin:$PATH"

# 解析项目根目录（脚本所在目录的上一级）
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

MODE="${1:-all}"
FAILED=0

run_contract() {
  echo "--- Contract 一致性检查 (check_contract.sh) ---"
  if bash "$PROJECT_ROOT/scripts/check_contract.sh" 2>&1; then
    echo "  [OK] Contract 一致性检查通过"
  else
    echo "  [FAIL] Contract 一致性检查未通过"
    FAILED=1
  fi
  echo ""
}

run_frontend() {
  echo "--- TypeScript 类型检查 (tsc --noEmit) ---"
  cd "$PROJECT_ROOT/app"
  if pnpm tsc --noEmit 2>&1; then
    echo "  [OK] TypeScript 类型检查通过"
  else
    echo "  [FAIL] TypeScript 类型检查未通过"
    FAILED=1
  fi
  cd "$PROJECT_ROOT"
  echo ""
}

run_backend() {
  echo "--- Rust 编译检查 (cargo check) ---"
  cd "$PROJECT_ROOT/app/src-tauri"
  if cargo check 2>&1; then
    echo "  [OK] Rust 编译检查通过"
  else
    echo "  [FAIL] Rust 编译检查未通过"
    FAILED=1
  fi
  cd "$PROJECT_ROOT"
  echo ""
}

echo "=== AgentSense 代码质量检查 ==="
echo ""

case "$MODE" in
  --frontend-only)
    run_frontend
    ;;
  --backend-only)
    run_backend
    ;;
  --contract)
    run_contract
    ;;
  all)
    run_frontend
    run_backend
    run_contract
    ;;
  *)
    echo "用法: bash scripts/check.sh [--frontend-only|--backend-only|--contract]"
    exit 1
    ;;
esac

if [ "$FAILED" -eq 0 ]; then
  echo "=== 全部检查通过 ==="
  exit 0
else
  echo "=== 检查未通过，请修复以上问题后再提交 ==="
  exit 1
fi
