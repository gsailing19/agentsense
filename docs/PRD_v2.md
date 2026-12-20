# AgentSense v2 产品需求文档（PRD）

> **状态**：Phase 1 已拍板定案（2026-12-06）
> **定位**：面向开发者与非程序员个人玩家的本地多 Agent「体检医生 & 做减法顾问」（Local AI Agent Doctor & Advisor）
> **开源目标**：MIT 协议 · `github.com/gsailing19/agentsense` · `agentsense.net`
> **阶段门禁**：本文档锁定功能范围与架构决策；UI 视觉与交互原型在 Phase 2 逐屏验收后再进入 Phase 3 工程落地。

---

## 一、产品定位与核心差异化

### 1.1 避开红海：不做第 100 个“做加法管理器”
2026 年的 AI Agent 工具生态已进入「技能/MCP 管理红海」——头部工具（如 `skills-manager`、`HarnessKit`、`MCPHub-Desktop`、`AgentSkillsManager`）几乎全部聚焦于 **市场搜索、中央仓库、跨 50+ 工具软链同步、MCP 进程代理、复杂编辑**，本质都在帮用户「越装越多」。

真实用户的隐形痛点恰恰相反：
- **一份文件，多份账单**：多个 Agent 各自扫不同目录，很多 Skill 被静默拷贝了 2–3 份且发生版本漂移，每轮对话还没开口就已经白交数千 Token 税。
- **官方出了新版却还在用旧社区版**：散装第三方 Skill 早已过期，而 Anthropic / Google / OpenAI / xAI / Cloudflare 等已提供官方维护或插件化替代品，用户根本无从得知。
- **零门槛体检空白**：现有安全/管理工具几乎全是极客控制台或纯 CLI，非程序员看不懂术语，更不想自己写复杂提示词或脚本去排查配置。

### 1.2 AgentSense v2 北极星主张
1. **做减法 + 精准升级**：帮你看清「装了什么、哪几个多余/太胖/有风险、哪个该换官方维护版」，一键安全瘦身而非鼓动堆料。
2. **零提示词工程 + BYOK 即用**：支持接入用户自有模型 API（Google Gemini、xAI Grok、DeepSeek、OpenAI、Anthropic、本地 Ollama），无需写提示词，一键获得语义级减法处方。
3. **清新极简 + ELI5 大白话**：原生 macOS 清新质感；每一条诊断与升级建议下方都配 1–2 句 **ELI5 级白话解释**，零技术背景也能一眼看懂原因与后果。
4. **本地优先 & 隐私零妥协**：纯本地 Rust 离线扫描默认可用；API Key 仅存 macOS Keychain；扫描命中的敏感凭据全程自动脱敏（仅展示键名或前 4 位指纹）。

---

## 二、竞品红海研究与功能裁决

### 2.1 头部竞品核心定位与空白（2026-12 GitHub 抽查）

| 竞品仓库 | 规模与活跃度 | 核心定位 | 真实痛点 / 留给 AgentSense 的空白 |
|---|---|---|---|
| `xingkongliang/skills-manager` | ~8.0k★ · 活跃 | 中央库 + Presets + skills.sh 市场 + 50+ 工具同步 | 纯做加法；Agent 目录迁移后残留 stale target、部分工具不认 symlink、不管装多后的 Token 税 |
| `skrstop/MCPHub-Desktop` | ~1.1k★ · Tauri 2 | MCP 聚合 + Skills + RAG 知识库 + 本地 GGUF 模型 | 极重（需 Node/UV/Bun 运行时），面向极客运维，普通用户门槛过高 |
| `RealZST/HarnessKit` | ~510★ · 活跃 | 全套扩展管理（Skills/MCP/Plugins/Hooks/CLIs）+ 20 规则 Trust Score 安全审计 | 极客向大而全控制台；无 Token 隐形税账单、无官方替代升级、无 BYOK 语义去重、无 ELI5 |
| `rolecraft-sh/rolecraft` | ~99★ · 活跃 | 安全优先零依赖 CLI（装前静态评分，90 Agent） | 纯 CLI，无可视化看板，面向命令行开发者 |
| `lasoons/AgentSkillsManager` | ~90★ · 2026-01 停更 | IDE 扩展 + 搜 ~58K 云端目录一键安装 | 典型纯加法搬运器 |
| `oliwier-xiao/agent-skills-manager` | ~10★ · 小众灵感源 | Linux Omarchy 顶栏小组件：算各 Agent 每轮 Token 税 + 抓双命名冲突/过期 Token | 仅限 Linux 特定桌面顶栏；无 macOS 独立 App、无安全体检、无官方替代、无 AI/ELI5 |

