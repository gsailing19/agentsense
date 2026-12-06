---
name: dsh-flash-worker
description: >-
  Orchestrate the local DeepSeek Harness (dsh --profile headless) with deepseek-v4.1-flash
  as a supervised, interactive low-cost execution worker under Antigravity. Use only for
  well-scoped, low-ambiguity coding, refactoring, boilerplate, or test-writing tasks after
  architecture and spec are locked.
---

# Antigravity ↔ DeepSeek Harness (Flash) Supervised Worker Protocol

## Role Boundary (Strict)

- **Antigravity (Architect & Reviewer)**: Owns PRD, product decisions, UI/UX design, interface contracts (`contracts/tauri-commands.yaml`), task decomposition, `git diff` code review, and final acceptance (`scripts/check.sh` + visual QA).
- **DSH + `deepseek-v4.1-flash` (Execution Worker)**: Owns tightly scoped, unambiguous implementation tasks (Rust parser modules, unit tests, schema mappers, mechanical refactors, boilerplate wiring) with explicit file boundaries and acceptance criteria. **Do not delegate open-ended UX/UI aesthetic design or ambiguous product decisions to Flash.**

## Prerequisites (Local Host)

- Executable: `${DSH_BIN:-dsh}` (e.g. `dsh` in PATH or local install)
- `DSH_HOME`: `${DSH_HOME:-$HOME/.dsh-alpha}`
- Local model override patch (gitignored): `.agents/local/dsh-flash-patch.yml` (sets `deepseek-v4.1-flash`, without modifying global `~/.dsh-alpha/` profiles).

## Interactive Multi-Turn Invocation Pattern

Always run inside `<repo-root>`, constrain permissions to `workspace-write`, and capture JSON events to `tmp/` so you can extract the `session_id` for multi-turn follow-up:

### Turn 1 — Dispatch a Scoped Task

```bash
mkdir -p tmp
DSH_HOME="${DSH_HOME:-$HOME/.dsh-alpha}" \
  "${DSH_BIN:-dsh}" \
  --profile headless \
  --patch .agents/local/dsh-flash-patch.yml \
  --permission-mode workspace-write \
  --approval-policy never \
  --json \
  "$(cat tmp/dsh_task.prompt)" \
  > tmp/dsh_turn1.jsonl 2> tmp/dsh_turn1.err
```

**Task prompt template (`tmp/dsh_task.prompt`) must specify:**
1. **Goal**: Exact module/behavior to implement.
2. **Allowed files**: Exact file paths the worker may create/edit (forbid touching unrelated files or `contracts/tauri-commands.yaml` unless explicitly scoped).
3. **Contract / Spec**: Paste exact function signatures, types, or PRD section references.
4. **Clarification rule**: Tell the worker: *"If anything is ambiguous or blocked, stop and list concise numbered questions instead of guessing."*
5. **Done check**: Exact local test/check command the worker should run before finishing.

### Turn 2+ — Interactive Steering / Answering Questions / Fixing Review Feedback

Extract the session ID from `tmp/dsh_turn1.jsonl`, review `git status` + `git diff`, and if the worker asked questions or needs targeted fixes, resume the **exact same session**:

```bash
DSH_HOME="${DSH_HOME:-$HOME/.dsh-alpha}" \
  "${DSH_BIN:-dsh}" \
  --profile headless \
  --patch .agents/local/dsh-flash-patch.yml \
  --session-id "<SESSION_ID>" \
  --permission-mode workspace-write \
  --approval-policy never \
  --json \
  "回答你的问题 1：...；另外 git diff 中 X 处请按如下修正：..." \
  > tmp/dsh_turn2.jsonl 2> tmp/dsh_turn2.err
```

## Error Handling & Quota Rotation

- If a run hits HTTP 429 (`GoUsageLimitError`) on the current provider in `.agents/local/dsh-flash-patch.yml`, rotate `provider` to the next configured `opencode-go*` account listed in `~/.dsh-alpha/AGENTS.md` and retry once on a fresh or resumed session.
- Never print secrets, API keys, or `~/.dsh-alpha` credentials.
- After every DSH batch, Antigravity **must** run `git diff --stat`, review actual code changes, and execute `bash scripts/check.sh` (plus `cargo test` when touching Rust) before marking the step complete.
