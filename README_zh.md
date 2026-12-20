<p align="center">
  <img src="images/logo-icon.png" width="104" alt="AgentSense" />
</p>

<h1 align="center">AgentSense</h1>

<p align="center">
  <strong>面向本地多 AI Agent 的体检与减负工具。</strong>
</p>

<p align="center">
  <a href="https://github.com/gsailing19/agentsense/releases"><img src="https://img.shields.io/badge/下载-macOS%20DMG-1f6feb" alt="下载 macOS DMG"></a>
  <img src="https://img.shields.io/badge/macOS-Apple%20已公证-111827?logo=apple&logoColor=white" alt="Apple 已公证">
  <a href="LICENSE"><img src="https://img.shields.io/badge/许可-MIT-2ea043" alt="MIT License"></a>
  <img src="https://img.shields.io/badge/技术栈-Tauri%202%20%C2%B7%20纯%20Rust-d97706" alt="Tauri 2 纯 Rust">
  <a href="README.md">English</a>
</p>

---

## 为什么做 AgentSense？

市面上的多数 Agent 工具都在帮你越装越多。用久之后，每款 Agent 底下都会堆满散装拷贝、超长规则文件、过期插件，甚至残留明文密钥——每一轮对话都在悄悄多付上下文 Token 税。

**AgentSense 专注做减法。** 它在本地快速扫描你的所有 AI Agent，算清每一笔常驻 Token 账单，标出已有官方维护版的旧副本，拦截明文密钥与高危脚本，并提供可随时撤销的隔离清理。

- **默认 100% 离线**：纯 Rust 引擎，零 Python 依赖，零遥测，绝不静默上传本地文件。
- **人话诊断**：每条建议直说原因和省下的 Token，不堆术语。
- **可逆隔离区**：停用的技能原子移入 `~/.agentsense/quarantine/`，完整保留软链接，支持一键还原。
- **一键脱敏安全备份与跨 AI Agent 防绑死体检**：将规则、技能与 MCP 配置离线打包至 `~/Downloads/AgentSense-Backup-*.zip` 并附 SHA-256 `manifest.json`；包内自动把检出的明文密钥抹除为 `<REDACTED_BY_AGENTSENSE>` 且绝不改动原文件，`.env` 与钥匙串凭据绝不入包。
- **全链路中英双语**：在「设置 → 通用」中一键切换 **English / 中文 / 跟随系统**，全视图、12 条规则、BYOK 复检与 macOS 原生菜单同步生效。
- **可选 BYOK 深度复检**：接入你自己的 xAI Grok、Gemini、DeepSeek、OpenAI、Anthropic 或本地 Ollama；API Key 仅存于 macOS Keychain。

---

## 界面预览

| 体检概览（浅色） | 体检概览（深色） |
|---|---|
| ![体检概览 浅色](images/screenshot-overview-light.png) | ![体检概览 深色](images/screenshot-overview-dark.png) |

| 备份与防绑死（浅色） | 备份与防绑死（深色） |
|---|---|
| ![备份与防绑死 浅色](images/screenshot-backup-light.png) | ![备份与防绑死 深色](images/screenshot-backup-dark.png) |

| Token 账单 | BYOK 与隐私边界 |
|---|---|
| ![Token 账单](images/screenshot-bills.png) | ![设置与隐私](images/screenshot-preferences.png) |

---

## 支持的 Agent

内置 10 个声明式 Agent 扫描目标，开箱即用：

- **Antigravity**（`~/.gemini/config/`、`~/.gemini/GEMINI.md`）
- **Claude Code**（`~/.claude/`、`~/.claude.json`）
- **Codex CLI**（`~/.codex/`）
- **Grok Build**（`~/.grok/` 或 `$GROK_HOME`）
- **Cursor**（`~/.cursor/`）
- **Windsurf**（`~/.codeium/windsurf/`）
- **OpenCode**（`~/.config/opencode/`）
- **Gemini CLI**（`~/.gemini/settings.json`）
- **DeepSeek Harness**（`~/.dsh/` 或 `$DSH_HOME`）
- **共享 `.agents` 技能目录**（`~/.agents/skills/`）

---

## 12 条本地静态体检规则

| 分类 | 规则编号 | 检查内容 |
|---|---|---|
| **安全** | `SEC-01` – `SEC-04` | 明文 API Key / Token（自动脱敏为前 4 位指纹 `xxxx***`）、`curl \| sh` 远端执行、破坏性 Shell 命令、未锁定版本的 `npx -y` / `uvx` MCP 包 |
| **官方升级** | `UPG-01` – `UPG-02` | 对照开源规则表 `data/curated-upgrades.json` 识别已有官方插件（Anthropic / Cloudflare / Google）的散装旧副本，同 Agent 精准去重并保护宿主官方插件不被误隔离 |
| **重复冗余** | `RED-01` – `RED-02` | 同内容哈希的重复拷贝、跨目录同名技能冲突 |
| **Token 膨胀** | `TOK-01` – `TOK-02` | 过长的全局常驻指令文件（`AGENTS.md` / `CLAUDE.md` / `GEMINI.md`）与超过 12 KB 的 `SKILL.md` 正文 |
| **健康状态** | `HLT-01` – `HLT-02` | 失效软链接、缺失 `SKILL.md` 的异常目录 |