### 2.2 典型多 Agent 环境实测验证（验证需求真实性）
在同时安装 Antigravity、Claude Code、Codex、OpenCode、DeepSeek Harness 的典型开发机上抽样勘察可见：
- 仅 `SKILL.md` 副本即存在 **15 组跨 Agent 物理重复且已发生版本漂移**（如同一云厂商技能在 Claude/Codex 保留旧版 8–14 KB 副本，而在官方插件目录已升级到 28–32 KB）。
- 常驻上下文「隐形税」显著：单个 Agent 仅 Skill 清单元数据即可消耗 **2,000–7,500+ tokens/轮**，叠加 `CLAUDE.md` / `AGENTS.md` / `GEMINI.md`（各 1,000–2,400 tokens）以及单篇高达 25–42 KB（~8,000–14,000 tokens）的超胖 Skill，不做减法极易拖慢响应并拉高账单。
- 同功能但不同名的语义撞车普遍存在（如文档生成类、浏览器自动化类各装多套），纯规则无法完全识别，必须靠 BYOK 语义医生补全。

### 2.3 红海砍掉 / 必须保留 / 差异化杀手功能清单

#### 🔴 红海砍掉清单（v2 明确不做）
- 云端海量技能市场搜索与 58K 目录浏览器（不与 `skills.sh` / Smithery / `skills-manager` 肉搏）
- 中央技能库、跨 50+ 工具软链同步引擎、Presets/Kits 打包分发
- v1 遗留重型交互：底部 40/200px「篮子（Basket）」系统、拖拽部署矩阵、三层缩进文件树、右栏 4 Tab 重型详情抽屉
- RAG 知识库、本地 GGUF 模型托管、MCP 运行时代理
- 复杂内置编辑器（SKILL.md 代码编辑、Hooks 编排器、环境变量管理器）
- v1 外部社区舆情爬虫与热点报纸页（`TrendsPage`、Reddit/HN/掘金情感分析及对应 Python 脚本）

#### 🟡 必须保留与加固清单（v2 最小坚实底座）
- **Rust 原生秒级本地扫描**：只展示本机真实检测到的 Agent，拒绝用未安装列表制造噪音。
- **单一统计口径（Single Source of Truth）**：总览健康分、Agent 卡片、明细列表、导出报告全部源自同一聚合 Selector。
- **高信噪比静态安全与健康检查**：聚焦真隐患并自动脱敏，拒绝无意义警告轰炸。
- **安全可逆的减法闭环**：支持一键「安全停用（移入隔离区，随时一键还原）」、一键复制对应 Agent 精确命令、打开原文件所在位置。
- **原生 macOS 清新体验**：浅色暖纸优先 + 暗色适配、托盘常驻、独立设置窗口、`Cmd+R` 一键体检。

#### 🟢 差异化杀手功能清单（v2 核心护城河）
1. **「一份文件，多份账单」Context Token 隐形税看板**：按 Agent 直观拆解每轮对话开场白白消耗的 Token（`常驻指令文件 + Skill 清单税 + MCP 工具估算`），高亮超胖 Skill 与跨 Agent 漂移副本。
2. **「第三方 → 官方/更优维护」升级顾问**：识别散装/旧版社区 Skill 或 MCP，对照官方维护源（Anthropic / Google / OpenAI / xAI / Cloudflare 等），用对比卡片讲清「为什么要换」与精确升级路径。
3. **零提示词 BYOK AI 医生 + ELI5 大白话双层解读**：不写一句提示词，接入自有 API 即自动识别语义撞车（功能重叠的不同名 Skill）、生成个性化减法处方，并为每条诊断提供零黑话 ELI5 白话说明。
4. **「减法前后」健康体检报告导出**：可视化展示「清理 N 项后每轮预计省下 X Tokens、健康度提升 Y 分」，支持导出 Markdown / 精简卡片图，兼顾个人留档与社区分享。

---

## 三、已拍板核心产品与架构决策（Phase 1 Lock）

