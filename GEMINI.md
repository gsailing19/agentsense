# AgentSense — 项目宪法与开发协作指引

> **Scope**: Applies ONLY inside the `AgentSense` repository (`github.com/gsailing19/agentsense`, `agentsense.net`). 若本地存在 `docs/STATUS.md` 则先阅读，再进行代码修改或构建发布。

## 一、不可违背的 6 条工程铁律
1. **先定功能 → 再定交互/UI → 最后写代码**：未经用户拍板 `docs/PRD_v2.md` 和 UI 方案前，不擅自大改 `app/src/` 或 `app/src-tauri/`。
2. **Contract-First IPC**：禁止手写跨 IPC 类型；任何 Tauri Command 变更必走 `contracts/tauri-commands.yaml` → `npx tsx scripts/generate-from-contract.ts` → `bash scripts/check_contract.sh`。
3. **单一统计口径（SSOT）**：概览、卡片、详情与状态栏数字必须源自同一聚合 Selector。
4. **UI 视觉验收门禁**：所有桌面或 `site/` 网页 UI 改动必须实际渲染并截图核查（明暗双模清晰、无遮挡、ELI5 大白话易懂）。
5. **100% 本地优先与公开仓洁净**：默认 100% 离线扫描；BYOK Key 仅存 macOS Keychain；扫描命中密钥自动脱敏；公开提交严格排除 `MEMO.md`、`MONETIZATION_MEMO.md`、`审计/`、`讨论/`、`.agents/local/` 与本机路径。
6. **客观验证**：代码改动必跑 `bash scripts/check.sh`（网站改动跑 `site/` 构建校验），长日志重定向到 `tmp/`。

## 二、开发协作与项目级 Skills
- **协作分工**：产品规划、PRD 定案（`docs/PRD_v2.md`）、IPC 契约与原生 macOS 暖调 UI 审美（清新直观、零技术黑话）需先锁定方案并严格把关；纯逻辑实现与单元测试须明确文件边界并通过 `scripts/check.sh` 客观校验后合入（若本地存在 `.agents/local/` 私有配置则一并遵循）。
- **内置 Skills（`.agents/skills/`）**：`agentsense-build-verify`（构建与公证校验）、`agentsense-ui-qa`（看板 UI 视觉与统计口径核查）。
- **按需详情（v2 差异化、目录地图与完整 CLI 命令）**：`.agents/rules/product-vision-and-commands.md`
