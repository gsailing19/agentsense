<p align="center">
  <img src="images/logo-icon.png" width="104" alt="AgentSense" />
</p>

<h1 align="center">AgentSense</h1>

<p align="center">
  <strong>Local checkup &amp; subtraction advisor for your AI agents.</strong>
</p>

<p align="center">
  <a href="https://github.com/gsailing19/agentsense/releases"><img src="https://img.shields.io/badge/download-macOS%20DMG-1f6feb" alt="Download macOS DMG"></a>
  <img src="https://img.shields.io/badge/macOS-Apple%20Notarized-111827?logo=apple&logoColor=white" alt="Apple Notarized">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2ea043" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/stack-Tauri%202%20%C2%B7%20Pure%20Rust-d97706" alt="Tauri 2 Pure Rust">
  <a href="README_zh.md">中文文档</a>
</p>

---

## Why AgentSense?

Most AI agent tools help you install *more* skills, rules, and MCP servers. Over time, every agent accumulates loose copies, oversized prompt files, stale plugins, and stray secrets — quietly adding token overhead to every turn.

**AgentSense does subtraction.** It runs a fast, offline checkup across all your local AI agents, shows exactly what consumes context tokens, highlights official vendor upgrades, catches plaintext secrets, and lets you safely quarantine clutter with one-click restore.

- **100% offline by default** — zero Python runtime, zero telemetry, zero silent uploads.
- **Plain-language findings** — every diagnostic explains *why* it matters without jargon.
- **Reversible quarantine** — disabled skills move to `~/.agentsense/quarantine/` with symlink preservation and instant undo.
- **One-Click Redacted Backup & Cross-Agent Portability** — pack your rules, skills, and MCP configs offline into `~/Downloads/AgentSense-Backup-*.zip` with a SHA-256 `manifest.json`; detected inline secrets are scrubbed to `<REDACTED_BY_AGENTSENSE>` inside archive copies without ever touching originals, while `.env` and Keychain credentials stay excluded.
- **Bilingual UI & diagnostics** — switch seamlessly between **English**, **中文**, and **System** across all views, 12 audit rules, BYOK reviews, Markdown exports, and macOS menus.
- **Optional BYOK deep review** — connect xAI Grok, Gemini, DeepSeek, OpenAI, Anthropic, or local Ollama with keys stored strictly in macOS Keychain.

---

## Screenshots

| Overview (Light) | Overview (Dark) |
|---|---|
| ![Overview Light](images/screenshot-overview-light-en.png) | ![Overview Dark](images/screenshot-overview-dark-en.png) |

| Backup &amp; Portability (Light) | Backup &amp; Portability (Dark) |
|---|---|
| ![Backup &amp; Portability Light](images/screenshot-backup-light-en.png) | ![Backup &amp; Portability Dark](images/screenshot-backup-dark-en.png) |

| Token Bills | BYOK &amp; Privacy |
|---|---|
| ![Token Bills](images/screenshot-bills-en.png) | ![BYOK &amp; Privacy](images/screenshot-preferences-en.png) |

---

## Supported Agents

AgentSense discovers and audits 10 declarative agent layouts out of the box:

- **Antigravity** (`~/.gemini/config/`, `~/.gemini/GEMINI.md`)
- **Claude Code** (`~/.claude/`, `~/.claude.json`)
- **Codex CLI** (`~/.codex/`)
- **Grok Build** (`~/.grok/` or `$GROK_HOME`)
- **Cursor** (`~/.cursor/`)
- **Windsurf** (`~/.codeium/windsurf/`)
- **OpenCode** (`~/.config/opencode/`)
- **Gemini CLI** (`~/.gemini/settings.json`)
- **DeepSeek Harness** (`~/.dsh/` or `$DSH_HOME`)
- **Shared `.agents` Skills** (`~/.agents/skills/`)

---

## What It Checks (12 Offline Rules)

| Group | Rules | What It Catches |
|---|---|---|
| **Security** | `SEC-01` – `SEC-04` | Plaintext API keys/tokens (strictly redacted to `xxxx***`), `curl \| sh` remote pipe execution, destructive shell commands, unpinned `npx -y` / `uvx` MCP packages |
| **Official Upgrades** | `UPG-01` – `UPG-02` | Loose community copies superseded by official vendor plugins (Anthropic, Cloudflare, Google), with same-agent scoping and built-in protection for host-managed plugins |
| **Redundancy** | `RED-01` – `RED-02` | Identical content-hash duplicates and same-name skill conflicts across directories |
| **Token Bloat** | `TOK-01` – `TOK-02` | Heavy always-on instruction files (`AGENTS.md` / `CLAUDE.md` / `GEMINI.md`) and oversized `SKILL.md` bodies (> 12 KB) |
| **Health** | `HLT-01` – `HLT-02` | Broken skill symlinks and malformed skill directories missing `SKILL.md` |