概览页、Token 账单、官方升级、隔离区与备份防绑死 5 个章节共用同一套聚合口径（SSOT），全屏数字严格一致。

---

## 隐私与离线保障

1. **默认离线**：本地扫描不发起任何网络请求。
2. **macOS Keychain 托管密钥**：BYOK API Key 通过进程内 `security-framework` 存入 macOS Keychain（`dev.agentsense.byok`），绝不写入 SQLite、配置文件或日志。
3. **发前可预览脱敏载荷**：触发可选 BYOK 复检前，可一键查看完整 JSON 载荷——仅发送脱敏后的匿名技能编号与截断摘要，自动剔除本机路径（用户主目录绝对路径）与疑似密钥。
4. **安全隔离不误删**：停用操作仅做原子移动，并禁止操作用户主目录、系统目录及官方插件目录。
5. **本地脱敏安全备份**：离线导出至 `~/Downloads/AgentSense-Backup-*.zip` 并附 SHA-256 `manifest.json`；原始文件只读不改，压缩包副本内检出的明文密钥自动抹除为 `<REDACTED_BY_AGENTSENSE>`，`.env`、钥匙串凭据与隔离区内容绝不入包。

本地状态全部保存在 `~/Library/Application Support/dev.agentsense.app/` 与 `~/.agentsense/quarantine/`。

---

## 下载安装

前往 [GitHub Releases](https://github.com/gsailing19/agentsense/releases) 下载最新 macOS DMG：

- **macOS 12.0+**（支持 Apple Silicon 与 Intel 通用二进制，零 Python 依赖，开箱即用）。
- **已通过 Apple Developer ID 签名与 Apple 公证**：打开 DMG 将 **AgentSense** 拖入 **应用程序（Applications）** 即可直接运行，无需绕过 Gatekeeper，并内置签名校验的自动更新。

---

## 从源码构建

### 环境要求

- macOS 12.0+（已安装 Xcode Command Line Tools）
- [Rust](https://rustup.rs/)（stable）
- Node.js 20+ 与 `pnpm`

### 本地开发

```bash
git clone https://github.com/gsailing19/agentsense.git
cd agentsense

cd app
pnpm install
pnpm tauri dev
```

### 校验与打包

```bash
# 合约一致性 + TypeScript + Rust 编译门禁
bash scripts/check.sh

# Rust 单元测试与隔离沙箱集成测试
(cd app/src-tauri && cargo test)

# 构建纯 Rust macOS .app / .dmg 并验证无 Python sidecar
bash scripts/build-app.sh
```

---

## 目录结构

```text
agentsense/
├── app/
│   ├── src/                        # React 18 + TypeScript + Vite 桌面端界面
│   │   ├── components/             # 5 个章节与弹窗：概览、Token 账单、官方升级、隔离区、备份
│   │   │   └── BackupView.tsx      # 备份与防绑死视图（离线脱敏 ZIP 导出）
│   │   ├── contexts/               # 浅色 / 深色 / 跟随系统主题
│   │   └── lib/                    # 自动生成的 IPC 合约、SSOT 指标、模型厂商清单
│   └── src-tauri/src/              # 纯 Rust Tauri 2 后端（ADR 0008）
│       ├── collectors/registry.rs  # 10 个声明式 Agent 注册表
│       ├── scanner/                # 零依赖 SHA-256、Token 估算、MCP/技能解析器
│       ├── auditor.rs              # 12 条静态体检规则与平滑健康度曲线
│       ├── quarantine.rs           # 原子可逆隔离区
│       ├── backup.rs               # 离线脱敏备份规划器与 ZIP 导出
│       ├── keychain.rs             # macOS Keychain 进程内安全封装
│       ├── byok.rs                 # 统一 BYOK 客户端（6 家厂商 + 自定义）
│       └── db.rs                   # 本地 SQLite 配置与元数据存储
├── contracts/
│   └── tauri-commands.yaml         # Rust ↔ TypeScript 跨进程合约唯一真源
├── data/
│   └── curated-upgrades.json       # 社区可贡献的官方替代规则表
├── docs/                           # v2 产品规格（PRD_v2）与视觉规范（DESIGN_v2）
├── decisions/                      # 架构决策记录（ADR）
├── site/                           # agentsense.net 官网、隐私政策页、MCP 基准榜单与 SEO 订阅文件
├── images/                         # README 与官网 Retina 截图
└── scripts/                        # 合约生成器、质量门禁、SEO/基准构建脚本、macOS 打包与签名脚本
```

---

## 参与贡献

欢迎提交 PR 扩充 [`data/curated-upgrades.json`](data/curated-upgrades.json) 中的官方替代规则，或在 `app/src-tauri/src/collectors/registry.rs` 中补充新的 Agent 声明。

如修改了 `contracts/tauri-commands.yaml`，请先重新生成绑定并通过门禁检查：

```bash
npx tsx scripts/generate-from-contract.ts
bash scripts/check.sh
```

---

## 开源协议

MIT — 详见 [LICENSE](LICENSE)。
