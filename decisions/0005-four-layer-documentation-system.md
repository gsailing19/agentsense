# 0005-four-layer-documentation-system.md

## 状态

已采纳 · 2026-05-24  
**已演进 · 2026-05-27**：实际文档体系已从 4 层演进到 6 层，新增了 CLAUDE.md（SOP 操作手册层）和 DESIGN.md（产品设计层）。本 ADR 记录的是原始四层架构，完整六层体系见 CLAUDE.md「文档体系与知识库索引」章节。

## 背景

项目文档最初只有一个 MEMO.md（建设备忘录），混合了战略蓝图、决策记录、功能清单和待办事项。随着项目复杂度增长和准备 GitHub 开源，单文件无法满足不同受众的需求。

## 决策

采用四层文档体系，灵感来自 Common Changelog + ADR + DEVLOG 三种行业最佳实践的组合。

### 文件结构

```
agent/ai/
├── MEMO.md           ← 战略蓝图（定位、模块、竞品、变现、roadmap）
├── DEVLOG.md         ← 开发日志（每次改了什么，按日期倒序）
├── CHANGELOG.md      ← 版本发布记录（Added/Changed/Removed/Fixed）
└── decisions/        ← 架构决策记录 ADR（每个重大技术选择的背景和理由）
    ├── 0001-mad-algorithm.md
    ├── 0002-self-evolution-engine.md
    ├── 0003-config-driven-recommendations.md
    ├── 0004-desktop-app-form-factor.md
    └── 0005-four-layer-documentation-system.md
```

### 四层定位

| 文件 | 定位 | 受众 | 更新频率 | 类比 |
|------|------|------|---------|------|
| MEMO.md | 战略蓝图 | 所有人 | 方向变化时 | 公司战略白皮书 |
| DEVLOG.md | 开发日志 | 开发者/协作者 | 每次开发会话 | git log 人类翻译版 |
| decisions/*.md | 架构决策 | 技术决策者 | 每个重大决策 | 董事会纪要 |
| CHANGELOG.md | 发布记录 | 用户 | 每个 release | App Store 更新说明 |

### 参考标准
- **Common Changelog**：版本号 - ISO 日期、Added/Changed/Removed/Fixed 分组、人类可读
- **ADR (Architecture Decision Records)**：标题、状态、背景、决策、替代方案、后果
- **DEVLOG**：日期倒序、分类标签、风险等级

## 后果

### 正面
- 不同受众找到各自需要的信息
- 符合开源社区最佳实践，专业感强
- 决策可追溯、维护历史清晰

### 负面
- 四个文件需要同步维护（但各自独立更新，实际不冲突）
- 新贡献者需要理解这套体系的约定

### 注意事项
- 多个本地项目（含 `ai`）的旧 CLAUDE.md 曾引用此文档体系（现已由 Antigravity `AGENTS.md` + `docs/STATUS.md` 取代，保留作历史归档）
- 讨论后自动更新相关文件（不需要人工指定更新哪个）
