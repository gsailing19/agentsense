# 0006-multi-agent-collector-architecture.md

## 状态

已采纳 · 2026-05-24

## 背景

AI 生态监控系统需要从单一 agent（Claude Code）扩展到支持多个主流 agent。调研发现：SKILL.md 的基本格式（YAML frontmatter + Markdown body）在所有主流 agent 上通用，但各 agent 的配置目录、工具名称、安全模型存在差异。直接用一个 SKILL.md 文件适配所有 agent 不可行。

## 决策

采用 **Per-agent Collector + 统一中间格式** 架构。

### 核心思路

每个 agent 一个轻量采集器（30-50 行），负责从该 agent 的配置目录读取数据 → 翻译为统一格式 → 写入 `local_inventory.json`。推荐引擎和报告层只消费统一格式，完全不感知 agent 差异。

### 架构图

```
                      ┌─────────────────┐
                      │  recommend.py    │  ← 报告层，只消费统一格式
                      │  pipeline_ai     │
                      └────────┬────────┘
                               │
                      ┌────────▼────────┐
                      │ local_inventory │  ← 统一中间格式
                      │     .json       │
                      └────────┬────────┘
                               │
              ┌────────────────┼────────────────┐
              │                │                │
      ┌───────▼──────┐ ┌──────▼──────┐ ┌───────▼──────┐
      │ claude       │ │ openclaw    │ │ codebuddy    │
      │ collector    │ │ collector   │ │ collector    │
      └──────────────┘ └─────────────┘ └──────────────┘
              │                │                │
         ~/.claude/      ~/.openclaw/     .codebuddy/
```

### 统一中间格式

采集器输出的数据字段（追加到 `local_inventory.json` 的 `projects[]` 中）：

```json
{
  "project": "<agent-name>",
  "path": "<agent-config-root>",
  "agent_type": "claude | openclaw | hermes | codex | opencode | ...",
  "agent_version": "2.1.150",
  "installed_at": "<path-to-collector-discovery>",
  "skills": [
    {
      "name": "skill-name",
      "description": "...",
      "path": "/absolute/path/to/SKILL.md",
      "source": "local | github | marketplace"
    }
  ],
  "mcp_servers": [
    {
      "name": "server-name",
      "command": "npx",
      "args": ["-y", "@scope/server"],
      "env": { "KEY": "***" }
    }
  ]
}
```

### Collector 接口规范

每个 collector 是一个 Python 文件，放在 `scripts/collectors/` 目录下。必须实现以下函数：

```python
# scripts/collectors/<agent_name>.py

def detect() -> bool:
    """检测本机是否安装了该 agent。返回 True/False。"""
    pass

def get_version() -> str | None:
    """获取 agent 版本号。无法获取时返回 None。"""
    pass

def collect() -> dict:
    """
    扫描该 agent 的所有 skill 和 MCP 配置。
    返回格式同 local_inventory.json 的 projects[] 元素。
    """
    pass
```

### 实现清单

**Tier 1（本次实施）：**

| Agent | 采集器文件 | 配置目录 | Skill 路径 | MCP 配置 |
|-------|-----------|---------|-----------|---------|
| Claude Code | `claude.py` | `~/.claude/` | `.claude/skills/`, `skills/` | `.mcp.json` |
| OpenClaw | `openclaw.py` | `~/.openclaw/` | `~/.openclaw/skills/`, `.openclaw/skills/` | `openclaw.json` |
| Hermes Agent | `hermes.py` | `~/.hermes/` | `~/.hermes/skills/`, `.hermes/skills/` | `config.yaml` |
| Codex CLI | `codex.py` | `~/.codex/` | `.codex/skills/`, `.agents/skills/` | `config.toml` |
| OpenCode | `opencode.py` | `~/.config/opencode/` | `~/.config/opencode/skill/`, `~/.claude/skills/` | `opencode.json` |

**Tier 2（后续版本）：** CodeBuddy、Trae、通义灵码/Qoder CN、文心快码 Comate

**不纳入：** CodeGeeX（不支持 SKILL.md 且不支持 MCP）

### 核心优势

1. **模块化**：新增 agent 只需加一个 ~40 行的 collector 文件，核心引擎不动
2. **可贡献**：外部贡献者可以给新 agent 写 collector，不需要理解整个系统
3. **可测试**：每个 collector 可独立运行、独立调试
4. **降级优雅**：某个 agent 的 collector 出错只影响该 agent，不影响全局

### 替代方案

| 方案 | 优点 | 缺点 | 为何放弃 |
|------|------|------|---------|
| 统一 SKILL.md | 最少代码改动 | allowed-tools 字段不兼容、符号链接不可靠、agent 更新破坏兼容性 | 维护成本和静默失败风险太高 |
| MCP 封装 | 所有 MCP agent 通用 | 无自动发现机制、不支持 MCP 的 agent 无法使用 | 覆盖面不够 |
| 独立 CLI 分发 | 完全不依赖 agent 生态 | 丢掉 agent 智能上下文 | 产品体验损失太大 |

## 后果

### 正面
- 架构稳健，agent 差异隔离在 collector 层
- 扩展新 agent 成本极低
- 适合开源协作（"给你的 agent 写个 collector"是清晰的贡献指南）
- 核心推荐引擎的保护不受 agent 生态碎片化影响

### 负面
- 需要维护多个 collector 文件
- 每个 agent 版本大更新可能需要更新对应 collector
- 初期开发量比"统一 SKILL.md"方案多 1-2 天

### 注意事项
- collector 的 `detect()` 必须可靠——它决定了系统是否报告该 agent 的状态
- `get_version()` 在部分 agent 上可能失败（如未安装对应 CLI），此时返回 None
- 环境变量的值必须脱敏（`"***"`），API key 不能存入 JSON
- 如果 agent A 和 agent B 共享同一个 skill 目录（如 Comate 兼容 `.claude/skills/`），采集器应标注来源，避免在报告中重复计数

---

## 附录：如何贡献一个新 Agent 的 Collector

1. 在 `scripts/collectors/` 下新建 `<agent-name>.py`
2. 实现三个函数：`detect()` / `get_version()` / `collect()`
3. 在 `config/ai_ecosystem.yaml` 的 `targets` 中加该 agent 的监控仓库和搜索关键词
4. 运行 `python3 scripts/skill_auditor.py` 验证扫描结果
5. 提交 PR，附带该 agent 的测试输出截图

详见 [CONTRIBUTING.md](../CONTRIBUTING.md)（待创建）。
