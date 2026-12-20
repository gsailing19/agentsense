# AgentSense v2 设计规范（DESIGN v2 · 定稿）

> **状态**：Phase 2 已拍板定稿（方向 A · 暖调简报风 · 2026-12-06）
> **可交互原型**：[`docs/ui-v2/prototype.html`](./ui-v2/prototype.html)
> **说明**：本文档取代 v1 `DESIGN.md`（彻底告别底部篮子、拖拽矩阵与三层文件树），作为 Phase 3 React + Tauri 实现的唯一视觉与交互标准。

---

## 一、视觉美学定调：暖调编辑部简报（Anthropic Editorial Warmth）

AgentSense v2 打开后不像冰冷的极客监控后台，而像一份为你量身生成的**个人 AI 体检诊断简报**：
- **浅色暖亚麻纸优先 + 温润炭墨深色适配**：遵循 `<meta name="color-scheme" content="light dark">` 与 CSS `light-dark()`，偏好设置支持「跟随系统 / 暖纸浅色 / 炭墨深色」三态切换。
- **克制用色、零廉价视觉噪音**：主操作按钮使用沉稳炭墨黑 `#1A1918`（深色模式反转为暖白 `#F3EFE8`），绝不堆砌满屏紫色实心按钮；品牌陶土色 `#C85F3B` 与语义色只用于数据信号（可回收斜纹、安全红线、官方替代与健康分提升）。
- **单一统计口径（SSOT）**：左栏计数、顶部减负百分比与健康分、图 1 斜纹解剖条、Agent 账单、隔离区与导出简报全部源自同一纯函数聚合器。

---

## 二、色彩与排印 Token

### 2.1 双模色彩体系（WCAG AA ≥ 4.5:1）

| 语义 Token | 暖纸浅色 (Light) | 炭墨深色 (Dark) | 用途 |
|---|---|---|---|
| `--bg-paper` | `#FAF8F4` | `#161513` | 主简报画布底色 |
| `--bg-rail` | `#F2EFE7` | `#1E1C19` | 左侧固定章节栏（232px） |
| `--bg-card` | `#FFFFFF` | `#23211E` | 图表容器、账单卡片、弹窗 |
| `--bg-tint` | `#F6F3EB` | `#2B2824` | 内嵌图解条、次级底色 |
| `--ink-1` / `--ink-2` / `--ink-3` | `#1A1918` / `#57534C` / `#857F75` | `#F3EFE8` / `#B6AFA5` / `#8C857B` | 标题、正文与辅助元信息 |
| `--line` / `--line-strong` | `#E5E0D5` / `#D6CFC2` | `rgba(243,239,232,0.10)` / `0.18` | 1px 细腻编辑部线条 |
| `--terra` | `#C85F3B` | `#E5825E` | 品牌陶土点睛、斜纹可回收冗余、焦点环 |
| `--sage` | `#2D6A4F` | `#57C492` | 健康状态、瘦身后得分、Token 节省 |
| `--crimson` | `#B4372A` | `#F07569` | 安全红线（SEC-*） |
| `--amber` | `#A6631B` | `#E9A94E` | 官方替代升级（UPG-*） |

### 2.2 字体体系
- **正文与中文标题**：`"Source Han Sans SC", -apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", sans-serif`（所有数字开启 `tabular-nums`）。
- **品牌字标与关键得分**：`"New York", "Iowan Old Style", Georgia, serif`（赋予简报封面级辨识度）。
- **路径与 CLI 命令**：`"SF Mono", ui-monospace, Menlo, monospace`。

---

## 三、信息架构与核心页面

### 3.1 左侧章节栏（232px，窄窗 880px 下收窄至 196px）
- **顶部**：macOS 红绿灯留白 + 离线就绪状态 + **方案 C · 陶土液态玻璃 / Terracotta Liquid Glass** 图标与 `AgentSense` 字标（历史 v1 草稿曾称 Bold Eye A）。
- **四个主章节**：`体检简报`（默认首页）、`Agent 账单`、`官方升级对照`、`安全隔离区`（均带实时计数）。
- **本机已装生态**：直接平铺本机检测到的 Agent 及每轮 Token 总额，带状态色点（点击直达账单）。
- **底部栏**：BYOK AI 医生状态入口（如 `Grok 4.1 Fast · 已连接` / `纯离线模式`）+ `导出简报` + `偏好设置 ⌘,`。

### 3.2 视图一：体检简报（默认首页）
1. **简报页头**：大标题直接给出可减负比例（如 `你的多 Agent 环境可轻松减负 22.5%`）+ 2 行大白话摘要 + 右侧雕塑感健康分（`68 / 100`、`瘦身后预计 94 分`）与唯一炭墨主按钮 `重新体检`。
2. **图 1 · 每轮开场常驻上下文账单**：所有已装 Agent 横向比例堆叠条，其中**陶土色 45° 斜纹区**实时代表可立即停用回收的冗余额度；在下方执行「安全停用」后，斜纹区实时收缩消失。
3. **核心诊断与处方列表**：摒弃厚重嵌套卡片，采用编辑部 `1px` 横线分隔的三列结构（左：类型与规则号 / 中：标题 + ELI5 大白话 + 必要时的「9 宫格散装 → 官方插件」内联图解 + 原生 `<details>` 路径明细 / 右：收益数字 + 唯一主操作按钮）。

