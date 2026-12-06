#!/usr/bin/env bash
# check_contract.sh — Contract consistency verification
# Three-step validation:
#   1. Dry-run generate → diff against current files
#   2. YAML structural validation
#   3. Cross-IPC type boundary check (no hand-written IPC types)
#
# Usage: bash scripts/check_contract.sh
# Exit 0 = contract consistent, 1 = violation found.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
FAILED=0

echo "=== Contract Consistency Check ==="
echo ""

# ── Step 1: Generator dry-run ───────────────────────────────────

echo "--- Step 1: Generator --check ---"
if npx --yes tsx "$SCRIPT_DIR/generate-from-contract.ts" --check 2>&1; then
  echo "  [OK] Generated files match contract"
else
  echo "  [FAIL] Generated files out of sync. Run: npx tsx scripts/generate-from-contract.ts"
  FAILED=1
fi
echo ""

# ── Step 2: YAML validation ─────────────────────────────────────

echo "--- Step 2: YAML structure validation ---"

CONTRACT="$PROJECT_ROOT/contracts/tauri-commands.yaml"

if [ ! -f "$CONTRACT" ]; then
  echo "  [FAIL] contracts/tauri-commands.yaml not found"
  FAILED=1
else
  # Check required top-level keys
  for key in types commands events; do
    if ! grep -q "^${key}:" "$CONTRACT"; then
      echo "  [FAIL] Missing top-level key: '${key}:'"
      FAILED=1
    fi
  done

  # Check that every type reference in commands exists in types section
  # Extract type names defined in the types: section
  DEFINED_TYPES=$(grep -E '^  [A-Z]' "$CONTRACT" | sed 's/:.*//' | tr -d ' ' | sort -u)

  # Extract type references from commands (returns + params)
  # Look for "type: TypeName" and "returns: TypeName" patterns
  REFERENCED_TYPES=$(grep -oE '(type|returns):[[:space:]]+[A-Z][A-Za-z]*' "$CONTRACT" | \
    sed 's/.*:[[:space:]]*//' | sort -u)

  for ref in $REFERENCED_TYPES; do
    # Skip primitives: string, number, boolean, void, json
    case "$ref" in
      string|number|boolean|void|json) continue ;;
    esac
    # Strip [] and ? for comparison
    clean_ref="${ref//\[\]/}"
    clean_ref="${clean_ref//\?/}"
    if ! echo "$DEFINED_TYPES" | grep -qxF "$clean_ref"; then
      echo "  [FAIL] Command references undefined type: $clean_ref"
      FAILED=1
    fi
  done

  if [ "$FAILED" -eq 0 ]; then
    echo "  [OK] YAML structure valid"
  fi
fi
echo ""

# ── Step 3: Cross-IPC boundary check ────────────────────────────

echo "--- Step 3: Cross-IPC type boundary check ---"

# Contract-generated types that must NOT be hand-written in business code
# (These types should be imported from contract.generated.ts, not redefined)
CONTRACT_TYPES=$(grep -E '^  [A-Z]' "$CONTRACT" | sed 's/:.*//' | tr -d ' ')

VIOLATION=0

for type_name in $CONTRACT_TYPES; do
  # Check if the type is defined OUTSIDE contract.generated.ts in TS files
  TS_MATCHES=$(grep -rn "interface ${type_name}\b\|type ${type_name}\b" \
    "$PROJECT_ROOT/app/src" \
    --include="*.ts" --include="*.tsx" \
    --exclude="contract.generated.ts" 2>/dev/null | grep -v "import " || true)

  if [ -n "$TS_MATCHES" ]; then
    echo "  [VIOLATION] $type_name defined outside contract.generated.ts:"
    echo "$TS_MATCHES" | while read -r line; do
      echo "    $line"
    done
    VIOLATION=1
  fi

  # Check if the struct is defined OUTSIDE contract_generated.rs in Rust files
  RS_MATCHES=$(grep -rn "pub struct ${type_name}\b" \
    "$PROJECT_ROOT/app/src-tauri/src" \
    --include="*.rs" \
    --exclude="contract_generated.rs" 2>/dev/null || true)

  if [ -n "$RS_MATCHES" ]; then
    echo "  [VIOLATION] $type_name defined outside contract.generated.rs:"
    echo "$RS_MATCHES" | while read -r line; do
      echo "    $line"
    done
    VIOLATION=1
  fi
done

if [ "$VIOLATION" -eq 0 ]; then
  echo "  [OK] No cross-IPC type boundary violations"
else
  FAILED=1
fi
echo ""

# ── Result ──────────────────────────────────────────────────────

if [ "$FAILED" -eq 0 ]; then
  echo "=== Contract check passed ==="
  exit 0
else
  echo "=== Contract check FAILED ==="
  exit 1
fi
