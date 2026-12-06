# ADR 0006: Contract-Driven Interface Verification

## 背景

AgentScan 当前 15 个 Tauri 命令的类型定义散落在三处：`app/src/lib/types.ts`（前端）、
`app/src-tauri/src/lib.rs` + `feedback.rs`（后端）、`schemas/*.json`（部分有 JSON Schema）。
前后端 agent 靠 CLAUDE.md 中的"约定"保持接口一致，没有机器校验。

方法论（`claude-code-app-methodology.md`）中的"前后端协作"段落要求"先定义共享接口"，
但这只是社会契约——agent 实现时各自偏离后，合流阶段才暴露类型冲突，排查成本高。

## 决策

采用 **Contract-Driven（契约驱动）** 模式，用一份 YAML 文件定义所有 Tauri 命令签名和
跨 IPC 共享类型，代码生成器从 YAML 自动产出前后端的类型代码，check 脚本在每次变更时
校验一致性。把"约定"升级为"机器可验证的技术契约"。

### 核心原则

- **contracts/tauri-commands.yaml 是唯一真相源**——改了它两边自动跟着变
- 禁止在业务代码里手写跨 IPC 类型——所有共享类型从生成文件 import
- stop hook 自动校验契约一致性——偏离即拦截

### 新增产物

| 文件 | 角色 |
|------|------|
| `contracts/tauri-commands.yaml` | 命令签名 + 共享类型的唯一定义源 |
| `scripts/generate-from-contract.ts` | 代码生成器，输出 TS + Rust 类型文件 |
| `scripts/check_contract.sh` | 契约一致性校验（dry-run 生成 + 越界检测） |
| `app/src/lib/contract.generated.ts` | 生成产物：TS 类型 + 类型安全包装函数 |
| `app/src-tauri/src/contract.generated.rs` | 生成产物：Rust struct（Serialize/Deserialize） |

### 修改产物

| 文件 | 改动 |
|------|------|
| `scripts/check.sh` | 加 `--contract` 模式 |
| `.claude/hooks/stop_check.sh` | contracts/ 有变更时自动跑契约检查 |
| `CLAUDE.md` | 接口合约段落改为"先改 YAML → 跑生成器" |
| `.claude/agents/tauri-frontend.md` | 开始前读 contract + 生成文件 |
| `.claude/agents/tauri-backend.md` | 开始前读 contract + 生成文件 |
| `app/src/lib/types.ts` | 删除已迁移的共享类型，只保留纯前端类型 |
| `app/src-tauri/src/feedback.rs` | SubmitFeedback/FeedbackEntry 从生成文件 re-export |

### contracts YAML 结构

```yaml
types:
  SubmitFeedback:
    fields:
      - name: recommendation_id
        type: string
      - name: action
        type: string          # "liked" | "dismissed" | "installed"
      - name: github_url
        type: string?
      - name: category
        type: string?

commands:
  submit_feedback:
    params:
      - name: fb
        type: SubmitFeedback
    returns: FeedbackEntry
    events: []

events:
  "scan:progress":
    type: ScanProgressMessage
  "scan:complete":
    type: ScanDoneMessage
```

### 三个辅助概念的完整解释

**1. 代码生成器 (`generate-from-contract.ts`)**

读 YAML → 遍历 types 生成 TS interface 和 Rust struct → 遍历 commands 生成
TS 端的类型安全包装函数（替代手写 `invoke("command_name")`）→ 遍历 events
生成 TS 端的事件 payload 类型。

```
示例：YAML 中 submit_feedback 命令
  → TS: export async function submitFeedback(fb: SubmitFeedback): Promise<FeedbackEntry>
  → Rust: 不生成命令函数（签名差异大），仅生成 struct SubmitFeedback / FeedbackEntry
```

**2. 契约校验脚本 (`check_contract.sh`)**

三步校验：
1. `npx tsx generate-from-contract.ts --check` — dry-run 模式，对比生成产物和当前文件
2. YAML 语法校验 + 必填字段完整性
3. grep 检查业务代码是否绕过生成文件手写了跨 IPC 类型

**3. `--check` 模式**

生成器正常运行，但不写文件。把生成的内容和当前文件逐行 diff。有差异 = 有人改了手写
文件但没同步更新 YAML（或反过来），报错退出 1。

## 实施时机

在 UI 重构 Step 1（HTML mockup）完成后、Step 2（篮子核心交互）开始前实施。
理由：Step 2 是第一次需要新增 Tauri 命令的阶段（篮子持久化、拖拽部署），
此时契约基础设施就位，后续所有新增命令都从 YAML 出生。

## 后果

### 正面

- 前后端接口一致性从"靠自觉"变为"机器强制"
- 新增命令时，TS 包装函数自动生成，不再手写 `invoke()` 字符串匹配
- 合流时零类型冲突——两边从同一份 YAML 产出的类型，不存在分歧
- 适用于方法论中"多 agent 并行"场景——agent 知道改了 YAML 就必须跑生成器

### 负面

- 多了一套要维护的工具链（生成器 + YAML 格式定义 + 校验脚本）
- 每次改接口要多一步（改 YAML → 跑生成器）
- 当前 15 个命令的规模下略重，但基础设施一次性建造成本可接受

## 验证标准

1. `bash scripts/check_contract.sh` — 契约一致性检查通过
2. `bash scripts/check.sh --frontend-only` — tsc 零错误
3. `bash scripts/check.sh --backend-only` — cargo check 零错误
4. 模拟偏离：改 YAML → 不跑生成器 → stop hook 拦截报错
5. 模拟越界：在业务代码中手写跨 IPC 类型 → check_contract.sh 检测到