### 3.3 视图二 / 三 / 四
- **Agent 账单**：按每轮 Token 税降序排列各 Agent 堆叠条，支持展开原生平铺明细表与「大白话计算原理」折叠说明。
- **官方升级对照**：聚焦展示社区/散装旧版 vs 官方维护版的对比图解与精准升级命令。
- **安全隔离区**：直接作为左侧独立章节呈现，解释 `~/.agentsense/quarantine/` 储物箱机制，支持随时「一键还原」或「彻底移除」。

### 3.4 原生 `<dialog closedby="any">` 弹层
- **偏好设置（`⌘,`）**：`AI 医生 (BYOK)`（六大一等原生预设：`xAI Grok` / `Google Gemini` / `DeepSeek` / `OpenAI` / `Anthropic` / `本地 Ollama`，含 macOS 钥匙串提示与脱敏请求负载预览）、`外观与扫描`（三态主题）、`官方规则库`。
- **导出简报**：展示瘦身前后健康分与省下 Token 账单，一键复制 Markdown 报告。

---

## 四、v0.3 UI 增量：安全备份与防绑死

> **状态**：Phase 1 视觉与交互规范定稿（2026-12-20）
> **色板纪律**：100% 复用第二章 `app/src/styles/tokens.css` 的 Editorial Warmth 色板与既有组件类，**零新增杂色、零破坏既有 4 个视图结构**。
> **章节名称同步注**：第三章历史草稿中的四章名在 v0.2.2 现行代码（`SidebarRail.tsx`）中已收敛为 `概览 / Overview`、`Token 账单 / Token Bills`、`官方升级 / Upgrades`、`隔离区 / Quarantine`；v0.3 在其后平滑追加第 5 章。

### 4.1 左侧章节栏第 5 章节（`⌘5`）
- **位置与命名**：置于 `隔离区 / Quarantine` 下方；中文 `备份与防绑死`、英文 `Backup & Portability`，快捷键 `⌘5`（同步接入 `readInitialNav` 与 `menu:switch-view`）。
- **图标规范**：与现有 4 枚 `15×15px` 线性导航图标保持一致（`stroke="currentColor"`、`strokeWidth="1.4"`、`strokeLinecap="round"`），采用极简「盾牌与收纳归档」几何线条；未选中为 `--ink-3`，选中态（`aria-current="page"`）切换为 `--terra`。
- **实时角标（SSOT）**：右侧 `.nav-num.tabular` 显示 `metrics.portability.issueCount`（待优化项数），当所有防绑死项均已优化时显示 `0`。

### 4.2 概览页顶部「防绑死与安全备份」摘要条
为在不打断「体检简报」核心减负叙事的前提下让用户一眼看见资产是否可安全带走，在概览页 `.sheet-head` 紧下方、图 1 `.figure-box` 上方置入一条轻量级编辑部摘要条（`.portability-strip`，复用 `--bg-card` + `1px solid var(--line)` + `12px` 圆角 + `--shadow-subtle`）：
- **视觉排布**：单行水平柔性布局（窄窗 `<= 960px` 自动换行不挤压）：
  - **左侧核心信号**：可迁移健康分（New York 衬线数字 `82 / 100`，`--ink-1`）+ 简明分隔点 + 语义化待优化数（如 `4 项防绑死待优化`，高危项存在时以 `--crimson` 或 `--amber` 点睛）+ 可打包资产概况（如 `28 项资产 · 约 142 KB · 自动脱敏 2 处密码`）；
  - **右侧轻量入口**：单枚 `.btn-editorial-ghost`（圆角胶囊或 8px 轻量按钮）`备份与防绑死 ›` / `Backup & Portability ›`，点击直接切至第 5 章（`⌘5`）。
- **克制原则**：不添加额外进度条、装饰性徽章或双按钮墙，避免与下方图 1 堆叠条争夺第一视觉焦点。

### 4.3 视图五：备份与防绑死（`BackupView`）

页面结构严格延续「顶部简报页头 → 单张主行动卡片 → 编辑部 1px 分隔诊断行」的三段式阅读节奏：

#### 1. 页头（复用 `.sheet-head` + `.score-monolith`）
- **左侧主标题与大白话摘要**：
  - `<h1>` 直接以收益开头（如 `你的 AI Agent 资产可随时安全打包带走` / `Your AI Agent setup is ready for safe offline backup`），不使用前置 eyebrow 小标签；
  - `.sheet-lead`（`<= 64ch`）用两行大白话交代扫描范围：本机共检测到 `N` 款 AI Agent、可打包 `X` 项规则/技能与 MCP 配置，全程离线不上传，导出时自动抹除明文密钥。
