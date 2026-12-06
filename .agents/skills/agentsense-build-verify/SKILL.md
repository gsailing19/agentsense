---
name: agentsense-build-verify
description: >-
  Run AgentSense IPC contract generation, consistency checks, TypeScript/Rust build verification,
  unit tests, and macOS Tauri packaging/notarization pre-checks. Use before claiming any code or
  contract change in AgentSense is complete.
---

# AgentSense Build & Verification Runbook

## 1. Contract-First IPC Sync

Whenever `contracts/tauri-commands.yaml` changes:

```bash
npx tsx scripts/generate-from-contract.ts
bash scripts/check_contract.sh
```

Never edit `app/src/lib/contract.generated.ts` or `app/src-tauri/src/contract_generated.rs` by hand.

## 2. Standard Verification Gate

Run from `<repo-root>` (redirect noisy logs to `tmp/` if verbose):

```bash
mkdir -p tmp
bash scripts/check.sh > tmp/check.log 2>&1; echo "EXIT=$?"
```

Targeted checks during iteration:
- Frontend only: `bash scripts/check.sh --frontend-only`
- Backend only: `bash scripts/check.sh --backend-only`
- Rust unit tests: `(cd app/src-tauri && cargo test) > tmp/cargo-test.log 2>&1; echo "EXIT=$?"`
- Frontend production build: `(cd app && pnpm build) > tmp/vite-build.log 2>&1; echo "EXIT=$?"`

## 3. Release & Public-Repo Hygiene Pre-Check

Before tagging a release, building DMG, or pushing to public GitHub:
1. Run `scripts/check-env.sh` (only when testing macOS signing/notarization).
2. Inspect `git status` and `git diff --cached` to verify zero secrets, zero `.agents/local/` files, zero `MEMO.md` / `MONETIZATION_MEMO.md` / `审计/` / `讨论/` leaks, and zero hardcoded local home paths in public code.
3. Clean up `tmp/` artifacts after verification.
