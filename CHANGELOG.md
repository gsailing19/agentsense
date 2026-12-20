# Changelog

> Follows [Common Changelog](https://common-changelog.org) style.
> Changes are grouped under Added / Changed / Removed / Fixed.

---

## [0.3.0] — 2026-12-20

Local redacted backup ZIP export, cross-agent portability checkup, and unified AI Agent terminology across the desktop app, public documentation, and website.

### Added
- **Backup & Portability chapter (`⌘5`)**: New `BackupView.tsx` + pure-Rust `backup.rs` module for one-click offline backup ZIP export (`~/Downloads/AgentSense-Backup-*.zip`) with a SHA-256 `manifest.json`; original files stay untouched, inline secrets are scrubbed to `<REDACTED_BY_AGENTSENSE>` in archive copies, and `.env`, Keychain credentials, and Quarantine contents are excluded.
- **Cross-Agent portability checkup**: Frontend SSOT metrics flag plaintext secrets, broken symlinks, unpinned MCP launchers, hardcoded local paths, and private-only skills across 10 local AI Agents, with a summary strip on Overview and live counts in the sidebar.
- **Pre-scan, scanning, and recovery UX**: BackupView now shows a warm-editorial empty-state card (`Run Checkup` / `开始扫描`) and scanning progress instead of a misleading `100 / 100` score, plus retry actions for scan and export errors.
- **Bilingual `/privacy/` page and SEO/GEO feeds**: New `site/privacy/index.html` with Shared `EN / 中文` toggle, OpenGraph/Twitter metadata, canonical JSON-LD (`Organization` + `Founder` + `WebPage` + `BreadcrumbList`), and inclusion in `sitemap-core.xml`, `atom.xml`, and `llms.txt`.
- **Website showcase refresh**: Four-tab screenshot stage (Overview, Token Bills, Backup & Portability, BYOK & Privacy) with light/dark support, and a balanced six-card privacy grid covering redacted backups and anti-lock-in checks.
- **Demo preview parity**: `?demo=1` fixture now has consistent backup/portability numbers (4 agents, 17 assets, ~150 KB, 1 auto-redacted secret, portability score 78 with 3 high-signal findings) plus optional `?exported=1` preview state.

### Changed
- Bumped version to `0.3.0` across `Cargo.toml`, `tauri.conf.json`, `package.json`, and `AboutDialog.tsx`; BYOK HTTP User-Agent now tracks `CARGO_PKG_VERSION`.
- Unified Chinese product terminology to `AI Agent` and replaced `配置分析助手` with `本地多 AI Agent 配置诊断顾问`; zero `助手` strings remain in live app code.
- Updated app labels and affordances: `导出报告` / `Export Report` footer action, `备份与防绑死 ›` summary CTA, and full hover tooltips on sidebar navigation items.
- Refreshed `README.md` / `README_zh.md` with Backup & Portability screenshots, the 5-chapter SSOT statement, and local backup offline guarantees; updated spec hygiene in `PRD_v2.md`, `DESIGN_v2.md`, and `.agents/rules/product-vision-and-commands.md`.
- Improved portability signal quality by excluding trimmable duplicate/upgrade skills already covered by static prescriptions from private-folder lock-in counts.

### Fixed
- BackupView header and breakdown now derive counts and bytes from the same live backup preview snapshot; exports are disabled while a rescan is running.
- Backup preview and exported backup state now sync after the initial auto-scan and after quarantine/restore/purge mutations; stale backup errors clear on rescans and chapter navigation.
- Global `⌘1`–`⌘5` and `⌘R` shortcuts no longer fire while a modal dialog is open.
- Added privacy and coordination ignore rules for local-only status notes and Wrangler state in `.gitignore`.

---

## [0.2.2] — 2026-12-06

New **Terracotta Liquid Glass** macOS App Icon & brand identity refresh.

### Changed
- Replaced the legacy v1 purple SVG icon with the new **Terracotta Liquid Glass** Apple continuous-curvature Squircle (`n=4.6`) icon across macOS `.icns` (with Apple HIG 82.4% Dock canvas padding), Windows `.ico`, Tauri bundle PNGs, desktop Sidebar / About dialog, `README.md` / `README_zh.md`, `agentsense.net`, and OpenGraph social preview.
- Added a dedicated pixel-faithful monochrome template icon (`tray-icon.png`) for the macOS menu bar tray (`iconAsTemplate: true`).

---

## [0.2.1] — 2026-12-06

Signed & Apple-notarized macOS Universal release and automated CI/CD notarization pipeline.

### Added
- **Apple Developer ID Signing & Gatekeeper Notarization**: Official Developer ID Application (G2) signing, Apple notarization, and stapling for both `.app` and Universal `.dmg` artifacts.
- **Automated CI Release Pipeline**: Upgraded `.github/workflows/release.yml` with App Store Connect API Key (`.p8`) notarization, `SHA256SUMS.txt` checksum generation, and multi-arch `latest.json` (`darwin-universal`, `darwin-aarch64`, `darwin-x86_64`) updater manifests.

### Changed
- Set `bundle.macOS.signingIdentity` to `null` in `tauri.conf.json` so release builds sign with `APPLE_SIGNING_IDENTITY` while local contributor builds gracefully fall back to ad-hoc signing (`-`).
- Updated `scripts/sign-and-notarize.sh` and `scripts/verify-app-bundle.sh` to prefer `.p8` API Key authentication, verify `status: Accepted`, and enforce `codesign` / `stapler` / `spctl` checks.
- Updated `README.md` and `README_zh.md` with Apple Notarized installation instructions and badges.

---

## [0.2.0] — 2026-12-06

AgentSense v2 rebuild: pure-Rust local checkup & subtraction advisor for multi-agent setups.

### Added
- **Pure-Rust Scan & Audit Engine (ADR 0008)**:
  - Declarative 10-agent registry (`Antigravity`, `Claude Code`, `Codex CLI`, `Grok Build`, `Cursor`, `Windsurf`, `OpenCode`, `Gemini CLI`, `DeepSeek Harness`, shared `.agents/skills/`).
  - Zero-dependency SHA-256, mixed CJK/ASCII context token estimator, and 3-format MCP parser (JSON `mcpServers`, Codex TOML `mcp_servers`, OpenCode `mcp`).
  - 12 offline static audit rules (`SEC-01`–`SEC-04`, `UPG-01`–`UPG-02`, `RED-01`–`RED-02`, `TOK-01`–`TOK-02`, `HLT-01`–`HLT-02`) with single-owner skill claiming and smooth saturating health score.
- **Official Upgrade Registry**: Bundled open-source `data/curated-upgrades.json` mapping loose copies to official Anthropic, Cloudflare, and Google plugins, with optional manual refresh.
- **Reversible Quarantine Vault**: Atomic move to `~/.agentsense/quarantine/` with symlink preservation, one-click undo/restore, occupied-path refusal, and host-plugin protection.
- **Optional BYOK Deep Checkup**: Unified client supporting xAI Grok, Google Gemini, DeepSeek, OpenAI, Anthropic, local Ollama, and custom OpenAI-compatible endpoints, with in-process macOS Keychain storage (`dev.agentsense.byok`) and inspectable redacted JSON payload preview.
- **Full End-to-End Bilingual Support (`English` / `中文` / `System`)**: Persisted in SQLite `app_config` with instant switching in `Settings → General`, dynamically localizing all UI views, 12 offline audit rules, curated upgrades, BYOK diagnosis prompts, Markdown exports, and native macOS menus.
- **v2 macOS Desktop UI**: Warm Editorial × Apple HIG light/dark interface with 4 views (`Overview`, `Token Bills`, `Official Upgrades`, `Quarantine`), Apple Storage-style per-agent token chart, Markdown report export, and native macOS menus & keyboard shortcuts (`⌘1`–`⌘4`, `⌘R`, `⌘,`).

### Changed
- Rewrote `contracts/tauri-commands.yaml` to a strictly typed v2 schema (19 structs, 20 commands, 7 events) enforced by `scripts/check.sh`.
- Updated `.github/workflows/release.yml`, `scripts/build-app.sh`, `scripts/verify-app-bundle.sh`, and `scripts/check-env.sh` for pure-Rust packaging with zero Python requirements.
- Tightened Tauri CSP (`default-src 'self'`) and switched desktop app bundle identifier to `dev.agentsense.app`.

### Removed
- Removed all v1 Python sidecar scripts, PyInstaller build pipeline, `requirements.txt`, legacy JSON schemas, Basket UI, and external sentiment crawlers.

---

## [0.1.0] — 2026-05-24

Initial v1 prototype (Python CLI + Tauri desktop wrapper for multi-agent asset inventory and ecosystem trend monitoring).
