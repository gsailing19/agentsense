# AGENTS.md — AgentSense 项目宪法（Single Source of Truth）

> 本文件为跨 Agent 宿主中立的唯一事实真源（SSOT），不含任何特定宿主专有工具名或私有字段，供 Antigravity、DeepSeek Harness (DSH)、Claude Code、Codex 等通用加载。平台专属工具映射见 `GEMINI.md`（Antigravity）或各宿主配置文件。

---

## 一、项目定位（v2 演进方向 · 2026-12 定调）

**AgentSense = 面向所有 AI 用户的本地多 Agent「体检医生 & 做减法顾问」（Local AI Agent Doctor & Advisor）。**

### 核心差异化（避开纯“技能管理器”红海）
- 市场上绝大多数工具（如 `skills-manager`、`MCPHub-Desktop`、`HarnessKit`）都在做**加法与配置搬运**（帮你越装越多）。
- AgentSense 聚焦 **做减法 + 精准升级 + 零门槛可视化**：
  1. **零提示词工程（BYOK 即用）**：用户接入自己的模型 API（Gemini / Grok / DeepSeek / OpenAI / Anthropic / 本地模型），无需研究提示词或拼脚本，一键生成直观看板。
  2. **极简清新 + ELI5 大白话**：同时服务开发者与非程序员个人玩家；每条诊断/建议下方均配 **ELI5 级通俗解释**（零黑话），让人一眼看懂「每个 Agent 装了什么」「哪些多余/占资源、为什么」「有没有官方或更好的替代升级」。
  3. **官方/更优替代识别**：例如识别用户在 Antigravity/Claude/Codex 中装了第三方 Skill，但 Google/Anthropic/OpenAI/xAI 已推出官方维护或口碑显著更好的版本，清晰给出升级理由与操作引导（评估可选的一键装卸/安全停用）。
  4. **Context Token 隐形税 & 供应链安全体检**：量化各 Agent/项目的常驻 MCP/Skill 上下文 Token 占用，并静态检查明文密钥、高风险远端执行等安全隐患。
  5. **2026 主流 Agent 声明式覆盖**：优先支持 **Antigravity、Claude Code、Codex CLI、Grok Build / Grok Bot、Cursor、Windsurf、OpenCode、Gemini CLI、DeepSeek Harness** 及通用 `.agents/skills/`、`AGENTS.md` / `GEMINI.md` / `CLAUDE.md` 与 MCP 配置标准。

### 开源与对外发布目标
- 开源协议：**MIT**，目标公开仓库 `github.com/gsailing19/agentsense`，域名 `agentsense.net`。
- 同步作为 **Grok for Builders** 的核心开源代表作（原生覆盖 Grok Build / Grok Bot 生态）。

---

## 二、仓库结构与可复用资产地图

| 路径 | 角色与当前状态 |
|---|---|
| `app/` | Tauri 2 + React 18 + Vite 桌面端工程（v2 Warm Editorial × macOS 原生 UI） |
| `app/src-tauri/src/` | 纯 Rust 后端（[ADR 0008](decisions/0008-rust-native-scan-engine.md)，零 Python 依赖）：声明式注册表、扫描/解析、12 规则审计、可逆隔离区、macOS Keychain、统一 BYOK 客户端 |
| `contracts/tauri-commands.yaml` | **跨 IPC 类型与 Tauri 命令唯一真相源**（改动必须先改此 YAML 并运行生成器） |
| `data/curated-upgrades.json` | 开源维护的官方替代/升级规则表（打包内置 + 可选在线更新） |
| `scripts/` | 校验与打包脚本：`check.sh`、`check_contract.sh`、`generate-from-contract.ts`、`build-app.sh`、`verify-app-bundle.sh`、`sign-and-notarize.sh`、`check-env.sh` |
| `logo/` | Bold Eye A 品牌图标资产（SVG/PNG/ICNS/ICO） |
| `docs/` | v2 产品规格（`PRD_v2.md`）、视觉规范（`DESIGN_v2.md`）与原型（`ui-v2/prototype.html`） |
| `decisions/` | 架构决策记录（ADR 0001–0008），新增重大架构决策继续按编号沉淀 |
| `DEVLOG.md` | 里程碑开发日志（阶段性改动后在顶部追加 `## [YYYY-MM-DD]` 条目） |

---

## 三、开发与验证命令（唯一标准口径）

```bash
# 1. 合约同步（改动 contracts/tauri-commands.yaml 后必跑）
npx tsx scripts/generate-from-contract.ts

# 2. 全仓质量门禁（Contract 一致性 + TypeScript + Rust cargo check）
bash scripts/check.sh
bash scripts/check.sh --frontend-only
bash scripts/check.sh --backend-only

# 3. 单独校验合约一致性
bash scripts/check_contract.sh

# 4. Rust 单元测试
(cd app/src-tauri && cargo test)

# 5. 前端开发 / 桌面端联调
(cd app && pnpm dev)
(cd app && pnpm tauri dev)
```

---

## 四、工程铁律（不可违背）

1. **先定功能 → 再定交互/UI → 最后写代码**：v2 重建严格分阶段门禁，未经用户拍板 `docs/PRD_v2.md` 和 UI 方案前，不擅自大改 `app/src/` 或 `app/src-tauri/`。
2. **Contract-First IPC**：禁止在业务代码中手写跨 IPC 类型；任何 Tauri Command 变更必须走 `contracts/tauri-commands.yaml` → `npx tsx scripts/generate-from-contract.ts` → `bash scripts/check_contract.sh`。
3. **单一统计口径（Single Source of Truth）**：页面顶部概览、卡片、详情面板、状态栏的数字必须源自同一聚合 Selector，杜绝 v1 中同一屏幕出现三套打架数字的问题。
4. **视觉验收门禁**：所有 UI 改动必须实际渲染并截图目视核查（确认无遮挡、无大块空白浪费、明暗双模清晰、ELI5 文案易懂），不得仅靠编译通过宣告完成。
5. **本地优先与隐私安全**：
   - 本地扫描默认 100% 离线，绝不静默上传用户代码或配置。
   - 用户 BYOK API Key 仅存安全存储（macOS Keychain / 本地受保护存储），严禁写入日志、仓库或明文展示。
   - 扫描结果中若命中疑似密钥/Token，必须自动脱敏（仅展示键名或前 4 位指纹）。
   - 公开提交前严格排除私有策略文档（`MEMO.md`、`MONETIZATION_MEMO.md`、`审计/`、`讨论/`、`.agents/local/` 等）。
6. **提交前客观验证**：任何代码改动完成后，必须运行 `bash scripts/check.sh`（及相关单测）并汇报真实退出结果；冗余日志重定向到 `tmp/` 并清理。