| 编号 | 决策主题 | 最终拍板方案 |
|---|---|---|
| **D1** | 官方/更优替代数据源与更新机制 | **混合三层**：① App 内置开源策展映射表（`curated-upgrades.json`）；② 托管于 GitHub 仓库并支持 App 定期静默增量拉取（带本地签名/Schema 校验，离线回退内置版）；③ BYOK 开启时由大模型补充识别未收录的官方或更优替代品。 |
| **D2** | 「做减法与升级」的操作权限边界 | **渐进安全操作**：支持一键**安全停用/移入隔离区**（移动至 `~/.agentsense/quarantine/<timestamp>/` 并记录原路径与元数据，支持随时一键无损还原）+ 一键**复制对应 Agent 的精确升级/卸载命令**（含针对各 Agent 的正确命令语法）+ **在 Finder 中显示**。v2.0 暂不做自动下载安装器或直接改写复杂 JSON/TOML（避免破坏用户环境）。 |
| **D3** | Context Token 账单与安全体检颗粒度 | **轻量快扫 + 高信噪比深度**：本地快速估算各 Agent 每轮常驻 Token 税（常驻指令文件 + Skill 元数据 frontmatter + MCP 工具定义估算 + 展开全量体积预警），并运行 **12 条高信噪比静态安全与健康规则**（详见第四章）。 |
| **D4** | BYOK 与纯离线基础版的体验分层 | **离线即完整可用 + BYOK 深度赋能**：<br>- **离线基础版（零配置）**：完整扫描全景、Token 隐形税账单、跨 Agent 重复与版本漂移、策展表级官方替代识别、12 条静态安全/健康体检、内置高质量静态 ELI5 文案。<br>- **BYOK 增强版**：解锁跨名称语义撞车识别、结合本机组合的个性化减法处方、面向非程序员的定制 ELI5 解读与答疑。 |
| **D5** | Rust 引擎与 Python sidecar 去留 | **彻底移除 Python sidecar**：落地 ADR 0008 第二期，删除 `python.rs`、`basket.rs` 及 `scripts/` 下遗留 Python 推荐/舆情脚本；v2 后端 100% 纯 Rust（扫描 + 规则审计 + 隔离区管理 + macOS Keychain + 统一 BYOK HTTP 客户端），实现零 Python 依赖的纯净单包。 |
| **D6** | 首批 Agent 覆盖与 BYOK Provider 策略 | **声明式 Agent 注册表覆盖 8 大主流 + 通用标准**：① Antigravity、② Claude Code、③ Codex CLI/App、④ Grok Build / Grok Bot、⑤ Cursor、⑥ Windsurf、⑦ OpenCode、⑧ Gemini CLI，外加通用 `~/.agents/skills/`（含项目级 `.agents/skills/`）与 DeepSeek Harness（`~/.dsh/`）。<br>**BYOK Provider 策略**：将 **Google Gemini、xAI Grok、DeepSeek、OpenAI、Anthropic、本地 Ollama（及自定义 OpenAI-Compatible）** 平等列为一等公民预设，保持产品中立的同时自然支持 Grok Build 与 xAI Grok API 端到端体验。 |

---

## 四、核心体检模型与规则规格

### 4.1 声明式 Agent 注册表（v2.0 首批覆盖）

| Agent | 探测与配置路径（全局 / 项目） | 采集对象 |
|---|---|---|
| **Antigravity** | `~/.gemini/config/skills/`、`~/.gemini/config/plugins/*/skills/`、`~/.gemini/antigravity/builtin/skills/`、`~/.gemini/config/mcp_config.json`、`~/.gemini/GEMINI.md` / `./GEMINI.md` | Skills、Plugin Skills、MCP、指令文件 |
| **Claude Code** | `~/.claude/skills/`、`~/.claude/plugins/`、`~/.claude/settings.json`、`~/.claude.json`、`~/.claude/CLAUDE.md` / `./.claude/`、`./.mcp.json`、`./CLAUDE.md` | Skills、Enabled Plugins、MCP、指令文件 |
| **Codex** | `~/.codex/skills/`、`~/.codex/config.toml`（兼容 `[mcp_servers.<name>]` 平铺与嵌套格式）、`~/.codex/AGENTS.md` / `./AGENTS.md` | Skills、MCP、指令文件 |
| **Grok Build / Grok Bot** | `$GROK_HOME` 或 `~/.grok/skills/`、`~/.grok/config.toml` / `./.grok/skills/`、`./.grok/config.toml` | Skills、MCP、指令文件 |
| **Cursor** | `~/.cursor/skills/`、`~/.cursor/mcp.json`、`~/.cursor/rules/` / `./.cursor/` | Skills、MCP、Rules |
| **Windsurf** | `~/.codeium/windsurf/`（skills / `mcp_config.json` / rules） / `./.windsurf/` | Skills、MCP、Rules |
| **OpenCode** | `~/.config/opencode/skills/`、`~/.config/opencode/opencode.json`、`~/.config/opencode/AGENTS.md` | Skills、MCP、指令文件 |
| **Gemini CLI** | `~/.gemini/skills/`、`~/.gemini/settings.json`、`~/.gemini/GEMINI.md` | Skills、MCP、指令文件 |
| **通用标准 & DSH** | `~/.agents/skills/`、`./.agents/skills/`、`~/.dsh/skills/`、`~/.dsh/AGENTS.md` | 跨宿主共享 Skills、指令文件 |