- **右侧雕塑感分数块（`.score-monolith`）**：
  - New York 衬线 `36px` 大字展示 `metrics.portability.score`（如 `82 / 100`）与小字标注「可迁移健康分 / Portability Score」；
  - 下方 `--sage` 一行提示优化潜力（如 `解决 4 项后预计 100 分` / `100 after fixing 4 items`）。

#### 2. 一键导出安全备份包主卡片（复用 `.bill-card` 视觉语言）
全页**唯一**实心主 CTA 所在位置，严禁出现双实心按钮：
- **顶部信息与主操作行**：
  - 左侧：卡片标题「本地安全备份包 / Safe Local Backup」+ 资产构成单行摘要（`28 项配置与技能` · `6 款 AI Agent` · 约 `142 KB`，拆解展示规则文件 / Skills / MCP 配置数量）+ 拟落盘路径等宽展示（`~/Downloads/AgentSense-Backup-YYYYMMDD-HHMMSS.zip`，含 `manifest.json` 校验清单）；
  - 右侧：唯一炭墨实心胶囊按钮 `.btn-editorial`「一键导出安全备份包 / Export Safe Backup」；导出成功后在旁平滑呈现次级轻按钮 `.btn-editorial-ghost`「在访达查看 / Reveal in Finder」（直接触发 `reveal_in_finder`）。
- **脱敏护栏提示条（复用 `.callout-warm`）**：
  - 位于卡片下半区，用大白话明确安全承诺：例如「**已为您自动抹掉 2 处明文密码**（写入 `<REDACTED>` 占位并记录在清单里，原文件不会被修改）。钥匙串 API Key、`.env` 与隔离区数据库绝不会进入压缩包。」
  - 当 `redactedCount === 0` 时切换为 `--sage` 语义软底提示「未检出明文密码，所有配置均可直接安全归档」。
- **渐进式资产清单预览（复用原生 `<details class="tech-details">`）**：
  - 默认折叠，展开后展示待打包清单（资产名、所属 AI Agent、体积、是否触发自动脱敏）以及被自动排除的条目与原因（如失效软链、越界路径），不把长表格直接堆在首屏。

#### 3. 跨工具防绑死体检列表（复用 `.findings-head` + `.finding-row`）
- **分区头（`.findings-head`）**：左侧标题「跨工具防绑死建议 / Portability Checkup」+ 右侧自然文字统计「共 `4` 项待优化 · 优化后可跨工具无痛迁移」（与侧栏角标、概览摘要条保持 100% 同一数字）。
- **编辑部三列行（`.finding-row`，`82px minmax(0,1fr) auto`，1px 底线分隔）**：
  - **左列（`.kind-col`）**：仅用既有 4 语义色点 + 类型词 + 等宽分类标：
    - 明文密钥裸奔：`--crimson`（`安全脱敏` / `PORT-SEC`）；
    - 私有目录独享 / 动态未锁版本 / 写死绝对路径：`--amber`（`工具锁死` / `PORT-LOCK`、`动态版本` / `PORT-MCP`、`本机路径` / `PORT-PATH`）；
    - 失效软链：`--amber` 或 `--crimson`（`失效软链` / `PORT-LINK`）；
  - **中列（`.finding-main`）**：大白话标题 + 涉及 AI Agent 与文件数元信息 + `.finding-eli5`（`13.5px`、`--ink-2`、`max-width: 60ch`，用大白话说明是什么、为什么会绑死或泄密、怎么改最省心）+ 原生 `<details class="tech-details">` 折叠列出具体文件路径与建议替换片段；
  - **右列（`.finding-action-col`）**：顶部 `.impact-caption`（如 `扣 12 分 · 导出已自动抹除` / `扣 8 分 · 锁版本更稳`）+ 轻量操作按钮（`.btn-editorial-ghost` / `.btn-editorial-risk` 胶囊，如「查看配置」「复制建议」「移入隔离区」）。
- **无问题空态（复用 `.state-panel`）**：当 `issueCount === 0` 时展示简洁暖白空态卡片（「跨工具迁移很健康，所有技能与配置均无锁死隐患」），无大片空白。

### 4.4 Markdown 导出与窄窗（`880px`）响应式规则
- **导出简报 `<dialog>` 联动**：现有「导出报告 / Export Report」弹窗的 Markdown 预览自动追加 `## 备份与防绑死 / Backup & Portability` 章节，列出可迁移评分、待优化项数、可打包资产数与自动脱敏密钥数（严格读取 `metrics.portability`）。
- **窄窗适配（`@media (max-width: 960px)`，覆盖 macOS 最小窗宽 `880×600`）**：
  - 左侧栏收窄至 `196px`，第 5 章标签保持单行不换行、角标清晰对齐；
  - 概览页顶部 `.portability-strip` 自动转为紧凑两行排版（左指标区 + 右下/右侧轻按钮），零截断、零横向溢出；
  - 备份主卡片顶部头在窄窗下平滑折行，`.btn-editorial` 按钮保持完整宽度不挤压文字；`.finding-row` 沿用既有 `74px minmax(0,1fr)` 响应式布局，右侧操作列自动落至正文下方左对齐。
