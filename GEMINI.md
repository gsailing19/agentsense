# GEMINI.md — Antigravity 工作区指引 (`AgentSense`)

> 项目定位、v2 愿景、目录地图与工程铁律统一以根目录 [AGENTS.md](AGENTS.md) 为单一事实真源（SSOT）；本文件仅定义 **Antigravity APP** 专属的能力路由、项目级 Skills 与多模型分工协作协议。

---

## 一、项目级 Skills（`.agents/skills/` 按需渐进加载）

| Skill | 路径 | 适用场景 |
|---|---|---|
| `agentsense-build-verify` | `.agents/skills/agentsense-build-verify/SKILL.md` | Contract 生成与一致性检查、`scripts/check.sh`、`cargo test`、Tauri 本地构建与签名公证预检 |
| `agentsense-ui-qa` | `.agents/skills/agentsense-ui-qa/SKILL.md` | AgentSense v2 清新/ELI5 看板 UI 的实际渲染截图核查、统计口径一致性与布局缺陷排查 |
| `dsh-flash-worker` | `.agents/skills/dsh-flash-worker/SKILL.md` | 由 Antigravity（架构/审查）交互式指挥本机 DeepSeek Harness + `deepseek-v4.1-flash` 执行低歧义机械编码/测试/样板活 |

---

## 二、Antigravity 能力与模型分工路由

| 工作类型 | 推荐执行路径 | 说明 |
|---|---|---|
| **产品规划、红海功能取舍、PRD 定案、架构设计** | **Antigravity 主脑（高推理模型）直接主导** | 结合 `ask_question` 做聚焦决策访谈，落盘 `docs/PRD_v2.md` 与 `decisions/` ADR |
| **竞品与开源生态调研** | **GitHub 优先**（`gh search repos`）+ `search_web`；大范围并行调研委派 `research` 子代理 | 先核查 GitHub 高星方案，明确「直接借鉴 / 做减法 / 差异化补位」 |
| **UI/UX 视觉设计与前端交互原型** | **Antigravity 主脑直接主导**，调用全局技能 `gemini-frontend-design`、`modern-web-guidance`、`eli5` | 追求**清新、直观、零黑话**的原生 macOS 质感，不委托低智模型自由发挥 UI 审美 |
| **UI 视觉验收与真实交互点击** | 激活 `agentsense-ui-qa` + `browser` 子代理 / 截图 `read_file` 目视检查 | 逐屏核验无遮挡、无空白浪费、全屏计数一致、暗/亮模式可读 |
| **低歧义批量/机械编码、单测补齐、脚手架搬运** | 可按需激活 `dsh-flash-worker`，调用本机 `dsh --profile headless`（`deepseek-v4.1-flash`）交互式执行 | **严格执行「主脑派清晰任务单 → DSH 执行/提问 → 主脑审 `git diff` 并用 `--session-id` 追问或纠偏 → 跑 `check.sh` 验收」** |

---

## 三、上下文与安全边界

- **大日志隔离**：`cargo build`、`cargo test`、`pnpm tauri build` 等长日志输出重定向到 `tmp/`（已 `.gitignore`），只读取失败切片。
- **阶段切换零漂移**：每完成一个大阶段（Phase 1 定案 / Phase 2 UI 验收 / Phase 3 核心交付），先更新 `docs/PRD_v2.md` 与 `DEVLOG.md`，再视上下文健康度决定继续或交接新会话。
- **公开仓库洁净度**：对外推向 `github.com/gsailing19/agentsense` 前，务必核查 `.gitignore` 与 `git status`，确保不夹带本机路径、私人策略备忘、机器专属覆盖层（`.agents/local/`）或任何凭据。