> 注：未检测到的 Agent 默认不出现在主看板，可在设置页查看支持清单。

### 4.2 Context Token 隐形税估算口径（透明可解释）
所有估算公式在 UI 上提供一键“如何计算”的 ELI5 说明，避免黑盒数字：
1. **常驻指令税（Always-on Instructions）**：扫描各 Agent 加载的全局 + 当前项目 `AGENTS.md` / `CLAUDE.md` / `GEMINI.md` / Rules 字符数，按中英混合经验系数折算估算 Token（ASCII ~4 chars/token，非 ASCII ~1.5 chars/token）。
2. **Skill 列表税（Skill Metadata Tax）**：扫描每个已启用 Skill 的 `SKILL.md` frontmatter（`name` + `description`），累计每轮系统提示必然注入的目录成本。
3. **MCP 工具定义税（MCP Schema Tax）**：本地不启动外部 MCP 进程，按已启用 MCP Server 数量采用保守区间估算（并在 UI 明确标注「估算值，实际取决于各 MCP 暴露的工具数量」）。
4. **单次展开体积预警（On-Demand Bloat）**：统计 `SKILL.md` 正文字节数，对 `> 12 KB`（约 4,000+ tokens）的超胖 Skill 给出轻量提示。

### 4.3 12 条高信噪比本地静态体检规则

| 分类 | 规则 ID | 检测内容 | 严重级 | 默认处置建议 |
|---|---|---|---|---|
| **安全红线** | `SEC-01` | MCP 配置或 Skill 脚本中出现疑似明文 API Key / Token（正则匹配高熵前缀如 `sk-`、`AIza`、`xai-`、`ghp_` 等，**严格脱敏仅显键名与前 4 位**） | 高危 | 改用环境变量或安全密钥库 |
| **安全红线** | `SEC-02` | Skill 脚本/指引包含高危远端管道执行（`curl ... \| sh`、`wget ... \| bash` 等） | 高危 | 核查来源或移入隔离区 |
| **安全红线** | `SEC-03` | MCP 配置使用未锁定版本的动态拉取命令（如 `npx -y <pkg>`、`uvx <pkg>` 无 `@version`） | 中危 | 锁定明确版本号防供应链漂移 |
| **安全红线** | `SEC-04` | Skill 指令或脚本包含危险破坏性命令模式（如无保护 `rm -rf`、越权修改系统敏感路径） | 中危 | 人工复核或停用 |
| **官方升级** | `UPG-01` | 命中开源策展表：已装第三方/社区 Skill 存在官方维护或显著更优替代品 | 建议升级 | 展示对比理由 + 复制官方安装命令 + 停用旧版 |
| **官方升级** | `UPG-02` | 同一能力的散装副本落后于本机已安装的官方插件版（如散装旧版 vs 插件目录新版） | 建议瘦身 | 停用散装旧副本，统一用官方插件版 |
| **减法去重** | `RED-01` | 跨 Agent 同名 Skill 物理重复拷贝（非 symlink）且内容字节/哈希发生漂移 | 建议瘦身 | 保留最新版本，停用其余过时副本 |
| **减法去重** | `RED-02` | 跨 Agent 同名 Skill 物理重复（内容一致，但导致多份常驻 Token 账单） | 提示 | 评估仅在主力 Agent 保留 |
| **Token 减税** | `TOK-01` | 单个 Agent 每轮常驻 Token 税超过阈值（默认 > 6,000 tokens/轮） | 建议瘦身 | 优先停用低频 Skill 或精简全局指令文件 |
| **Token 减税** | `TOK-02` | 单个 `SKILL.md` 正文超胖（> 12 KB） | 提示 | 拆分为按需加载的参考文档或停用 |
| **配置健康** | `HLT-01` | 目录名与 `SKILL.md` frontmatter `name` 不一致（导致不同 Agent 触发命令错位） | 提示 | 提示实际触发名或修正目录名 |
| **配置健康** | `HLT-02` | 失效软链（Broken Symlink）、缺失 `SKILL.md` 的空壳目录或损坏的 MCP JSON/TOML | 中危 | 一键移入隔离区清理 |