All counts, token totals, trimmable savings, health scores, and backup/portability figures derive from a single source of truth (SSOT) so numbers stay consistent across all 5 chapters: Overview, Token Bills, Official Upgrades, Quarantine, and Backup & Portability.

---

## Privacy &amp; Offline Guarantees

1. **Offline-first scan**: Local scanning never touches the network.
2. **macOS Keychain storage**: Optional BYOK API keys are stored exclusively in macOS Keychain (`dev.agentsense.byok`) via native `security-framework` — never written to SQLite, JSON, or logs.
3. **Preview before send**: Before any optional BYOK review runs, you can inspect the exact redacted JSON payload. Only opaque skill references and capped metadata are sent — file paths, usernames, home-directory paths, and secrets are stripped automatically.
4. **Safe quarantine**: Quarantining never deletes files directly and refuses to touch system roots, home directories, or official host plugins.
5. **Local redacted backup**: Exports are written offline to `~/Downloads/AgentSense-Backup-*.zip` with a SHA-256 `manifest.json`; originals stay untouched, detected secrets are scrubbed to `<REDACTED_BY_AGENTSENSE>` in archive copies, and `.env` files, Keychain credentials, and Quarantine contents are never included.

All local app state lives in `~/Library/Application Support/dev.agentsense.app/` and `~/.agentsense/quarantine/`.

---

## Download

Download the latest macOS DMG from [GitHub Releases](https://github.com/gsailing19/agentsense/releases):

- **macOS 12.0+** (Apple Silicon &amp; Intel universal builds via Releases; zero Python or external dependencies)
- **Signed &amp; Apple Notarized**: Signed with Apple Developer ID and notarized by Apple Gatekeeper — drag **AgentSense** into **Applications** and open directly, with built-in signed auto-updates.

---

## Build from Source

### Prerequisites

- macOS 12.0+ with Xcode Command Line Tools
- [Rust](https://rustup.rs/) (stable)
- Node.js 20+ and `pnpm`

### Development

```bash
git clone https://github.com/gsailing19/agentsense.git
cd agentsense

# Install frontend dependencies and start the desktop app
cd app
pnpm install
pnpm tauri dev
```

### Verification &amp; Release Packaging

```bash
# Contract consistency + TypeScript + Rust compile gate
bash scripts/check.sh

# Rust unit & sandbox integration tests
(cd app/src-tauri && cargo test)

# Build pure-Rust macOS .app and .dmg bundle + verify zero sidecar
bash scripts/build-app.sh
```

---

## Architecture

```text
agentsense/
├── app/
│   ├── src/                        # React 18 + TypeScript + Vite desktop UI
│   │   ├── components/             # 5 chapters + dialogs: Overview, Token Bills, Upgrades, Quarantine, Backup
│   │   │   └── BackupView.tsx      # Backup & Portability view (offline redacted ZIP export)
│   │   ├── contexts/               # Light / Dark / System theme & EN/ZH locale contexts
│   │   └── lib/                    # Generated IPC contract, SSOT metrics, providers
│   └── src-tauri/src/              # Pure-Rust Tauri 2 backend (ADR 0008)
│       ├── collectors/registry.rs  # Declarative 10-agent spec registry
│       ├── scanner/                # Zero-dep SHA-256, token estimator, MCP/skill parsers
│       ├── auditor.rs              # 12 static audit rules & saturating health score
│       ├── quarantine.rs           # Atomic reversible quarantine vault
│       ├── backup.rs               # Offline redacted backup planner & ZIP exporter
│       ├── keychain.rs             # In-process macOS Keychain wrapper
│       ├── byok.rs                 # Unified BYOK client (6 providers + custom)
│       └── db.rs                   # Local SQLite metadata & config store
├── contracts/
│   └── tauri-commands.yaml         # Single source of truth for Rust ↔ TypeScript IPC
├── data/
│   └── curated-upgrades.json       # Community-maintained official upgrade registry
├── docs/                           # PRD v2 & visual design system
├── decisions/                      # Architecture Decision Records (ADRs)
├── site/                           # agentsense.net landing page, /privacy/, MCP benchmarks & SEO feeds
├── images/                         # README & website Retina screenshots
└── scripts/                        # Contract generator, quality checks, SEO/benchmark builders, packaging
```

---

## Contributing

Contributions are welcome — especially new vendor entries in [`data/curated-upgrades.json`](data/curated-upgrades.json) and new declarative agent definitions in `app/src-tauri/src/collectors/registry.rs`.

If you modify `contracts/tauri-commands.yaml`, regenerate and verify bindings before opening a PR:

```bash
npx tsx scripts/generate-from-contract.ts
bash scripts/check.sh
```

---

## License

MIT — see [LICENSE](LICENSE).
