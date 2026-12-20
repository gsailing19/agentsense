---
trigger: model_decision
description: "Apply when planning features, running builds/contracts/Tauri dev, editing UI, or preparing public GitHub commits in AgentSense."
---

# AgentSense — v2 Product Vision, Asset Map & Standard Commands

## 一、核心差异化（避开纯“技能管理器”红海）
AgentSense 聚焦 **做减法 + 精准升级 + 零门槛可视化**（MIT 开源，`github.com/gsailing19/agentsense`，域名 `agentsense.net`，同步作为 **Grok for Builders** 核心开源代表作）：
1. **零提示词工程（BYOK 即用）**：用户接入自己的模型 API（Gemini / Grok / DeepSeek / OpenAI / Anthropic / 本地模型），一键生成直观看板。
2. **极简清新 + ELI5 大白话**：每条诊断/建议下方均配 **ELI5 级通俗解释**（零黑话），服务开发者与非程序员个人玩家。
3. **官方/更优替代识别**：基于 `data/curated-upgrades.json` 识别第三方冗余 Skill 的官方或高口碑替代版本并给出升级引导。
4. **Context Token 隐形税 & 供应链安全体检**：量化各 Agent/项目常驻 MCP/Skill 上下文 Token 占用，静态检查明文密钥与高风险远端执行。
5. **2026 主流 Agent 声明式覆盖**：Antigravity、Claude Code、Codex CLI、Grok Build / Grok Bot、Cursor、Windsurf、OpenCode、Gemini CLI、DeepSeek Harness 及通用 `.agents/skills/`、`AGENTS.md` / `GEMINI.md` / `CLAUDE.md` 与 MCP 标准。

## 二、仓库结构地图
| 路径 | 角色与状态 |
|---|---|
| `app/` | Tauri 2 + React 18 + Vite 桌面端工程（v2 Warm Editorial × macOS 原生 UI，v0.3 含 5 章视图） |
| `app/src/components/BackupView.tsx` | 第 5 章「备份与防绑死」视图：离线脱敏备份包导出与跨工具防绑死体检 |
| `app/src-tauri/src/` | 纯 Rust 后端（`decisions/0008-rust-native-scan-engine.md`，零 Python 依赖）：声明式注册表、12 规则审计、可逆隔离区、`backup.rs`、macOS Keychain、BYOK 客户端 |
| `app/src-tauri/src/backup.rs` | 只读备份规划器、明文密钥自动抹除与离线 ZIP 导出（含 SHA-256 `manifest.json`） |
| `site/` | `agentsense.net` 官方网站与 `/privacy/` 隐私政策页、MCP 空载税榜单、Atom/Sitemaps/`llms.txt` |
| `contracts/tauri-commands.yaml` | **跨 IPC 类型与 Tauri 命令唯一真相源**（改动必须先改此 YAML 并运行生成器） |
| `data/curated-upgrades.json` | 官方替代/升级规则表（打包内置 + 可选在线更新） |
| `scripts/` | `check.sh`、`check_contract.sh`、`generate-from-contract.ts`、`build-app.sh`、`verify-app-bundle.sh`、`sign-and-notarize.sh`、`check-env.sh`、`build_mcp_observatory.py`、`sync_site_seo.py` 及对应 Python 单测 |
| `docs/` & `decisions/` & `DEVLOG.md` | `PRD_v2.md`、`DESIGN_v2.md`（若本地存在 `docs/STATUS.md` 则先阅读）、ADR 0001–0008、顶部追加的里程碑日志 |

## 三、开发与验证命令（唯一标准口径）
```bash
# 1. 合约同步（改动 contracts/tauri-commands.yaml 后必跑）
npx tsx scripts/generate-from-contract.ts

# 2. 全仓质量门禁（Contract 一致性 + TypeScript + Rust cargo check）
bash scripts/check.sh
bash scripts/check.sh --frontend-only
bash scripts/check.sh --backend-only

# 3. 单独校验合约一致性 & Rust 单测
bash scripts/check_contract.sh
(cd app/src-tauri && cargo test)

# 4. 前端 / 桌面端开发（长日志统一重定向到 tmp/ 并清理）
(cd app && pnpm dev)
(cd app && pnpm tauri dev)
```

## 四、公开仓库排除红线
对外推向 `github.com/gsailing19/agentsense` 前，务必核查 `.gitignore` 与 `git status`，严格排除私有策略文档与机器专属覆盖层：`MEMO.md`、`MONETIZATION_MEMO.md`、`审计/`、`讨论/`、`.agents/local/`、本机绝对路径及任何凭据。