### 4.4 BYOK 智能医生（可选增强层）
- **零提示词体验**：内置经过调优的结构化体检 Prompt 模板，仅发送脱敏后的元数据摘要（Agent 名称、Skill 名称、简短 description、体积、MCP 名称——**绝不发送源码、环境变量值或任何密钥**）。
- **核心增值产出**：
  1. **语义撞车识别**：揪出名字不同但能力高度重叠的 Skill 组合（例如同一 Agent 下同时装了多个同类文档/搜索/前端技能），给出“留谁、停谁”的理由。
  2. **非规则库内的官方/更优替代补充**：结合模型知识提示新兴官方工具或生态替代方案（标注「AI 建议，请核实」区分于确定性规则）。
  3. **个性化 ELI5 大白话处方**：用零术语白话总结“你的这套多 Agent 配置现在最大的问题是什么、先删哪 3 个最划算”。
- **隐私透明度**：每次触发 BYOK 分析前可预览即将发送的脱敏 JSON 负载摘要，并支持 100% 本地 Ollama 模型零外发运行。

---

## 五、信息架构与 UI 原则（供 Phase 2 原型设计承接）

> Phase 2 将由主脑结合 `gemini-frontend-design`、`modern-web-guidance`、`eli5` 进行高审美原生 macOS 界面原型设计与逐屏截图验收，此处仅锁定信息架构与体验红线：

1. **极简结构（彻底抛弃 v1 三栏与底部篮子）**：
   - **主导航收敛为 2 个核心视图 + 2 个轻量辅助入口**：
     - **体检单（Checkup，默认首页）**：顶部单一数据源健康概览（健康分 / 已装 Agent / 每轮 Token 税 / 预计可省）+ 分组行动卡片（🔴 安全红线 → 🟡 官方替代升级 → 🟢 重复瘦身与减税）。每张卡片标配「一句大白话结论 + ELI5 白话解读框 + 明确轻量操作（安全停用 / 复制命令 / 查看位置）」。
     - **Agent 账单（Agents & Bills）**：仅列本机已装 Agent；每个 Agent 一张清爽卡片展示「每轮常驻 Token 税分段进度条（指令文件 / Skill 清单 / MCP）」与资产列表，支持按状态筛选与单项停用。
     - **隔离区（Quarantine，顶栏轻量入口）**：查看已停用的 Skill/配置，支持随时一键无损还原或彻底清理。
     - **偏好设置（`Cmd+,` 独立原生窗口）**：BYOK Provider 预设配置（macOS Keychain 存储）、一键测试连通性、规则库更新状态、扫描根目录设置。
2. **视觉与文案红线**：
   - 浅色暖白优先，自动适配深色模式；原生 macOS 系统字体（SF Pro / SF Mono）；高留白、克制色彩、零拥挤数据表格。
   - 任何技术术语旁必须落到 ELI5 白话解释；绝不在同一屏出现两套冲突统计数字。

---

## 六、Rust 后端资产复用、清理与 Contract-First 演进

### 6.1 现有资产处置地图
| 现有模块 | 处置方式 | 说明 |
|---|---|---|
| `app/src-tauri/src/scanner/` | **重构升级** | 保留强类型扫描骨架、事件流与原子落盘；扩展 Token 估算、指令文件、哈希指纹与 12 条规则审计引擎 |
| `app/src-tauri/src/collectors/` | **精简重构** | 保留 `common.rs`、`claude.rs`、`codex.rs`（修复 TOML 平铺解析）、`opencode.rs`；新增声明式注册表驱动的 Antigravity / Grok Build / Cursor / Windsurf / Gemini CLI / `.agents` / DSH 采集器；移除 v1 5 个外部 API 采集器与非核心旧 IDE 采集器 |
| `app/src-tauri/src/db.rs`, `proxy.rs`, `state.rs` | **复用扩展** | 复用 SQLite 本地状态、代理探测与取消令牌；新增 Keychain 安全存储封装与 `quarantine.rs`（安全隔离区）、`byok.rs`（统一模型客户端）、`auditor.rs`（规则引擎） |
| `app/src-tauri/src/python.rs`, `basket.rs` | **彻底删除** | Phase 3 移除，同步从 `contracts/tauri-commands.yaml` 清理对应废弃命令 |
| `scripts/*.py`（推荐/爬虫/sidecar） | **彻底清理** | 保留 `scripts/check.sh`、`check_contract.sh`、`generate-from-contract.ts`、`sign-and-notarize.sh`、`build-app.sh` |
| `logo/` | **已升级** | 历史 v1 草稿曾称 Bold Eye A；当前品牌图标已定稿为 **方案 C · 陶土液态玻璃 / Terracotta Liquid Glass**，资产同步至 `app/src-tauri/icons/`、`logo/` 与 `site/assets/` |

