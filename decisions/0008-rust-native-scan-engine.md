# ADR 0008: Rust-Native 扫描引擎，移除 Python 依赖

## 背景

AgentSense 当前使用 Python sidecar（`scripts/skill_auditor.py` + 19 个 collector 模块）
执行 agent 扫描。Python 进程通过 stdout JSON-lines 协议与 Tauri Rust 后端通信。

该架构带来四个问题：

1. **用户门槛**：用户必须安装 Python 3，否则扫描失败。这是用户反馈中最高频的问题
2. **类型不安全**：Python dict 在运行时才暴露字段缺失/拼写错误，导致前端白屏（`agent.projects` 为 null）
3. **进程管理复杂度**：`python.rs`（489 行）专门做 Python 发现、sidecar 启动、stdout 轮询、超时处理
4. **调试成本**：跨进程（Rust → Python → stdout → 解析 JSON-lines）错误链长，排查困难

2026-06-01 调研了三条替代路线：

| 路线 | 结论 |
|------|------|
| Rust 原生 | 最优。已经在用，零新增语言，类型安全，无 IPC 开销 |
| Go sidecar | 可行备选。交叉编译好，但仍有 sidecar IPC 和类型同步问题 |
| TypeScript/Deno | 二进制太大（~78MB），不适合 sidecar 模式 |

同时确认：推荐引擎（`recommend.py` 及配套模块，4,635 行）也**不使用任何第三方 Python 库**，
全部为标准库。这意味着未来在推荐算法稳定后，同样可以迁到 Rust。

## 决策

**扫描层（agent 检测 + skill/MCP 采集）全部用 Rust 重写，移除 Python 依赖。**

推荐引擎暂保留 Python sidecar 模式，待算法稳定后再迁。

### 核心原则

- 所有 collector 实现 Rust `Collector` trait，返回强类型 struct
- 扫描过程直接调用 Tauri `app.emit()` 推送进度，不再需要 JSON-lines 协议
- `scan` Tauri command 走纯 Rust，`run_recommend` 保留 Python sidecar
- 删除 `python.rs` 中扫描相关逻辑、`scan_parser.rs`、Python collector 目录

### 代码量变化

| | 删除 | 新增 | 净变化 |
|---|------|------|--------|
| Python | 3,374 行 | 0 | -3,374 |
| Rust glue (python.rs, scan_parser.rs) | 544 行 | 0 | -544 |
| Rust 新模块 (collectors + scanner) | 0 | ~3,100 行 | +3,100 |
| **合计** | **3,918 行** | **~3,100 行** | **-818 行** |

### 实施策略

分两期：

- **第一期（本次）**：扫描层迁 Rust
- **第二期（推荐算法稳定后）**：推荐引擎迁 Rust，彻底移除 Python

## 影响

- ✅ 用户不再需要安装 Python 即可扫描
- ✅ 类型安全——collector 返回 struct，字段拼写错误编译器拦截
- ✅ 单一进程——无 sidecar 管理、无 stdout 轮询、无 JSON-lines 解析
- ✅ 增量编译 8-30 秒，不比"Python 跑起来等崩→查日志"慢
- ⚠️ 推荐引擎仍依赖 Python，但它是可选的（不跑推荐也能看到扫描结果）

## 拒绝的替代方案

- **Go sidecar**：仍需 sidecar IPC 开销，且引入第二门后端语言增加维护负担
- **Swift 原生**：锁定 macOS，放弃跨平台
- **嵌入式脚本（Rhai/Lua）**：生态太弱，YAML 解析需要 Rust 暴露函数，得不偿失
- **一次性全迁（含推荐引擎）**：推荐算法仍在快速迭代，现在迁会导致频繁重编译