### 6.2 工程与安全铁律（延续 `AGENTS.md`）
- **Contract-First**：所有新 Tauri Commands（`run_checkup`、`load_checkup`、`quarantine_item`、`restore_item`、`list_quarantine`、`run_byok_diagnosis`、`save_byok_key`、`test_byok_connection`、`refresh_curated_rules` 等）统一先定义在 `contracts/tauri-commands.yaml`，经生成器同步 Rust 与 TypeScript 类型。
- **质量门禁**：每次代码提交必过 `bash scripts/check.sh` 与 `(cd app/src-tauri && cargo test)`；UI 变更必经实际渲染截图目视验收。

---

## 七、分阶段推进路线

- **Phase 1（已完成）**：竞品红海深挖、本机实测验证、功能增删裁决、关键决策拍板，沉淀 `docs/PRD_v2.md`。
- **Phase 2（下一步）**：由主脑主导清新极简 + ELI5 的原生 macOS UI/交互重设计，先构建可独立渲染的交互原型（使用真实脱敏样本数据），逐屏截图视觉验收（含明/暗双模与窄窗适配）并由用户拍板。
- **Phase 3（工程落地）**：
  1. 清理 Python sidecar 与 Basket 遗留债务，敲定新版 `contracts/tauri-commands.yaml`。
  2. 以小范围低歧义模块（如声明式 Agent 采集器 / 静态规则单测）开展 `.agents/skills/dsh-flash-worker/SKILL.md` 混合协作试点（主脑设计+审查 `git diff`，本机 DSH + DeepSeek v4.1 Flash 执行编码与单测）。
  3. 完成端到端 Tauri 联调、真实多 Agent 实机体检验收、开源仓库洁净度检查与 `agentsense.net` / Grok for Builders 发布素材准备。

---

## 八、v0.3 规划：本地资产安全备份包 & 跨工具防绑死体检

> **状态**：Phase 1 功能与契约规格待拍板（2026-12-20）
> **前置约束**：延续 v2「100% 本地离线优先、零遥测、Contract-First、SSOT 单一统计口径与 ELI5 大白话」全部铁律；本章节未获拍板前不修改 `app/` 与 `contracts/` 代码。

### 8.1 业务目标与范围边界

多款 AI Agent 混用时，用户长期积累的规则文件、Skills 与 MCP 配置高度分散在各工具私有目录中，带来三大现实风险：
1. **换工具或换电脑被绑死**：大量技能只落在某个 AI Agent 的私有目录下，或 MCP 参数写死了本机绝对路径与未锁版本的动态拉取命令，迁移即失灵。
2. **明文密码随配置裸奔**：手工拷贝配置文件留档或同步时，极易把写死在 `mcp.json` / `config.toml` 里的明文 API Key 一并泄露。
3. **缺少防断供离线快照**：用户需要一键把本机真实有效的规则、技能与 MCP 配置安全打包成可校验的离线 ZIP，随时兜底防丢失。

**明确范围边界（做什么 / 绝不做什么）**：
- **覆盖范围（仅白名单本地配置资产）**：只针对 AgentSense 声明式注册表已扫描到的 10 款编码 Agent（Antigravity、Claude Code、Codex CLI/App、Grok Build、Cursor、Windsurf、OpenCode、Gemini CLI、DeepSeek Harness 与跨宿主共享 `~/.agents/skills/`）的本地规则/指令文件、Skills 目录与 MCP 配置文件进行体检与离线打包。
- **绝对禁区（明确不做）**：
  - **绝不碰**任何云端网页端聊天记录爬虫、第三方账号数据抓取、登录态窃取或违规绕过机制；
  - **绝不打包** `~/.agentsense/` 内部状态（SQLite 数据库、隔离区 manifest）、macOS Keychain 里的 BYOK 密钥、项目 `.env` 文件或任何系统隐藏凭据；
  - **绝不静默上传**任何备份包或配置摘要至云端，全程 100% 本机离线完成。

### 8.2 跨工具防绑死体检（Portability & Anti-Lock-In）

防绑死体检完全复用现有 `CheckupReport` 扫描产出，**不新增扫描类 IPC**，由前端唯一 SSOT 聚合函数 `computeCheckupMetrics`（位于 `app/src/lib/metrics.ts`）统一计算 `metrics.portability`，确保只统计隔离区过滤后的活跃资产（`agents` 与 `activeRx`）。

#### 评分与问题计数模型（SSOT）
- **待优化问题总数**：`issueCount = secretRiskCount + brokenSymlinkCount + unpinnedMcpCount + hardcodedPathCount + userSkillCount`
- **可迁移健康分（0–100）**：
  `rawPenalty = userSkillCount * 4 + brokenSymlinkCount * 10 + unpinnedMcpCount * 8 + secretRiskCount * 12 + hardcodedPathCount * 6`
  `score = Math.max(0, 100 - Math.min(100, rawPenalty))`

#### 5 类防绑死检测项与 ELI5 大白话说明

| 检测项 | SSOT 字段与数据来源 | 单项扣分 | ELI5 大白话解读（面向非程序员） | 建议动作 |
|---|---|---:|---|---|
| **含明文密钥配置** | `secretRiskCount`（同源 `activeRx` 中 `rule_id === "SEC-01"`） | `-12` | 把密码直接写死在配置文件里，换电脑、备份或发给别人时最容易泄露。导出备份包时会自动帮你抹掉，平时也建议改用环境变量。 | 查看脱敏位置 / 改用环境变量 |
| **失效软链** | `brokenSymlinkCount`（`liveSkills` 中 `symlink_broken === true`） | `-10` | 这个快捷方式指向的原文件已经不见了，留着不仅占目录还会拖累跨机同步，打包时会自动跳过。 | 一键移入隔离区清理 |
| **未锁版本的动态 MCP** | `unpinnedMcpCount`（`mcp_servers` 中 `unpinned_dynamic === true`，如 `npx -y` / `uvx` 无 `@version`） | `-8` | 每次启动都要临时去网上拉最新版，换电脑或断网时容易突然变样甚至打不开。把版本号锁死更稳妥。 | 复制锁版本建议 / 查看配置 |
| **写死本机绝对路径参数** | `hardcodedPathCount`（MCP `args` 命中 `~/`、用户主目录绝对路径、`/home/` 或盘符绝对路径） | `-6` | 参数里绑死了当前电脑的用户名或文件夹位置，换一台电脑立刻找不到路径。改用环境变量或相对路径就能随身带走。 | 在访达查看配置并改相对路径 |
| **私有目录独享未共享 Skills** | `userSkillCount`（`liveSkills` 中 `source_tier === "user"` 且未被静态升级/精简处方覆盖的非 `trimmable` 技能） | `-4` | 这些技能目前只放在单个 AI Agent 的私有文件夹里，切换别的 AI Agent 时带不走。归拢到 `~/.agents/skills/` 公共目录后，多款 AI Agent 都能直接共享。 | 查看路径 / 迁移至公共目录 |

> 注：当用户在「概览」或「备份与防绑死」中将相关条目移入隔离区后，`activeRx` 与 `liveSkills` 实时刷新，`issueCount` 与 `score` 立即联动更新，保证无滞后、无两套数字。

### 8.3 一键本地安全备份包（Safe Local Backup ZIP）

1. **只读预览与一键离线打包**：
   - 预览（`preview_local_backup`）与导出（`export_local_backup`）共用后端只读规划模块 `backup::plan()`，严格限定在注册表白名单根目录内采集 `instruction`、`skill`、`mcp_config` 三类文本资产，并复用 `quarantine.rs` 的路径规范化与越界 Containment 校验；
   - 打包实现采用纯 Rust `zip` crate 或系统内置 `ditto -c -k --sequesterRsrc`，**不引入** `tauri-plugin-dialog` 或任何新系统权限（`capabilities/default.json` 保持零变更）。
2. **默认自动脱敏（防泄密硬护栏）**：
   - 所有待写入压缩包的配置文件与脚本均须经过 `scanner/parsers.rs` 的 `scan_text_for_secrets` 扫描；
   - 命中疑似明文密钥时，默认在备份副本中自动替换为 `<REDACTED:KEY_NAME>` 占位符（原文件只读不改），累加 `redacted_secret_count` 并写入 `manifest.json` 的 `redacted_paths` 列表，方便用户在恢复到新机器后按清单逐项补填；若命中不可安全脱敏的高危文件，则自动剔除并记入 `excluded`（原因 `secret_risk`）；
   - 失效软链（`broken_symlink`）、不可读/超限文件（`unreadable`）、越界路径（`outside_allowlist`）同样记入 `excluded`，在 UI 透明告知不黑盒静默丢弃。
3. **固定安全落盘路径与透明校验清单**：
   - 后端固定输出至 `~/Downloads/AgentSense-Backup-YYYYMMDD-HHMMSS.zip`（同秒重名自动追加 `-2`；若 `~/Downloads` 不存在或不可写，则安全回退至 `app_data_dir()/backups/`）；
   - 采用同目录 `.tmp-...` 临时文件写入完成后 `fs::rename` 原子落盘，绝不接受前端传入目标路径（从根源阻断任意文件写入风险）；
   - ZIP 根目录强制包含 `manifest.json`（含 `schema_version: "0.3-backup-1"`、`created_at`、`app_version`、`files: [{ archive_path, bytes, sha256 }]`、`redacted_paths`，严禁写入任何密钥值）。
4. **导出后一键定位**：
   - 导出成功后弹出清晰反馈，直接复用现有 `reveal_in_finder(result.archive_path)` 命令（底层调用 `open -R`）在 macOS 访达中高亮选中刚生成的压缩包。

### 8.4 Contract-First 与 SSOT 约束

#### 最小契约增量（`contracts/tauri-commands.yaml`）
v0.3 仅新增 **4 个类型**与 **2 个无参命令**（Events 零新增，Tauri 权限零新增）：

- **Types（+4）**：
  - `BackupAssetItem`：`id: string`、`kind: "instruction" | "skill" | "mcp_config"`、`agent_id: string`、`display_name: string`、`source_path: string`、`archive_path: string`、`bytes: number`、`estimated_tokens: number`、`redacted: boolean`
  - `BackupExcludedItem`：`source_path: string`、`agent_id: string`、`reason: "secret_risk" | "broken_symlink" | "unreadable" | "outside_allowlist"`
  - `BackupPreview`：`generated_at: string`、`archive_name: string`、`target_dir: string`、`suggested_path: string`、`agent_count: number`、`asset_count: number`、`file_count: number`、`total_bytes: number`、`redacted_secret_count: number`、`assets: BackupAssetItem[]`、`excluded: BackupExcludedItem[]`
  - `BackupExportResult`：`archive_name: string`、`archive_path: string`、`asset_count: number`、`file_count: number`、`bytes: number`、`sha256: string`、`redacted_secret_count: number`、`exported_at: string`
- **Commands（+2）**：
  - `preview_local_backup()` → `BackupPreview`（只读盘点可备份资产、预计体积与将被自动抹除的密钥数）
  - `export_local_backup()` → `BackupExportResult`（执行脱敏打包、生成 SHA-256 `manifest.json` 并原子落盘）

#### 三处单一统计口径（SSOT）规则
App 初始化及每次 `⌘R` 重新扫描后同步刷新 `backupPreview`，并与 `report`、`quarantine` 一同传入 `computeCheckupMetrics` 产出 `metrics.portability`（无 `backupPreview` 时自动回退为扫描文本估算值，有 `backupPreview` 时以权威打包预览为准）：
1. **概览页（`Overview`）顶部「防绑死与安全备份」摘要条**：展示 `score`、`issueCount`、`archiveCount` / `archiveBytes` 与 `redactedCount`；
2. **左侧章节栏第 5 章角标 &「备份与防绑死（`Backup & Portability`）」主页面**：角标数值 = 摘要条待优化项数 = 主页面问题列表条目总和（`issueCount`）；
3. **导出 Markdown 体检简报（`buildMarkdownReport`）**：新增 `## 备份与防绑死 / Backup & Portability` 章节，直接读取 `m.portability`，严禁重新计算。

#### Phase 3 落地验收门禁
代码改动前须先走 `contracts/tauri-commands.yaml` → `npx tsx scripts/generate-from-contract.ts` → `bash scripts/check_contract.sh`；提交前须全绿通过 `bash scripts/check.sh`、`(cd app/src-tauri && cargo test)`、`pnpm build`，并完成浅/深双模及 `880px` 最小窗宽渲染截图验收与三处数字一致性核验。
