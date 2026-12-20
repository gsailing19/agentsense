# 开发日志 (DEVLOG)

> AgentSense 的开发活动日志，按日期倒序记录。每次对代码、配置、文档的实质改动记一条。

## [2026-12-20] v0.3.0 — Local Redacted Backup, Cross-Agent Portability & Unified AI Agent Terminology

- **版本升级与后端收口**：将 `Cargo.toml`、`tauri.conf.json`、`package.json`、`AboutDialog.tsx` 统一升至 `0.3.0`（`Cargo.lock` 由 `cargo check`/`cargo test` 同步根包版本，不动第三方依赖）；`byok.rs` User-Agent 改为 `concat!("AgentSense/", env!("CARGO_PKG_VERSION"))`，中文 BYOK 诊断提示词统一为「本地多 AI Agent 配置诊断顾问」，实时应用代码中不再出现「助手」字样。
- **备份与防绑死体验打磨**：`BackupView.tsx` 新增 `hasReport` / `scanning` / `scanProgress` / `scanError` / `onRunCheckup` 属性，补充暖调空态卡片（`开始扫描` / `Run Checkup`）、扫描进度卡片、`role="alert"` 重试按钮及导出中禁用护栏；页头与分类拆解统一读取同一份 `backupPreview` 快照，杜绝数字分叉。`App.tsx` 在首次自动扫描完成后刷新备份预览，在隔离/还原/彻底移除后同步刷新预览并清空旧导出结果，在重新扫描及切换章节时清除导出错误；全局 `⌘1`–`⌘5`/`⌘R` 快捷键在任意模态弹窗打开时自动让行。
- **文案与预览数据一致性**：概览摘要条中文按钮统一为「备份与防绑死 ›」；侧栏导航项补齐 `title` 悬浮提示，底部按钮改为「导出报告 / Export Report」；`metrics.ts` 防绑死体检剔除已被静态升级/精简处方覆盖的可精简技能，`ipc.ts` 的 `?demo=1` 演示数据同步为 4 个 AI Agent、17 项可备份资产、1 处自动脱敏密钥、3 条高信号防绑死建议（可迁移健康分 78）并支持可选 `?exported=1` 预览态。
- **官网展示、`/privacy/` 与 SEO/GEO**：升级 `site/index.html` 的 v0.3 元描述、JSON-LD `SoftwareApplication`（`softwareVersion: 0.3.0` + 5 条 `featureList`）、四标签截图画廊（概览 / Token 账单 / 备份与防绑死 / BYOK 与隐私，明暗双模与移动端 2×2 网格）与六卡隐私网格，移除过期体积表述；新增双语 `site/privacy/index.html`（与首页共享 `agentsense-lang` 语言偏好、完整 OG/Twitter、Pareto Arc `#org` + `#founder` + `WebPage` + `BreadcrumbList` JSON-LD，含本地脱敏备份导出说明）；`scripts/build_mcp_observatory.py` 与 `scripts/sync_site_seo.py` 纳入 `/privacy/`（总计 53 个规范页 = 3 个核心页 + 50 个详情页），基准文档页脚补齐 Privacy 链接并重新生成 `llms.txt`、Atom 与分片 Sitemap；同步更新 `test_site_seo.py` 与 `test_mcp_observatory.py` 断言。
- **公开文档与规格整理**：`README.md` / `README_zh.md` 增补「一键脱敏安全备份与跨 AI Agent 防绑死体检」特性、备份与防绑死截图、5 章节 SSOT 口径、离线脱敏备份安全承诺与目录树；`CHANGELOG.md` 新增 `0.3.0` 条目；`docs/PRD_v2.md` 与 `docs/DESIGN_v2.md` 更新历史 Bold Eye A 说明并标注当前方案 C · 陶土液态玻璃（Terracotta Liquid Glass），统一「在访达查看」表述；`.agents/rules/product-vision-and-commands.md` 目录地图补齐 `BackupView.tsx`、`backup.rs` 与 `site/` SEO/基准脚本；`.gitignore` 排除本地 `docs/STATUS.md` 与 `.wrangler/`。
- **验证**：`bash scripts/check.sh` 退出 0（TypeScript、`cargo check` 与 `check_contract.sh` 全绿）；`(cd app/src-tauri && cargo test)` 退出 0（76 passed, 0 failed, 1 ignored）；`(cd app && pnpm build)` 退出 0；`python3 -W error -m unittest scripts/test_site_seo.py scripts/test_mcp_observatory.py -v` 退出 0（9 tests OK）；`python3 -W error scripts/sync_site_seo.py --sync --audit` 0 violations；`python3 -W error scripts/build_mcp_observatory.py --check` 通过。

## [2026-12-06] v0.2.2 — Design Skill 品牌图标全面升级（方案 C · 陶土液态玻璃）

- **品牌视觉统一落地**：经 `design` 技能三方向视觉探索（曜石精工透镜 / 暖陶减法切面 / 陶土液态玻璃）与 4 场景实景对比板拍板定稿 **方案 C · 陶土液态玻璃（Terracotta Liquid Glass）**，彻底替换 v1 遗留紫蓝扁平图标。
- **全平台双轨图标生产交付**：
  - 按 Apple macOS HIG 82.4% Dock 画布规范生成 `app/src-tauri/icons/icon.icns`（`logo/icns/icon.icns`），同步生成多尺寸 `icon.ico`、Tauri PNG、Web `favicon-32.png` / `apple-touch-icon.png` / `icon-192.png` / `icon-512.png` 与 1 KB 轻量化矢量兜底 [logo.svg](logo.svg) / [site/favicon.svg](site/favicon.svg)。
  - 直接从方案 C 玻璃主体色道提取像素级一致的 44×44 单色透明剪影 [app/src-tauri/icons/tray-icon.png](app/src-tauri/icons/tray-icon.png)，配置至 `tauri.conf.json` `trayIcon`（`iconAsTemplate: true`），修复菜单栏托盘图标实心方块问题。
- **全触点同步与发版**：更新 [SidebarRail.tsx](app/src/components/SidebarRail.tsx)、[AboutDialog.tsx](app/src/components/AboutDialog.tsx)（同步 `0.2.2`）、[app/index.html](app/index.html)、中英文 README、[images/social-preview.png](images/social-preview.png) 及 [site/index.html](site/index.html)；重新部署 `agentsense.net`（Cloudflare Pages），推送 `v0.2.2` tag 触发 GitHub Actions 全自动构建公证版 Universal DMG。

## [2026-12-06] v0.2.1 全自动 CI 通用二进制公证发版、`agentsense.net` 官网上线与对外发布素材齐备

- **GitHub Actions `v0.2.1` 云端首跑全绿（Run `47647967547`）**：补齐根 `pnpm install --frozen-lockfile`、`check_contract.sh` 非交互 `npx --yes tsx`、`sign-and-notarize.sh` 防 SIGPIPE 校验及 `latest.json` 三架构（`darwin-universal` / `darwin-aarch64` / `darwin-x86_64`）映射；推 `v0.2.1` tag 后 15m45s 一次性跑通全量质量门禁、68 项单测、Apple Developer ID Universal（Apple Silicon + Intel）签名、Apple 公证、装订票据与 `codesign` / `stapler` / `spctl` 验真，自动发布 5 件套产物（`AgentSense_v0.2.1_universal.dmg` 13.3 MB、`AgentSense.app.tar.gz` + `.sig`、`latest.json`、`SHA256SUMS.txt`）。
- **中英文 README 与更新日志同步公证信息**：更新 [README.md](README.md)、[README_zh.md](README_zh.md)（新增 `Apple Notarized` / `Apple 已公证` 徽章并移除旧 ad-hoc 右键打开提示）与 [CHANGELOG.md](CHANGELOG.md)（`0.2.1`）。
- **`agentsense.net` 官网落地页与 Social Preview 上线**：新增零依赖双语暖调编辑部落地页 [site/index.html](site/index.html)（含 `light-dark()` 浅深双模、实时可交互 Token 减负演示条、10 Agent 清单、12 条规则与隐私架构，经桌面 1440px 与移动端 390px 实渲截图验收零溢出），通过 Cloudflare Pages 发布并绑定自定义域名 `agentsense.net` 与 `www.agentsense.net`（完整保留原 Email Routing MX/TXT 记录）；新增 1280×640 暖调编辑部封面 [images/social-preview.png](images/social-preview.png)（左右 SSOT 口径对齐 `18.7%`）。

## [2026-12-06] Apple Developer ID 签名、macOS 公证闭环与 v0.2.0 正式公证版替换发布

- **Developer ID 证书与云端防丢失备份**：在 Team `75MYQUUV4H` 下通过 CSR 签发 `Developer ID Application` 证书（G2 Sub-CA，ID `67N8XQU799`，有效期至 `2028-01-05`），导出含 Apple Developer ID G2 中间证书链的 macOS 兼容 PKCS#12 导入本机钥匙串，并将加密 `.p12`、`.cer`、`.csr` 备份至私有 Google Drive（仅本人 `owner` 权限，密码隔离保管）。
- **签名与公证工程化升级**：
  - [app/src-tauri/tauri.conf.json](app/src-tauri/tauri.conf.json)：将 `bundle.macOS.signingIdentity` 由硬编码 `"-"` 改为 `null`，自动响应 `APPLE_SIGNING_IDENTITY` 真证书签名；[scripts/build-app.sh](scripts/build-app.sh) 在未设置该变量时自动以 `--config` 降级回 ad-hoc `"-"`，保持开源贡献者零配置本地构建体验。
  - [scripts/sign-and-notarize.sh](scripts/sign-and-notarize.sh)：升级支持 App Store Connect API Key（`.p8` + `APPLE_API_KEY` + `APPLE_API_ISSUER`）优先公证，保留传统 Apple ID 降级，新增 `status: Accepted` 强校验、重复公证跳过检测与 `codesign` / `stapler` / `spctl` 全项验真。
  - [scripts/verify-app-bundle.sh](scripts/verify-app-bundle.sh)：修正 Mach-O 内嵌 entitlements 校验，新增 `codesign --verify --deep --strict` 与可选 `--require-notarized` 严格门禁。
  - [.github/workflows/release.yml](.github/workflows/release.yml)：接入 `APPLE_API_KEY_P8` / `APPLE_API_KEY` / `APPLE_API_ISSUER` 全自动公证与装订流水线、`SHA256SUMS.txt` 生成及 `if: always()` 临时凭据清理。
- **v0.2.0 公证验真、自动更新密钥轮换与发布替换**：轮换 Tauri 自动更新密钥对并更新 [app/src-tauri/tauri.conf.json](app/src-tauri/tauri.conf.json) `plugins.updater.pubkey`（加密私钥与公钥备份至私有 Google Drive，`.p12` 密码与自动更新私钥密码双双写入本机 macOS `login.keychain-db`）；全链路签出并公证 `AgentSense.app`（Notarization ID `417eb714-f218-443b-9d34-0d30e0d86d2c`）、`AgentSense.app.tar.gz.sig` 与 `AgentSense_0.2.0_aarch64.dmg`（`6.7 MB`，Notarization ID `98788075-a604-491e-80c4-7d521e75ef54`，SHA-256 `40ae4865e62e7b3b0a58c34da6b7f7ccb3e0438fc2cd2c2437c0b713ed7c39a8`），均通过 `codesign --verify --deep --strict`、`xcrun stapler validate` 与 `spctl --assess -vv`（`source=Notarized Developer ID`）；已替换上传至 GitHub `v0.2.0` Release，且 9/9 项签名/公证/自动更新 Secrets 全部写入 `gsailing19/agentsense`。

## [2026-12-06] 应用内全链路中英双语（English / 中文 / 跟随系统）、英文 Retina 截图与 v0.2.0 重打验收

- **Contract-First 契约与双语基础设施**：更新 [contracts/tauri-commands.yaml](contracts/tauri-commands.yaml)（`CheckupReport.locale?: string`、`run_checkup` / `test_byok_connection` / `preview_byok_payload` / `run_byok_diagnosis` 新增可选 `locale?: string`、新增 `sync_native_menu(locale: string)`），重新生成 TS/Rust 绑定并通过 `check_contract.sh`；新增 [app/src-tauri/src/i18n.rs](app/src-tauri/src/i18n.rs)（支持显式参数 → SQLite `app_config["locale"]` → macOS `AppleLanguages` / 环境变量自动解析，中文环境用 `zh`，其余默认 `en`）。
- **Rust 后端全链路真双语**：
  - [data/curated-upgrades.json](data/curated-upgrades.json)：向后兼容补齐 7 组官方升级条目的 `official_name_en`、`reason_eli5_en` 与 `install_commands_en`。
  - [app/src-tauri/src/auditor.rs](app/src-tauri/src/auditor.rs) & [app/src-tauri/src/scanner/mod.rs](app/src-tauri/src/scanner/mod.rs)：12 条静态规则标题、ELI5、按钮、技术详情、`status_note`、扫描进度及 `shared_agents` 名称全量按 locale 生成；完整保留 SSOT 计数恒等式、`UPG-02` 同助手作用域与 `SEC-02/04` 官方插件保护。
  - [app/src-tauri/src/byok.rs](app/src-tauri/src/byok.rs)：按 locale 分发中/英文 BYOK system prompt、脱敏占位符、HTTP 报错与复诊建议文案，继续保持本地路径脱敏与钥匙串密钥零泄露。
  - [app/src-tauri/src/lib.rs](app/src-tauri/src/lib.rs)：启动及切换语言时动态重建 macOS 原生菜单栏与系统托盘菜单。
- **前端零依赖 `LocaleContext` 与全视图覆盖**：新增 [app/src/contexts/LocaleContext.tsx](app/src/contexts/LocaleContext.tsx)（支持 `system / en / zh`、SQLite `app_config` 持久化、`?lang=en|zh` 预览覆盖），并在「设置 → 通用 / General」提供即时切换；全量双语化 `App.tsx`、全部 `components/*.tsx`、`providers.ts`、`metrics.ts`（含中英文 Markdown 导出报告）与 `ipc.ts`（含 `?demo=1` 英文预览数据），切换语种时自动刷新体检结果消除混合语言缓存。
- **英文 2× Retina 截图与打包实机验收**：补拍 4 张 2200×1500 英文截图更新 [README.md](README.md)（[README_zh.md](README_zh.md) 继续保留中文截图）并逐张目视核验零截断/零错位；`bash scripts/check.sh` 退出 0；`cargo test` **68 passed, 0 failed, 1 ignored**（新增 12 规则英文零中文泄露/SSOT、扫描器英文路径与 BYOK 英文 prompt/响应单测）；`bash scripts/build-app.sh` 产出 **14 MB** `AgentSense.app` 与 **6.6 MB** `AgentSense_0.2.0_aarch64.dmg`；实机启动打包后的 `AgentSense.app` 通过 `cua-driver` 验证「跟随系统 (zh) ↔ English ↔ System」热切换，确认原生菜单栏、6-Agent 实时扫描报告与 SQLite `app_config["locale"]` 同步生效。

## [2026-12-06] Phase 4 完成 — 开源仓库瘦身、双语 v2 文档/截图与纯 Rust macOS 发布包验证

- **开源卫生清理与零泄露审计**：取消追踪 `MEMO.md`、`SUMMARY.md` 及 `.claude/`（均保留本地原件未删），彻底清理 v1 遗留（`requirements.txt`、`schemas/`、`SKILL.md`、`DESIGN.md`、`mockups/`、`plans/`、`logo/logo设计/`、`logo_generator/`、`scripts/validate_schemas.py`、旧版 `images/` 草图及 v1 `docs/` 过程稿）；更新 [.gitignore](.gitignore) 与 [AGENTS.md](AGENTS.md) 目录地图；清除全部硬编码本机路径并将 Rust 测试中的模拟 Key 改为 `concat!` 拼接防 Secret Scanner 误报（全仓隐私/密钥扫描 `0` 命中）。
- **CI/CD 与构建脚本升级纯 Rust v2**：更新 [.github/workflows/release.yml](.github/workflows/release.yml)（移除 `pyinstaller` / `build-sidecar.sh`，新增 `scripts/check.sh`、`cargo test` 与 `verify-app-bundle.sh`）、[scripts/check-env.sh](scripts/check-env.sh)（移除 Python/PyInstaller 强依赖）与 [scripts/build-app.sh](scripts/build-app.sh)（未设置 `TAURI_SIGNING_PRIVATE_KEY` 时自动关闭 updater 签名构建，确保开源贡献者零配置本地打出 `.app` / `.dmg`）。
- **双语文档与匿名化 Retina 截图**：重写 [README.md](README.md)、[README_zh.md](README_zh.md) 与 [CHANGELOG.md](CHANGELOG.md)（v0.2.0），在匿名化 `?demo=1` 预览模式下采集并目视验收 4 张 2x Retina 截图（`images/screenshot-overview-light.png` / `dark.png` / `bills.png` / `preferences.png`，含 Antigravity、Claude Code、Codex、Grok Build，零个人隐私数据）。
- **纯 Rust macOS 发布包实测**：`bash scripts/build-app.sh` 退出 0，产出 **14 MB** `AgentSense.app` 与 **6.6 MB** `AgentSense_0.2.0_aarch64.dmg`（较 v1 `27.6 MB` 缩小 76%，零 Python sidecar，内置 `data/curated-upgrades.json` 与 Hardened Runtime）；实机启动打包后的 `AgentSense.app` 截图核验，Overlay 交通灯、深色外观、实时 6-Agent 扫描与全屏 SSOT 指标渲染正常。

## [2026-12-06] macOS 原生桌面端真机实测、核心规则防误杀修复与 Apple × Google 文案视觉精修

- **全屏去 AI 味与 Apple HIG / Google Clarity 精修**：全仓清理 `"大白话："` 前缀、营销/自我表扬文案与多余标签气泡（`auditor.rs`、`byok.rs` 及全套前端组件与 Toast）；柱状图采用两列财务级右对齐、侧边栏与窄窗 (`880×600`) 防贴脸/防截断、隔离区路径缩写为 `~/`、Markdown 报告时间本地化。
- **macOS 原生真机闭环测试（`pnpm tauri dev` + `cua-driver`）**：在真实 6-Agent 宿主机上完成全栈实机验证——原生 Overlay 标题栏交通灯留白、原生菜单与 `⌘1..4` 快捷键、410 ms 真实本地扫描、临时测试技能字节级无损「移入隔离区 → Toast 提示 → 还原」往返、macOS Keychain 存取与清除（验证 `agentsense.db` 明文泄露数 = `0`）以及浅/深/自动外观切换。
- **真机实测揪出并根治 4 项高价值缺陷**：
  1. **`UPG-02` 跨助手误停用保护**（[app/src-tauri/src/auditor.rs](app/src-tauri/src/auditor.rs)）：改为严格按同助手 (`agent_id`) 匹配已装插件，防止 A 助手（如 Antigravity）已装 Cloudflare 插件却误导用户停用 B 助手（Claude Code / Codex）的散装技能；未装插件的助手正确流向 `UPG-01` 官方升级引导，并补齐 [data/curated-upgrades.json](data/curated-upgrades.json) 中 Cloudflare 官方技能映射，同时在 `RED-01/02` 与 `TOK-02` 跳过已被 `UPG-01` 覆盖的旧副本以消除刷屏噪音。
  2. **`SEC-02`/`SEC-04` 官方插件隔离保护**（[app/src-tauri/src/auditor.rs](app/src-tauri/src/auditor.rs)）：`Plugin` / `Builtin` 官方托管技能不再生成高风险 `quarantine` 动作或计入可精简 Token，降级为只读 `打开位置` 提示，避免破坏宿主插件包目录。
  3. **BYOK 元数据内嵌路径脱敏**（[app/src-tauri/src/byok.rs](app/src-tauri/src/byok.rs)）：自动将技能 `description` 正文中用户手写的本机用户主目录路径、`/home/<name>/...`、`C:\Users\<name>\...` 脱敏为 `~/...`，并收紧单条描述至 100 字符；实机预览 grep 验证零本机路径与零密钥残留。
  4. **内置规则表状态修正**（[app/src-tauri/src/lib.rs](app/src-tauri/src/lib.rs)）：移除首次启动向 `app_data_dir` 冗余拷贝内置 `curated-upgrades.json` 的旧逻辑，仅在真正联网同步并写入 `curated_rules_updated_at` 后标为 `cached_remote`，避免内置版误显「已更新」及覆盖后续升级内置规则。
- **最终客观验证**：`bash scripts/check.sh` 退出 0；`cargo test` **64 passed, 0 failed, 1 ignored**（新增跨助手 `UPG-02` 隔离保护、官方插件 `SEC-02` 保护与 BYOK 内嵌路径脱敏单测）；`real_host_readonly_smoke` 通过（399 ms、6 Agent、28 条处方、3,715 可省 tok、SSOT 恒等式 100% 成立）；`pnpm build` 通过。

## [2026-12-06] Phase 3 完成 — 纯 Rust 后端、可逆隔离区、Keychain BYOK 与方向 A 暖调简报前端全栈落地

- **Contract-First v2 重构与 ADR 0008 清债**：重写 [contracts/tauri-commands.yaml](contracts/tauri-commands.yaml)（19 强类型 struct / 19 命令 / 7 事件），生成 Rust/TS 绑定；彻底移除 `python.rs`、`basket.rs`、`feedback.rs`、12 个旧外部采集器、16 MB Python sidecar 二进制及 15 个遗留 Python 推荐/舆情脚本，版本号升至 `0.2.0`。
- **纯 Rust 声明式扫描与 12 条静态体检规则**：新增 [app/src-tauri/src/collectors/registry.rs](app/src-tauri/src/collectors/registry.rs)（8 大主流 Agent + 通用 `.agents` + DSH 声明式注册表，防 Antigravity / Gemini CLI 路径碰撞）、[app/src-tauri/src/scanner/parsers.rs](app/src-tauri/src/scanner/parsers.rs)（零依赖 SHA-256、中英混合 Token 估算、三格式 MCP 解析、严格脱敏 `xxxx***`）与 [app/src-tauri/src/auditor.rs](app/src-tauri/src/auditor.rs)（`SEC-01..04` / `UPG-01..02` / `RED-01..02` / `TOK-01..02` / `HLT-01..02`、大白话 ELI5、单一归属防重复计费与平滑整数健康分曲线）；本机实测 458 ms 扫出 6 个真实 Agent（21,094 tok / 轮、31 条处方、SSOT 恒等式 100% 成立）。
- **可逆隔离区、macOS Keychain 与统一 BYOK 医生**：新增 [app/src-tauri/src/quarantine.rs](app/src-tauri/src/quarantine.rs)（`~/.agentsense/quarantine/` 符号链接安全迁移、原子 `manifest.json`、原位防覆盖与路径越狱拦截）、[app/src-tauri/src/keychain.rs](app/src-tauri/src/keychain.rs)（进程内 `security-framework` 原生钥匙串存储，零命令行参数与明文 SQLite 暴露）、[app/src-tauri/src/byok.rs](app/src-tauri/src/byok.rs)（六大一等原生厂商 OpenAI 兼容 + Anthropic Messages 协议、本地 Ollama 绕过代理、脱敏元数据共享生成器与防插件误隔离解析器），并接入 `refresh_curated_rules` 远端 Schema 校验增量更新。
- **方向 A 暖调简报 React 前端与双轮视觉 QA**：按 [docs/DESIGN_v2.md](docs/DESIGN_v2.md) 与 [docs/ui-v2/prototype.html](docs/ui-v2/prototype.html) 重建全套四章节界面与纯函数 SSOT 聚合器（[app/src/lib/metrics.ts](app/src/lib/metrics.ts)），采用原生 `<dialog closedby="any">`（含 WKWebView 降级）、`<meta name="color-scheme">` + `light-dark()` 与 `<details>` 平滑展开。浏览器双轮实渲验收（1100×750 浅/深色、880×650 窄窗、隔离/撤回实时联动与弹窗）全部通过，零控制台报错。
- **客观验证**：`bash scripts/check.sh` 退出 0（`tsc --noEmit`、`cargo check` 零警告、`check_contract.sh` 3/3 通过）；`cargo test` **62 passed, 0 failed**（含 DSH + DeepSeek V4.1 Flash 混合协作产出的 `auditor_tests.rs`、`quarantine_tests.rs`、`byok_tests.rs`）；`pnpm build` 553 ms 通过。

## [2026-12-06] Phase 2 定稿 — 方向 A（暖调简报风）全功能原型与视觉验收通过

- **多方向探索与定调**：对比 Anthropic 暖调简报风（A）、Gemini 光透 Bento 减重仪（B）与 OpenAI 瑞士三栏主从诊所（C）三套实渲方案，最终由用户拍板选定 **方向 A（暖调简报风）**。
- **定稿资产落盘**：更新 [docs/DESIGN_v2.md](docs/DESIGN_v2.md) 与全功能可交互原型 [docs/ui-v2/prototype.html](docs/ui-v2/prototype.html)，覆盖暖纸浅色 / 炭墨深色双模、图 1 陶土斜纹上下文解剖条、9→1 官方替代图解、Agent 账单、官方升级对照、安全隔离区、六大一等原生 BYOK 偏好设置与 Markdown 简报导出。
- **全场景实渲验收**：本机 Chrome + Playwright 2× Retina 完成 7 大场景截图目视核查（含 880×640 最小窗宽），验证「安全停用 → 一键还原」往返单一统计口径 100% 一致、零水平溢出与零控制台报错，并清理临时探索草稿；业务代码保持零改动，准备进入 Phase 3 工程落地。

## [2026-12-06] Phase 1 完成 — AgentSense v2 竞品深挖、核心决策拍板与 `docs/PRD_v2.md` 定案

- **仓库底座盘点**：核验 `app/src-tauri/src/` 现有 Rust 扫描骨架（`scanner/`、`collectors/`、`db.rs`、`proxy.rs`）与 `contracts/tauri-commands.yaml`，明确 v2 彻底淘汰 `python.rs`、`basket.rs` 与 v1 遗留 Python 推荐/舆情脚本。
- **GitHub 红海调研**：抽查 `skills-manager`、`MCPHub-Desktop`、`HarnessKit`、`rolecraft`、`AgentSkillsManager`、`oliwier-xiao/agent-skills-manager` 6 款代表性项目及本机多 Agent 环境，确立「红海砍掉 / 必须保留 / 差异化杀手功能」三份清单。
- **Phase 1 功能定案**：锁定 6 项核心产品与架构决策（D1 混合三层官方替代源、D2 安全隔离区+复制命令操作边界、D3 轻量快扫+12 条高信噪比规则与 Token 隐形税账单、D4 离线完整可用+BYOK 深度赋能、D5 纯 Rust 零 Python 依赖、D6 8 大主流 Agent + 通用 `.agents` / DSH 声明式注册表与中立一等公民 BYOK 预设），落盘 `docs/PRD_v2.md`。
- **业务代码零改动**：严格遵守阶段门禁，待用户确认 `docs/PRD_v2.md` 后进入 Phase 2 UI 原型设计与视觉验收。

## [2026-06-05] UI 自动审计体系建立 — `ui-auditor` agent + 方法论

- **新建 `.claude/agents/ui-auditor.md`**：全维度 UI 自动化审计 agent。借鉴 uxaudit 5 类检查体系 + qa-workflow-cc 决策门机制 + playwright-vibe-check 置信度打分。9 类审计维度（AI-Slop / 视觉设计 / 布局结构 / 交互行为 / 状态覆盖 / 滚动视口 / 响应式 / 无障碍 / 控制台健康），4 级评分（PASS / PASS WITH NOTES / ITERATE / FAIL）
- **DEPLOY.md**：审计方法论文档，外部参考 8 个社区项目（playwright-vibe-check、uxaudit、claude-code-frontend-dev、qa-workflow-cc、Autospec、Peruse-AI 等）
- **CLAUDE.md**：评审类型选择表新增 ui-auditor 行，UI 审查首选自动化审计，补充深查仍可用专项 reviewer
- **DMG 重新构建**：确认前端资源嵌入 Rust 二进制（Tauri v2 默认行为），`strings` 验证 index.html + JS/CSS assets 存在

## [2026-06-04] Goal 4/4：哨兵空状态操作按钮 + 全量审计报告回归验证

- **SentinelSection.tsx**：空状态从纯文本升级为结构化空状态——图标 + 标题 + 说明 + 操作按钮。按钮根据扫描状态动态切换："开始扫描"（idle/error）/"运行推荐引擎"（ready）/"扫描中..."/"推荐引擎运行中..."（busy）。直接使用 `useAppData()` 获取 `scanStatus`/`startScan`/`runRecommend`
- **全量审计回归验证**：对照 `docs/agentsense-ui-audit.md` 逐项检查 12 个正式问题 + 3 个方法 A 发现，全部已修复。详见审计报告「修复状态」章节
- **验证**：`tsc --noEmit` 零错误，12 项 grep 检查全部通过

## [2026-06-04] 资产树虚拟化滚动 + 键盘导航 + 折叠控制 + 右键菜单补全

- **AssetTree.tsx**：全量改写为虚拟化渲染——嵌套树先 `flattenTree` 展平（只展开已展开节点），再二分查找可见范围，仅渲染视口 + 10 行 overscan。内置键盘导航（ArrowUp/Down/Left/Right/Enter/Home/End），roving tabindex 模式。暴露 `scrollToAgent` 供 AgentCardRow 联动
- **TreeAgentNode.tsx / TreeProjectNode.tsx**：移除子节点渲染和本地 `useState` 展开状态，改为受控 `expanded` + `onToggle` props，作为纯平铺行组件。焦点样式复用 hover 背景 + 紫色 ring
- **TreeSkillLeaf.tsx**：右键菜单从 2 项扩到 5 项（查看详情 / 复制名称 / 复制路径 / 加入篮子 / 加入已忽略），集成 `BasketContext`。新增 `depth` prop 控制缩进，`focused` prop 显示键盘焦点
- **AssetsPage.tsx**：新增 `expandedNodes: Set<string>` 集中管理展开状态，顶部资产树标题栏加 `ChevronsUp`/`ChevronsDown` 全部折叠/展开按钮。Agent 卡片点击通过 `AssetTreeHandle.scrollToAgent` 联动滚动
- **虚拟化自实现**：未使用 `@tanstack/react-virtual`（npm 安装超时），改为手写虚拟滚动：预计算累积偏移量 `buildOffsets`，scroll 事件驱动 `visibleRange` 二分查找，`ResizeObserver` 监听容器尺寸变化。629 个工具时全量 DOM 渲染 → 仅渲染 ~30 个可见行
- **验证**：`tsc --noEmit` 零错误，键盘事件在 AssetTree.tsx onKeyDown 中处理，ChevronsUp/Down 按钮存在，右键菜单 5 项

## [2026-06-04] 标题栏红绿灯避让 + 状态栏文字截断修复 + 篮子图标统一

- **TitlebarOverlay.tsx**：`<nav>` 添加 `ml-[70px]` 避让 macOS 红绿灯（12-70px 区域），标签按钮不再与窗口控制按钮重叠
- **StatusBar.tsx**：右侧容器加 `overflow-hidden`，MenuDebug 文字加 `truncate max-w-[120px]`，窄窗口下不再截断溢出
- **BasketBar.tsx**：🧺 emoji 替换为 Lucide `ShoppingBasket` 图标（size=15），与全局图标体系统一
- **验证**：`tsc --noEmit` 零错误，🧺 emoji 零残留，`ShoppingBasket` 已正确导入

## [2026-06-04] 统一技能计数逻辑 + 扫描防重入锁

- **新建 `app/src/lib/counters.ts`**：导出 `countAllSkills`、`countAllMcp`、`countAgentTotal` 三个共享计数函数，以 StatusBar countTotal 为基准（projects[].skills + raw_skills + root_skill_md + global.global_skills + global.global_plugins）
- **替换 4 处独立计数**：StatusBar.tsx、MainLayout.tsx（AssetsContext + QuickStats）、useEnrichedInventory.ts 全部改用 `countAllSkills`，结束 6 个不同计数口径导致的 UI 数字不一致（629/580/554/542）
- **ListDetail.tsx**：补齐 raw_skills、root_skill_md、global_plugins 的渲染（遍历型组件不宜直接替换为计数函数）
- **MainLayout ReadyPanel**：保留后端 `done.total_skills` 值，加注释说明前后端计数口径差异
- **AppDataContext.tsx**：`doScan` 加双重防重入锁（`scanningRef` + `scanStatus` 检查），防止快速双击导致竞态
- **EmptyState.tsx**：新增 `disabled` prop，SuggestionsPage 三处 EmptyState 在扫描中均禁用按钮
- **验证**：`tsc --noEmit` 零错误，`countAllSkills` 被 3 个消费文件 + 1 个定义文件引用

## [2026-06-02] 扫描引擎迁移完成 + 推荐引擎依赖修复

### Goal 1-4 汇总：Python → Rust 扫描引擎完整迁移
- **Goal 1** (246bee7)：Rust 扫描引擎基础设施 — types.rs（9 个 struct）、Collector trait、helpers.rs（parse_frontmatter + extract_skill_refs）、run_scan() 骨架
- **Goal 2** (7e56268)：Tier 1 Rust collectors — claude/codex/hermes/openclaw/opencode 5 个本地检测器
- **Goal 3** (6166690)：Tier 2 + API collectors — codebuddy/trae/lingma/comate + 5 个远程 API 采集器
- **Goal 4** (ef03586)：接入 Tauri — scanner/mod.rs run_scan() 实现（14 collector 遍历 + emit 事件）、global_scan.rs、lib.rs 改造（scan/scan_status/check_python）、删 Python 扫描代码（skill_auditor.py 519 行 + common.py 431 行 + collectors/ 22 文件 ~2700 行）

### 推荐引擎依赖修复（本次）
- **重建 scripts/common.py**：删除扫描/缓存专用函数（get_cache_dir、load_cached_response、save_cached_response、get_collector_kind、get_collector_cache_ttl、parse_frontmatter），保留推荐引擎所需的全部符号（路径常量、now_iso、get_proxy_config、gh_api、requests_get、emit_progress、collect_all_skill_names 等）
- **修 agentsense_sidecar.py**：移除 scan 子命令路由（skill_auditor 已删），只保留 recommend 入口
- **修 pipeline_ai_runner.py**：run_local_audit() 不再调 skill_auditor.py，改为直接读 INVENTORY_PATH（Rust 扫描已写入）
- **清理 dead reference**：cross_agent.py、behavior_analysis.py、recommend.py 中的 "Run skill_auditor first" 错误消息 → "Run a scan first"
- **更新验证脚本**：verify-bundle.sh（改 scan → recommend）、verify-app-bundle.sh（改 skill_auditor.py → recommend.py）
- **验证通过**：cargo check（2 个已知 warning）、tsc --noEmit、9 个推荐引擎模块全部导入成功、grep skill_auditor 零匹配

- 新增 `scanner/types.rs`：9 个 struct（SkillEntry, McpServer, ProjectInventory, AgentData, GlobalInventory, ScanError, Inventory 等），字段与 inventory.schema.json 一致
- 新增 `collectors/mod.rs`：Collector trait（agent_type/detect/collect）+ all_collectors() 注册表
- 新增 `scanner/helpers.rs`：parse_frontmatter()（YAML frontmatter 提取）+ extract_skill_refs()（**bold** 引用提取）
- 新增 `scanner/mod.rs`：模块声明 + run_scan() 函数签名骨架
- Cargo.toml 加 6 个依赖：serde_yaml, regex, walkdir, reqwest, chrono, toml
- lib.rs 注册 mod scanner; mod collectors;
- cargo check 通过，未修改前端/app/src/ / basket.rs / contracts/

## [2026-06-01] 路线决策：Rust-Native 扫描引擎 + Batch 1-3 修复

### 路线决策（ADR 0008）
- **决策**：扫描层（agent 检测 + skill/MCP 采集）全部迁到 Rust，移除 Python 依赖
- **调研**：对比了 Rust 原生 / Go sidecar / Deno/TS / Swift / Rhai / Lua / Zig 七条路线
- **关键发现1**：cc-switch v3.16 "本地环境检查" 全部在 Rust 侧实现，纯 CLI 检测，零 Python
- **关键发现2**：AgentSense 推荐引擎不使用任何第三方 Python 库（全是标准库），未来也可迁 Rust
- **保留项**：推荐引擎暂保留 Python sidecar，待算法稳定后再迁
- **代码账**：删 3,918 行（Python + Rust glue），增 ~3,100 行（纯 Rust），净减 ~800 行
- **参考**：CC Switch 的 `get_tool_versions` / `probe_tool_installations` 设计模式（MIT 许可，致谢即可）

### Batch 1-3 修复（已合并）
- **Batch 1**：修复 flex 布局导致窗口无法拖拽和标签栏跟随滚动（App.tsx + TitlebarOverlay.tsx）
- **Batch 2**：null 安全防护 + ErrorBoundary 解决"我的生态"白屏崩溃（useEnrichedInventory.ts + 新组件）
- **Batch 3**：建立 macOS HIG 字号体系，全量替换 text-[10px] 提升可读性（tokens.css + 31 个文件）
- 30 个文件改动，commit `27e2b68`

### 文档更新
- `decisions/0008-rust-native-scan-engine.md` — Rust 扫描引擎架构决策
- `~/agent/cc-switch-local-env-check-analysis.md` — CC Switch 本地环境检查完整分析

## [2026-06-01] Apple 签名正式通过 → v0.1.0 首次发布

### 签名证书调试（9 次 CI 迭代）
- **根因1**: openssl 默认 PKCS12 加密算法与 macOS `security import` 不兼容 → 修复: `-legacy -nomaciter -descert -keypbe PBE-SHA1-3DES -certpbe PBE-SHA1-3DES`
- **根因2**: p12 缺少 Apple 中间证书 Developer ID G2 CA → 修复: `-certfile` 纳入证书链
- **根因3**: CI 钥匙串缺 `set-key-partition-list` 导致 codesign 卡死 → 修复: 显式 keychain 初始化步骤
- **根因4**: 公证步骤挂起 CI（Apple 新账户深度分析，1-3 天）→ 修复: 移除 CI 公证，改为手动 `notarytool submit --no-wait`

### 自动更新
- **fix**: `createUpdaterArtifacts: true`（之前缺此配置，.tar.gz.sig + latest.json 不生成）
- **fix**: CI 手动生成 `latest.json`（`tauri build` 不产此文件，需自行构建 JSON 清单）
- **fix**: `build-sidecar.sh` 同时复制 ARM + x86_64 + universal 三份 sidecar
- **fix**: `@tauri-apps/cli` 加入 devDependencies（CI 中 `tauri` 命令找不到）

### 前端 Updater UI
- **feat**: `useUpdater.ts` 重写 — downloadAndInstall + 进度跟踪 + 防连点 + 版本感知 dismiss
- **feat**: `StatusBar.tsx` 更新 badge 可点击下载安装（下载中/安装中/失败重试）

### GitHub Secrets（8/8 已配置）
- `APPLE_CERTIFICATE` / `APPLE_CERTIFICATE_PASSWORD` / `APPLE_SIGNING_IDENTITY` / `APPLE_TEAM_ID` / `APPLE_ID` / `APPLE_PASSWORD` / `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

### 待办
- 公证通过后钉票 → 替换 Release 中的 DMG
- 首次公证通过后，后续构建可重新启用 CI 公证（Apple 学习识别该应用后速度恢复正常）

## [2026-05-31] Apple Developer 工作树合并 → Bug 修复回退 → 重新应用

### Apple Developer 基础设施（worktree-smooth-herding-dolphin → 6100ea7）
- **feat**: `scripts/sign-and-notarize.sh` — codesign + notarytool + stapler 签名公证脚本（支持缺证书时优雅跳过）
- **feat**: `app/src-tauri/capabilities/default.json` — updater 插件权限声明
- **feat**: `app/src-tauri/tauri.conf.json` — tauri-plugin-updater 集成 + iconAsTemplate + macOS minimumSystemVersion
- **feat**: `app/src-tauri/src/lib.rs` — 注册 tauri_plugin_updater
- **feat**: `app/src-tauri/Cargo.toml` — 添加 tauri-plugin-updater 依赖
- **feat**: `.github/workflows/release.yml` — tag 触发 universal binary 构建 → 签名 → DMG → 发布
- **feat**: `scripts/check-env.sh` — 新增 notarytool 和证书检测
- **infra**: `scripts/check.sh` + `scripts/check_contract.sh` — 门禁脚本同步至 worktree
- **docs**: `MEMO.md` — CI/CD 架构文档 + GitHub Secrets 清单

### 合并后 Bug 修复回退 + 重新应用（5320618 → 待提交）
- **问题**: Apple Dev 分支基于 Bug 修复前的旧代码，合并时 5 个 Rust 后端文件被回退
- **fix**: `state.rs` — 重新添加 CancelToken + RecommendRunning
- **fix**: `python.rs` — 重新添加 try_wait 轮询 + cancel_token + sidecar fallback
- **fix**: `lib.rs` — 重新添加 cancel_scan / error events / unwrap 安全化 / get_health 真实计数器 / export 日期 / tray_quit→app.exit
- **fix**: `feedback.rs` — 重新应用 i32→i64 / 500→10000
- **fix**: `tauri.conf.json` — 合并 CSP / externalBin / resources / macOS signing（保留 updater 配置）
- **验证**: `scripts/check.sh` 全绿（tsc + cargo check + contract consistency）

## [2026-05-31] Phase 1 Bug 修复部署 — 38 项修复三批次完成

### Batch 1: 构建链路 + 扫描核心通路（14 bugs）
- **state.rs**: 新增 `CancelToken` + `RecommendRunning` 状态
- **python.rs**: `child.wait()` → `try_wait()` 轮询（600s 超时 + 取消支持）；增量读取 stdout；sidecar spawn 失败回退 Python；`script.to_str().unwrap()` → 安全检查；`discover_python` 统一使用 `discover_python_with_config`
- **lib.rs**: 新增 `cancel_scan` 命令；错误/panic 路径 emit `scan:error` 事件；推荐路径 emit `recommend:complete`/`recommend:error`；app_data_dir 错误不静默；`unwrap()` → `?`/`ok_or_else`；tray_quit 使用 `app.exit(0)`；`get_health` 返回真实计数器；导出文件名 YYYY-MM-DD 格式
- **build-sidecar.sh**: 末尾自动复制到 `binaries/`
- **build-app.sh**: 新建统一构建入口
- **verify-app-bundle.sh**: 新建 .app bundle 校验脚本
- **AppDataContext.tsx**: 8s 超时检测；清除旧数据
- **MainLayout.tsx**: ready + done=null 显示 LoadingPanel

### Batch 2: 数据正确性 + 健壮性（14 bugs）
- **AppDataContext.tsx**: `useReducer` 状态机替换 4 独立状态；消除双重 recommend；proxy 状态修正（仅 verified → connected）；新增 `cancelScan`；监听 `recommend:complete`/`recommend:error` 事件
- **ScanPermissionDialog.tsx**: 复选框接入状态，传 `dontShowAgain` 给回调
- **PreferencesDialog.tsx**: 移除 GitHub token 前缀过滤
- **SuggestionsPage.tsx**: 扫描时显示取消按钮
- **contracts/tauri-commands.yaml**: InstallRequest 新增 `source_agent`/`source_project` 字段
- **contract.generated.ts/rs**: 重新生成
- **BasketContext.tsx**: installItems ID 匹配使用 `source_agent`/`source_project`
- **BasketBar.tsx**: InstallRequest 填充 `source_agent`/`source_project`
- **ActionCard.tsx**: 同上
- **lib.rs**: `apply_tier2_defaults` 错误日志化；`get_webview_window` unwrap 安全化

### Batch 3: 边界情况 + 体验打磨（9 bugs）
- **useScanEvents.ts**: listener 逐个 push 到 unlistenRef，修复泄漏
- **OnboardingOverlay.tsx**: 添加 `data-tauri-drag-region`
- **feedback.rs**: `undone` 字段 i32→i64；`export_to_json` 500→10000 条限制
- **Entitlements.plist**: `.claude/` 权限 read-only → read-write
- **tauri.conf.json**: CSP 配置 + resources 排除 __pycache__
- **lib.rs**: 导出文件名日期格式；`get_health` 从 inventory 读取真实计数器

### 验证
- `cargo check`: 零新增 warning
- `npx tsc --noEmit`: 零类型错误

## [2026-05-31] 品牌标识全面升级：Bold Eye A · Royal Amethyst

### logo/ — 全新品牌标识系统（+42 文件）
- **design**: 9 轮迭代确定最终方案 — Bold Eye A（字母 A + 眼睛/瞳孔 + 扫描弧）+ Royal Amethyst 暖调紫配色 + +25% 内容占比
- **设计含义**: A = AgentSense 品牌首字母；眼睛/瞳孔 = 感知扫描；扫描弧 = 雷达持续探测；左右不同透明度 = 信息不对称
- **配色**: 深色模式 #1A0533→#5B21B6（背景）/ #FDFBFF→#C4B5FD（前景）；浅色模式 #F5F0FF→#E8DCFE（背景）/ #4C1D95→#8B5CF6（前景）
- **内容占比**: 水平 80%（对齐 Apple Messages ~82%），适合 macOS 26 Liquid Glass 规范
- **feat**: `logo/svg/` — 3 个 SVG 矢量源（自适应/深色/浅色）
- **feat**: `logo/png/` — 33 个 PNG（10 尺寸 × 3 模式 + icon.png），16×16 到 1024×1024 全覆盖
- **feat**: `logo/icns/icon.icns` — macOS 应用包图标
- **feat**: `logo/ico/icon.ico` — Windows 图标
- **feat**: `logo/generate.py` — 一键生成脚本（`python3 generate.py --all`）
- **feat**: `logo/logo设计/` — Skill 定义 + 使用说明书 + 完整设计过程记录（9 轮讨论存档）
- **infra**: `app/src-tauri/icons/` — 全部 6 个图标文件已用新设计覆盖（32x32, 128x128, 128x128@2x, icon.png, icon.icns, icon.ico）
- **docs**: DEVLOG.md / CHANGELOG.md / MEMO.md / DESIGN.md / README.md / logo.svg 同步更新

### 设计决策摘要
- 从 9 轮 50+ 变体中选出 Bold Eye A 造型（第四轮 #4）
- 配色从 7 组方案中选出 Royal Amethyst 暖调紫（第八轮 #2）
- 内容占比从 4 个缩放级别中选出 +25%（第九轮，对齐 Apple HIG 80% 标准）
- 备选方案 Single Sweep（第五轮）保留存档

## [2026-05-29] Step 3 收尾：核心聚合引擎闭环集成 + 社区热门缺口推荐

### cross_agent.py — API collector 过滤（+2 行）
- **fix**: `extract_agent_snapshots()` 入口加 `if agent.get("source_type") == "api": continue`，显式跳过 API collector，避免空 `global_skills`/`projects` 被当作合法快照（计划 2.4 节）
- **verify**: `--tier2 all` 全量扫描 6 个 agent（3 本地 + 3 API），盲区报告仅含 claude/openclaw/hermes，零 API 伪阳性

### common.py — collect_external_catalog_skills()（+15 行）
- **feat**: 新增 `collect_external_catalog_skills(inventory)` — 遍历 agents[] 的 external_catalog.skills，按 name 去重返回 `{name: skill_dict}` 扁平索引（计划 3.1 节）
- **verify**: 全量扫描后提取 26 条去重外部 skill（minimax 24 + google 8 - 6 去重）

### recommend.py — 社区热门缺口推荐（+55 行）
- **feat**: 导入 `collect_external_catalog_skills`，新增 `_build_external_gap_recommendations()` 纯函数
- **feat**: 对比外部特征库与本地已安装集合，取差集（外部有本地无），按 stars 降序取 Top 5，以 `community_trending` 类型输出
- **feat**: Markdown 报告新增第六节"社区热门缺口"，JSON 输出新增 `community_trending` 字段
- **verify**: 产出 5 条高优先级推荐（google_skills 4 条 + minimax_skills 1 条），1000 条脏数据压测 0.04ms 零崩溃

### 端到端数据链路确认
```
API collectors → inventory.json → cross_agent.py (API 跳过) → recommend.py (缺口发现) → trend_result.json / Markdown
       ↓                              ↓                              ↓
  26 条外部 skill                9 个本地盲区                  5 条社区热门缺口
```

## [2026-05-29] Step 3 完成：扫描范围扩展 — 新 Collector · Python（5 阶段全量交付）

### 阶段 0：准备
- **mod**: `.gitignore` 追加 `data/.cache/`，屏蔽 collector API 缓存目录

### 阶段 1：基础设施（common.py +85 行）
- **feat**: `get_cache_dir()` — 开发模式 `data/.cache/collectors/`，frozen 模式 `~/.agentsense/cache/collectors/`（`sys._MEIPASS` 只读保护）
- **feat**: `get_collector_kind(mod)` / `get_collector_cache_ttl(mod)` — 统一访问 collector 元信息，默认 `"local"` / `86400`
- **feat**: `load_cached_response()` — 三层防御：文件不存在/JSON 损坏自动清理/`_cached_at` 异常 → 全部返回 None
- **feat**: `save_cached_response()` — `.with_suffix('.tmp')` 同目录原子写入 + flush/fsync + `os.replace` + 异常清理残留
- **mod**: `requests_get()` 增强 — 新增 `headers` 和 `raw` 参数，修正代理 fallback 分支丢失自定义 headers 的 bug（红队发现）

### 阶段 2：P1 Collector 实现（5 个新模块，~610 行）
- **feat**: `clawhub.py` — ClawHub 公开 API（5700+ skills），分页 60 页，覆盖智谱/百度/OpenClaw 生态，TTL 24h
- **feat**: `coze.py` — 扣子插件市场 API，`COZE_API_TOKEN` 环境变量认证，分页 50 页，TTL 24h
- **feat**: `skillsmp.py` — SkillsMP 搜索引擎（60000+ skills），仅拉取前 3 页 300 条，`is_partial: True`，TTL 24h
- **feat**: `minimax_skills.py` — GitHub API 遍历 4 个 MiniMax-AI 仓库，纯网络层返回原始 repo 包，`_build_result` 纯函数清洗，TTL 7d
- **feat**: `google_skills.py` — GitHub API 遍历 3 个 Google 生态仓库，与 minimax_skills 同构，TTL 7d
- **mod**: `__init__.py` — `COLLECTOR_MODULES` / `TIER2_COLLECTORS` / `_STATIC_IMPORTS` 各追加 5 个 P1 模块

### 阶段 3：P2 调研门（6 个新文件，~245 行）
- **feat**: `_research_gate.py` — 调研门工具模块，`RESEARCH_GATE` + `SKIPPED_PLATFORMS` 静态映射，`run_probe()` 通过 `importlib.import_module()` 动态加载探针（PyInstaller 静态隔离关键），`test_http_get()` 安全探测
- **feat**: `qoderwork.py` — 阿里 Qoder 探针，`STATUS = "deferred"`（API 仅返回个人账户 Skills）
- **feat**: `workbuddy.py` — 腾讯 WorkBuddy 探针，本地端口 127.0.0.1:5892 探测，显式禁用代理防误路由，`STATUS = "deferred"`
- **feat**: `zhipu.py` — 智谱 AutoClaw 文档桩，`STATUS = "merged"`（数据由 openclaw.py + clawhub.py 覆盖）
- **feat**: `baidu_duclaw.py` — 百度 DuClaw 文档桩，`STATUS = "merged"`（Skills 上架 ClawHub 由 clawhub.py 覆盖）
- **feat**: `dingtalk.py` — 钉钉悟空文档桩，`STATUS = "skipped"`（无公开 marketplace API）

### 阶段 4：打包适配
- **mod**: `agentsense.spec` hiddenimports 追加 5 个 P1 collector 模块，严禁 P2/调研模块进入

### 阶段 5：验证
- **verify**: 全部 17 个 `.py` 文件 `py_compile` 通过
- **verify**: `_build_result` 脏数据防御压测：name 缺失丢弃、`int("125")` 强转、null→fallback 全通过
- **verify**: `run_probe('qoderwork')` 动态 importlib 加载链路完好
- **verify**: PyInstaller 静态隔离三重自查（`COLLECTOR_MODULES` / `_STATIC_IMPORTS` / `hiddenimports`）零 P2 泄漏
- **verify**: `requests_get` 向后兼容（单参数调用行为不变），代理 fallback 分支 headers 透传修复确认

### Gemini 审计修正（方案阶段拦截 3 处硬伤）
- **fix**: 通用模板 `_build_result` — `stars` 加 `int()` 强制转换，`origin_platform` 直接用 `AGENT_TYPE` 不从 API 读
- **fix**: `clawhub.py` `detect()` — 裸 `requests.head()` 替换为 `requests_get(BASE_URL)`，统一走代理 fallback
- **fix**: `minimax_skills.py` / `google_skills.py` — `_fetch_from_api` 彻底剥离为纯网络层（返回 `[{org, repo_info, contents}]`），全部数据清洗下沉到 `_build_result`

> 方案详情见 `plans/step3-scan-expansion-plan.md`。红队 8 阻断项 + Gemini 深度审计 5 隐蔽漏洞 + Gemini 二轮深水区审计 2 极端边界，全部在方案阶段清零后编码。

## [2026-05-29] Step 2 完成：详情面板补全 — 多 Agent 协作 + 红队评审

### 类型迁移 + Bug 修复
- **mod**: `types.ts` 新增 `DetailTab`/`DetailPayload`/`DetailPanelState` 类型；`sourceId` 改为 optional
- **mod**: `DetailPanelContext.tsx` 删除本地类型定义，改从 `types.ts` import；`defaultTabFor` 改为始终返回 `"overview"`（blindspots/alternatives 不再自动切到建议标签页）
- **mod**: `DetailTabs.tsx` import 路径从 `DetailPanelContext` 改为 `types.ts`
- **fix**: `RecommendDetail.tsx:38` evidence 回退逻辑：`!item.reason` → `item.evidence.reason !== item.reason`，两者不同时都显示

### 新组件 + 标签页内容
- **feat**: `SuggestionsTab.tsx` 新建 — 按 `detail.type` 分支匹配推荐数据（recommend_detail → alternatives，eco_detail → filterConfig 直接映射，agent_list → 从 sourceId 提取 agent 名匹配 cross_agent 字段，tool_list/mcp_list → 通用建议），空状态分"未扫描"和"无匹配"两级
- **feat**: `DependenciesTab.tsx` 新建 — 展示 MCP 服务使用关系 + 跨 Agent 能力分布 + 领域覆盖缺口，诚实标注"以上为基于扫描数据推断的关系视图"
- **feat**: `DetailView.tsx` `renderDetails()` — agent_list 展示完整版本/路径/统计，tool_list 展示完整路径/来源/版本（截断 30 条），mcp_list 展示完整命令行（monospace 字体）
- **mod**: `DetailView.tsx` 三个 tab case 替换为新组件；新增 `useAppData` 导入

### 嵌套子项渲染
- **feat**: `ListDetail.tsx` 渲染循环支持 children 嵌套（`ml-4 pl-3 border-l` 缩进样式），深度上限 2 层（agent → project）
- **mod**: `ListDetail.tsx` 新增 `ListItem` 接口，useMemo 显式标注 `ListItem[]` 类型

### 审查修正
- **fix**: `SuggestionsTab.tsx` 本地 `ECO_FILTER_KEY` 替换为 `EcoDetail.filterConfig` import（消除重复定义漂移风险）
- **fix**: `SuggestionsTab.tsx` "查看详情" `<span>` 改为 `<a>` 标签（与 EcoDetail 一致）
- **fix**: `SuggestionsTab.tsx` 优先级徽章补全暗色模式样式（`dark:bg-red-900/20` 等）
- **mod**: `EcoDetail.tsx` `filterConfig` 加 `export`

> 红队评审详情见 `plans/step2-detail-panel-plan.md`。tauri-reviewer 终审零阻断。

## [2026-05-29] Step 1 完成：安装执行链路打通 — 多 Agent 协作 + 红队终审

### 合约（Task 0）
- **feat**: `contracts/tauri-commands.yaml` 新增 `InstallRequest`/`InstallResult` 共享类型和 `install_basket_items` 命令（`items: InstallRequest[]` → `InstallResult[]`）
- **chore**: 跑 `generate-from-contract.ts` 更新 `contract.generated.ts` + `contract_generated.rs`

### 后端（Task 1 · tauri-backend）
- **feat**: `basket.rs` 新增 `install_basket_items` — 遍历 items，根据 agent 类型解析目标 skills 目录，支持 overwrite/skip 两种模式，每个 item 独立错误隔离
- **feat**: `basket.rs` 新增 `copy_dir_recursive`（递归复制）+ `resolve_target_dir`（agent 路径映射）
- **feat**: `basket.rs` 新增 name 校验：拒绝空值、`..`、`/`、`\`，防止路径遍历和误删整个 skills 目录
- **feat**: `list_install_targets` 扩展 — 补充项目级安装目标（扫描 `~/projects/*`，检测 agent 配置标记）
- **mod**: `lib.rs` 注册 `install_basket_items` 到 handler

### 前端 — BasketContext（Task 2 · tauri-frontend）
- **feat**: `BasketContextValue` 暴露 `updateIconState`/`addInstallLocation`/`removeInstallLocation`（三个已有 reducer action 现在可被外部调用）
- **feat**: 新增 `installItems(requests)` → 调合约包装器 → 成功设置 installed / 失败回退 basketed
- **refac**: 裸 `invoke()` 调用替换为 `contract.generated.ts` 类型安全包装器

### 前端 — ActionCard 单品安装（Task 3 · tauri-frontend）
- **feat**: `handleInstall` 从空 TODO 替换为 InstallTargetPicker 浮层 + 两阶段提交
- **feat**: 单品冲突对话框（覆盖安装 / 跳过），失败时红色错误提示可点击关闭

### 前端 — BasketBar 批量安装（Task 4 · tauri-frontend）
- **feat**: "管理篮子"按钮 → 批量模式（checkbox + 全选 + 已选计数 + 选目标 + 一键安装）
- **feat**: 批量两阶段提交 + 批量冲突弹窗（列表勾选 + 全选覆盖 / 跳过所选 / 覆盖安装所选）
- **mod**: `BasketCard` 新增 `batchMode`/`checked`/`onToggle` props（批量复选框）

### 前端 — 安装反馈 UI（Task 5 · tauri-frontend）
- **feat**: `BasketIconState` 新增 `"installing"` 态（CSS spinner 动画），assets + shared 两版同步
- **feat**: `BasketCard` 新增 `installStatus`/`installError` props（spinner/绿勾/红警告）
- **feat**: `installItems` 调用前设 installing → 成功后 installed → 失败回退 basketed

### 数据模型
- **feat**: `BasketItem` 新增 `source_path?: string` 字段，扫描件添加篮子时携带本地路径
- **feat**: `toggleBasketItem` 签名新增可选 `sourcePath` 参数，BasketIcon 同步传递

### 红队终审（Task 6 · tauri-reviewer）
- **阻断修复**: 路径遍历 — `basket.rs` 新增 `item.name` 校验（拒绝 `..`/`/`/`\`/空值）
- **警告修复**: `source_path` 数据流缺失 — 类型扩展 + BasketBar 使用真实路径 + ActionCard 失败反馈
- **误报修复**: `check_contract.sh` 新增 `grep -v "import "` 过滤 import 行误报

### 验证
- **verify**: `tsc --noEmit` 零错误, `cargo check` 零错误（仅预存 dead_code）, `check_contract.sh` 通过

## [2026-05-28] 整合打磨：暗色模式 + 窄屏降级 + 状态一致性 + 动效统一 + 红队审计

- **fix**: 暗色模式补全 — 8 个文件 17 处 Tailwind 语义色追加 `dark:` 变体（BasketCard/EcoDetail/RecommendDetail/SentinelSection/CommunityDiscoveries/TrendsPage/MainLayout/ContextMenu），统一使用 `dark:bg-*-900/20 dark:text-*-400` 模式
- **fix**: ESC 键行为增强 — App.tsx 中 ESC 覆盖 Preferences/About/Detail Panel 三种场景
- **fix**: 主题切换按钮 — StatusBar 从二态改为三态循环（跟随系统→浅色→暗色→跟随系统），title tooltip 同步更新
- **fix**: PreferencesDialog z-index 提升至 z-50，避免与窄屏抽屉遮罩（z-40）和 DetailView（z-50）重叠
- **fix**: BasketBar 拖拽悬浮覆盖层硬编码 RGBA `rgba(124,58,237,0.04)` 迁移为 CSS 变量 `var(--accent-light)`
- **fix**: BasketCard hover 阴影追加暗色变体 `dark:hover:shadow-purple-700/30`
- **fix**: App.tsx 移除 wrapper div 上的冗余 `key={activeTab}`
- **feat**: `animations.css` 添加 `@media (prefers-reduced-motion: reduce)` 无障碍支持
- **feat**: `vite-env.d.ts` 新建，修复 `import.meta.env` 类型识别
- **fix**: StatusBar MenuDebug 调试组件加 DEV 守卫，生产环境不渲染
- **audit**: 多 Agent 协作 — 3 个并行审查 agent（暗色模式/窄屏+状态/红队）→ tauri-frontend 修复 → tauri-reviewer 终审，阻断项清零
- **verify**: `tsc --noEmit` 零错误, `cargo check` 零错误, contract 一致性检查通过

## [2026-05-27] Step 4 完成：三标签页重命名 + 右侧 4 标签页面板 + framer-motion 移除

- **refac**: T1 标签页显示文本更新（简报→建议, 资产→我的生态, 发现→动态），NavTab 内部值 `briefing/assets/discover` 不变，零 Rust 断裂
- **refac**: T1 全量移除主流程 framer-motion 依赖，替换为 `animations.css` 中的纯 CSS 关键帧动画（`anim-fade-in`, `anim-slide-up`, `anim-slide-left`）。Dialog/OnboardingOverlay 保留不动
- **refac**: T2 DetailPanelContext 从 `useState` 升级为 `useReducer`，新增 4 标签页（概览/建议/详情/依赖）、历史堆栈（面包屑导航，FIFO 溢出上限 10 项）、`goBack`/`setActiveTab` 新导出。`setDetail(d | null)` 签名向后兼容，现有 30+ 调用点零改动
- **feat**: T2 新建 `DetailTabs.tsx` — Pill + 下划线指示器风格 4 标签导航
- **feat**: T3 DiscoverPage 中 3 种推荐卡片（RecommendCard/RecommendEngineCard/CrossAgentCard）加入 BasketIcon + HTML5 拖拽，BehaviorInsightCard 不加（分析报告非 skill）
- **feat**: T4 新建 `SuggestionsPage.tsx` + `useActionItems.ts` + `ActionCard.tsx` — 行动清单页，5 路状态分发，优先级排序（盲区红→替代黄→缺口蓝→安全灰），同 domain 去重，冷启动 empty state
- **del**: T4 删除 `BriefingPage.tsx`
- **feat**: T5 新建 `TrendsPage.tsx` + `SentinelSection.tsx` + `CommunityDiscoveries.tsx` — 纯只读报纸页，无篮子图标/操作按钮，哨兵仓库按 stars 排序，社区发现按 category 分组
- **del**: T5 删除 `DiscoverPage.tsx`
- **fix**: tauri-reviewer 审查后修复 7 个警告：新组件 framer-motion 替换为 CSS 动画、ActionCard 安全组颜色一致性、bg-yellow-500→amber-500 对齐品牌令牌、SentinelSection 语义色标签改用 CSS 变量、删除未使用变量
- **verify**: `tsc --noEmit` 零错误, `vite build` 通过 (401 kB JS, 29 kB CSS), 主流程 framer-motion 零引用, tauri-reviewer 阻断项清零

## [2026-05-27] Step 3: 第一标签页"我的资产"重构

- **feat**: `useEnrichedInventory.ts` — 合并 inventory + trendResult，计算技能状态（normal/missing/replaceable/gap），输出 stats/filterCounts/enrichedAgents
- **feat**: `types.ts` 追加 5 个资产树富化类型（SkillStatus, EnrichedSkillEntry, EnrichedProjectNode, EnrichedAgentNode, EnrichedInventory）
- **feat**: `StatusDot.tsx` — 8×8px 四色状态圆点（绿/红/琥珀/蓝），CSS title tooltip
- **feat**: `StatsRow.tsx` — "N 个 Agent / M 个工具 / K 个服务" + 扫描按钮（idle/scanning 双态）
- **feat**: `AgentCardRow.tsx` — AgentCard (176×116px) + AgentCardSkeleton + AgentCardRow 水平滚动容器
- **feat**: `FilterPillBar.tsx` — 3 个筛选 pill（全部/缺失/可替换），多选 OR 逻辑，"全部"互斥
- **feat**: `BasketIcon.tsx` — 三态 SVG 篮子图标（空心/实心/实心+绿勾），视觉与 shared/BasketIcon 统一，封装 useBasket hook
- **feat**: `TreeSkillLeaf.tsx` — 三级缩进技能叶节点，集成 StatusDot + BasketIcon + 右键菜单 + HTML5 DnD 拖拽源
- **feat**: `TreeProjectNode.tsx` — 二级缩进项目节点，chevron 展开/折叠（CSS max-height 过渡）
- **feat**: `TreeAgentNode.tsx` — 根级 Agent 节点，彩色首字母图标，渲染项目+全局技能子树
- **feat**: `AssetTree.tsx` — 树容器，data-agent-type 标记支持外部滚动定位
- **mod**: `AssetsPage.tsx` 完全重写 — 5 路状态分发（idle/scanning/empty/normal/recommendations），集成 4 区域布局，去除 framer-motion
- **mod**: `AssetsPage.tsx` 旧版 200 行内联子组件（AgentSection/ProjectRow/SkillRow/GlobalSection）全部移除
- **mod**: `globals.css` 追加 `.no-scrollbar` 工具类（隐藏 AgentCardRow 水平滚动条）

## [2026-05-27] Step 2: 篮子系统核心交互原型落地

- **feat**: `BasketContext.tsx` — useReducer 状态管理，16 种 action，500ms debounce 自动持久化，三态图标逻辑
- **feat**: `BasketIcon.tsx` — 三态 SVG 篮子图标（空心灰/实心紫/实心+绿勾），全局统一交互
- **feat**: `BasketBar.tsx` — 底部常驻横条（折叠 40px / 展开 200px），筛选 pill、子标签切换、resizer 拖拽调整高度、HTML5 drop target
- **feat**: `BasketCard.tsx` — 140×90px 迷你卡片，状态 tag 四色映射，hover 上浮+关闭按钮，拖拽源支持
- **feat**: `ContextMenu.tsx` — 通用右键菜单，Portal 渲染，智能视口避让，键盘导航，三种场景菜单项
- **feat**: `InstallTargetPicker.tsx` — 安装目标选择浮层，实时读盘 (list_install_targets)，agent 可折叠，单选+确认
- **feat**: `IgnoredBasket.tsx` — 忽略子标签页，剩余天数动态计算，取消忽略/永久删除操作
- **feat**: `basket.rs` — Rust 后端持久化，load_basket/save_basket/list_install_targets 三个 command，原子写入，过期自动清理
- **mod**: `types.ts` 追加 8 个篮子系统类型定义
- **mod**: `contracts/tauri-commands.yaml` 追加 BasketItemData/IgnoredItemData 类型 + 3 个 command
- **mod**: `lib.rs` 注册 basket 模块和 3 个新 command
- **fix**: InstallTargetPicker RawAgent 字段名 `projects` → `targets` 修复（审查阻断项）

- **fix**: `AppDataContext.tsx` `menu:start-scan` 事件回调中，原先用 `window.dispatchEvent(new CustomEvent("agentsense:start-scan"))` 转发，但 `App.tsx` 从未注册该事件监听器，导致通过菜单栏/Cmd+R 触发扫描完全无效
- **mod**: 改为在监听器内直接调用 `startScan()`，与其他两个菜单事件（open-prefs、open-about → App.tsx 设 state）不同，startScan 不需要跨组件通信，直接调用更简单且消除事件桥接的中断风险

## [2026-05-27] Contract Generator 枚举/字面量类型支持

- **feat**: YAML 合约新增 `values: [...]` 语法，支持字符串枚举字段
- **mod**: `generate-from-contract.ts` TS 端生成联合字面量类型（如 `"liked" | "dismissed" | "installed"`），Rust 端生成 `/// Valid values:` doc comment
- **mod**: `contracts/tauri-commands.yaml` `SubmitFeedback.action` 和 `FeedbackEntry.action` 使用 `values` 语法
- 修复了审查发现的阻断项：`SubmitFeedback.action` 从 `string` 恢复为联合字面量类型

## [2026-05-27] Contract-Driven Interface 基础设施落地

- **feat**: 新增 `contracts/tauri-commands.yaml` — 所有 Tauri 命令签名 + 跨 IPC 共享类型的唯一真相源
- **feat**: 新增 `scripts/generate-from-contract.ts` — 从 YAML 自动生成 TS 类型/包装函数 + Rust struct 的代码生成器
- **feat**: 新增 `scripts/check_contract.sh` — 三步契约校验（生成器 dry-run diff、YAML 结构验证、越界检测）
- **feat**: 新增 `app/src/lib/contract.generated.ts` — 生成产物：TS 类型 + 类型安全命令包装函数
- **feat**: 新增 `app/src-tauri/src/contract_generated.rs` — 生成产物：Rust struct（Serialize/Deserialize）
- **mod**: `scripts/check.sh` 新增 `--contract` 模式，`all` 模式自动包含契约检查
- **mod**: `.claude/hooks/stop_check.sh` 监听 contracts/ 变更，自动触发契约检查
- **mod**: `CLAUDE.md` 接口合约段落重写为 contract-driven 流程
- **mod**: `.claude/agents/tauri-frontend.md` / `tauri-backend.md` 开始工作前增加读 contract + 生成文件步骤
- **mod**: `app/src/lib/types.ts` `SubmitFeedback` / `FeedbackEntry` 从 contract.generated.ts re-export
- **mod**: `app/src-tauri/src/feedback.rs` struct 定义改为从 contract_generated re-export
- **deps**: 新增 devDependencies: `js-yaml`, `@types/js-yaml`

## [2026-05-27] 项目设置全面优化部署

### 优化依据
- **docs**: 三来源交叉分析——用户分享的 Codex 方法论、自身 SDD 四阶段方法论、全球社区调研（GitHub/Reddit/HN/中文社区）
- **docs**: 12 项诊断 → 8 项本次修复，4 项未来迭代

### CLAUDE.md 瘦身 + 增强
- **refactor**: 182 行 → 127 行（-30%），低于 145 行合规红线
- **refactor**: 删除 agent 可自行发现的内容：本地执行命令、推荐引擎 pipeline、agent 列表表
- **feature**: 新增「完成定义」标准 — 每个子任务必须有完成标志 + 用户确认环节
- **feature**: 新增「知识库路径索引」— 按需查阅表（触发条件 → 文件路径）
- **refactor**: 运行模式压缩为表格、文档体系与知识库索引合并、自动更新规则改为 always/never 句式

### 文档去重
- **docs**: MEMO.md 第 7 节设计红线 → 替换为 DESIGN.md 引用，消除冲突副本
- **docs**: MONETIZATION_MEMO.md → 顶部加废弃声明，指向 MEMO.md
- **docs**: ADR 0005 → 追加演进状态，记录 4 层 → 6 层变化
- **docs**: MEMO.md 文档体系描述 → 简化为引用 CLAUDE.md
- **docs**: DEVLOG 格式约定 → verify 类别规范改为特定于任务的验证结果

### verify
- CLAUDE.md: 127 行，完成标志存在，用户确认存在，知识库索引存在
- MEMO.md: `grep -c "设计红线"` 返回 1（仅引用行），DESIGN.md 权威来源声明存在
- MONETIZATION_MEMO.md: 废弃声明已加
- ADR 0005: 演进状态已追加

### 审查模式
- **review**: tauri-reviewer + 3 专项 reviewer（DESIGN.md 对齐 / 视觉一致性 / 交互路径），4 agent 并行审查 `mockups/my-assets.html`
- **review**: 发现 3 阻断 + 9 警告 + 8 备注

### P0 阻断修复
- **fix**: Chevron 方向错误 — 2 个折叠态节点（agent/zq, work/api）SVG 路径不统一，展开/折叠时箭头永远指向错方向。统一为向下路径 `points="6 9 12 15 18 9"`，折叠靠 CSS `rotate(-90deg)`
- **fix**: 数据不一致 — Cursor 卡片工具数 8→6, Windsurf 5→3, Cursor 树行 8→6, Windsurf 树行 5→3, 摘要行 25→21, 状态栏 25→21
- **fix**: `rounded-card` CSS 类不存在 — 3 处替换为 `rounded-lg`（Tailwind 内置 8px 圆角）

### P1 警告修复
- **fix**: 8/14 skill 行缺 id 属性 → 逐行补上 `id="skill-xxx"`
- **fix**: MCP name 大小写不一致 → `showDetail()` 加 `.toLowerCase()`，4 个 MCP ID 查找全部修复
- **fix**: Agent 卡片 + 篮子 mini 卡片默认态缺阴影 → 加 `box-shadow: var(--shadow-card)`
- **fix**: ~40 处裸色值 → 新增 `--tag-danger/warning/success/info-bg/text/border` 12 个 CSS 变量 + 4 个 tag class（`.tag-danger` 等），替换所有内联 style 硬编码色值；JS `showDetail()` 改用 className 切换 banner 状态

### P2 警告修复
- **fix**: 树缩进基线偏移 — Agent `pl-2`→`pl-0`, 项目 `pl-8`→`pl-6`, Skill `pl-14`→`pl-12`（精确 0/24/48）
- **fix**: 动效曲线 — 6 处 `ease`→`ease-out`（进入态）
- **fix**: 可访问性 — 树容器 `role="tree"` + 所有可折叠行 `role="treeitem" tabindex="0" aria-expanded` + JS `toggleTree()` 同步 setAttribute + 3 张卡片 `role="button" tabindex="0"`
- **fix**: DESIGN.md 术语同步 — 第六章"可改进的地方"→"缺失"

### P3 备注修复
- **fix**: 面板 resizer mousedown 缺 `e.preventDefault()`
- **fix**: 脉冲动画 timing `1500ms`→`1600ms`（匹配 0.8s×2 轮）
- **fix**: 扫描按钮宽度 `88px`→`96px`（防"扫描中..."溢出）

### 意外发现与修复
- **fix**: CSS 括号缺失 — 修复 `.basket-mini-card` 时误删了闭合 `}` 和 `display: flex; flex-direction: column;`，导致后续全部 CSS 失效（63 个 `{` vs 62 个 `}`）。回补缺失行
- **fix**: Tailwind CDN 失效 — Play CDN 未生成任何 utility class（`flex`/`h-screen` 等全丢失）。新增 ~50 行 fallback CSS block 覆盖全部使用的 Tailwind 工具类
- **fix**: `basketExpandedHeight` 变量未初始化 — 定义在脚本中间但前面的代码阻止了执行。移到 `<script>` 标签下第一行

### 文档更新
- **docs**: DESIGN.md 第六章术语对照表同步（"可改进的地方"→"缺失"）

## [2026-05-27] "我的资产"页面 HTML mockup 完整落地

### mockup 整体
- **mockup**: 纯 HTML + Tailwind CDN 单文件 `mockups/my-assets.html`，浏览器直接打开，零构建依赖
- **mockup**: 四大区域完整呈现：Agent 卡片行(3 张) → 筛选 Pill 栏(3 个) → 三级缩进树(3 Agent, 6 项目, 14 Skill/MCP) → 底部篮子横条(折叠/展开) → 状态栏
- **mockup**: 嵌入 AgentSense logo (A-frame 瞳孔 SVG)，品牌色彩 token 体系完整

### 术语规范（经 12 轮讨论 + 多 agent 协作决策）
- **docs**: 盲区 → 缺失(红)、缺口 → 空白(蓝)、连接 → 服务
- **docs**: Pill 栏最终精简为 3 项：`[全部] [缺失 🔴] [可替换 🟠]`。删除"需关注"(多选 OR 可替代)和"空白"(树中无节点，宜放在统计摘要行和建议页)

### 交互细节打磨
- **mockup**: 右侧工具详情面板 — 点击任意 skill 行弹出，含名称、类型徽章(Skill/MCP)、面包屑、状态横幅、描述、操作按钮。三种状态三种按钮：缺失→红色"安装此工具"、可替换→琥珀"查看替代品"、正常→绿色"已安装"（不可点击消除困惑）
- **mockup**: 树与详情面板之间可拖拽分割线（4px, 200-500px 范围, 双击重置 300px）
- **mockup**: 篮子首次发现脉冲动画（页面加载 2s 后背景色呼吸，白↔浅紫，2 轮，吸引注意不打扰）
- **mockup**: 篮子展开后可拖拽调节高度（120-400px, 顶部把手, 双击重置 200px）
- **mockup**: 扫描按钮 — 紫色实心 Pill 风格(28px)，右上角统计摘要行，"上次扫描"时间同步显示，扫描中固定宽度不位移
- **fix**: 篮子折叠态内容穿透 → 三层防御(min-height: 0 + overflow: hidden + flex-shrink: 0)

### Agent 卡片细节修复
- **fix**: 卡片内部排版居中（flex column + justify-content: space-between）
- **fix**: 卡片高度 108→116px 解决底部文字溢出
- **fix**: Claude Code 卡片状态圆点绿色→红色（聚合了 2 个缺失项），底部文字"活跃"→"需关注"

### 状态指示器
- **mockup**: 树中 skill 行用彩色圆点（红=缺失/琥珀=可替换/绿=正常），hover 显示 tooltip 解释
- **mockup**: Agent 行和项目行显示聚合数字徽章（纯文字，无图标），色点匹配状态颜色
- **mockup**: 筛选 Pill 每个带对应颜色圆点，和树中圆点形成"色彩关联"

### 其他
- **style**: 恢复所有 CSS 变量 token 色值（暖纸色 #fdfbf7 主背景、紫色 #7c3aed 主色、4pt 间距网格、SF Pro 字体栈）
- **style**: 所有圆点、图标、分割线颜色与 DESIGN.md token 体系对齐

### 多 agent 协作记录
- Pill 栏精简：3 分析员 + 1 红队，最终确认 3 pill 方案
- 篮子发现性问题：2 分析员并行，结论：首次脉冲动画 + 背景色方案
- 扫描按钮设计：2 分析员并行，结论：紫色实心 Pill（Apple Tinted 风格）

## [2026-05-27] 部署质量基础设施第一批+第二批

### CLAUDE.md 更新
- 新增「评审类型选择」章节，明确红队评审 / 专项 reviewer / tauri-reviewer 三种模式的适用边界
- 红队评审：方案设计、架构决策、安全相关
- 专项 reviewer：UI 审查、视觉一致性、交互验证
- tauri-reviewer：日常代码改动
- 合并了「方案制作流程」和「Agent 调度协议」中重复的红队内容

### 新文件
- `scripts/check.sh` — 统一代码检查入口（TypeScript tsc + Rust cargo check），支持 --frontend-only/--backend-only
- `.git/hooks/pre-commit` — Git 提交守门，根据暂存文件类型自动跑对应检查
- `.claude/hooks/stop_check.sh` — Claude Code Stop hook 脚本，编辑代码后自动检查
- `.claude/settings.local.json` — 注册 Stop hook，后续会话生效
- `scripts/validate_schemas.py` — Schema 校验脚本，用 jsonschema 校验 data/ 下的 JSON 文件

### 修改文件
- `scripts/verify-bundle.sh` — 增加前端构建验证（pnpm build），加 --skip-frontend 参数

### 发现
- `local_inventory.json` 中存在 agent version 为 null 的问题（schema 要求 string），是采集器的数据质量问题，不影响功能但后续应修

### 新增定时任务
- 每日 12:07 健康检查（check-env.sh + check.sh），与其他两个定时任务一起在 ai 项目的 scheduled_tasks.json 中

## [2026-05-26] AgentSense 客户端 UI 全面重设计——12轮调研 + 4 Agent UI 设计

### 背景
用户测试 v0.1.0 后认为当前 UI 是"数据仪表盘"，完全没实现"私人财务顾问"的设计初衷。
核心问题：跨 agent 盲区被埋没、首页只有统计数字没有行动建议、推荐和社区热门混在一起、资产页太像文件管理器。

### 设计讨论（交互理念）
- **docs**: 确立首页 = 行动清单（不是仪表盘），按优先级排列：盲区(红) → 替代(黄) → 缺口(蓝)
- **docs**: 篮子系统完整设计——购物车隐喻、图标三态（空心灰/实心紫/实心+绿勾）、两态折叠（40/200px）、忽略篮子子标签
- **docs**: 拖拽部署系统——4 源 × 3 目标矩阵、HTML5 Drag and Drop API、确认浮层、安装选择器实时读盘
- **docs**: 右键菜单三种场景完整定义（已安装 skill / 篮子中 / 推荐卡片）
- **docs**: 设计决策红线从 12 条扩展到 15 条（新增：篮子绝对被动、全局无删除按钮、安装选择器实时读盘）
- **docs**: 第一标签页详细设计——Agent 卡片行(180×108)、筛选 pill 栏、三级缩进树(0/24/48)、8px 内联标记圆点、五个状态覆盖
- **docs**: 操作哲学定稿——一个图标全局统一表达状态、主界面极简、深度管理收在篮子里

### 技术可行性调研（3 轮 sub-agent）
- **infra**: 多平台搜索——确认 GitHub/MCP Registry/npm/SkillsMP/LobeHub/skills.sh 7 个源可接入，建议分两阶段
- **infra**: 热插拔——确认所有主流 agent 均为文件系统扫描 skill 目录，文件到位即就绪。Claude Code 新增 skill 需新会话（已知 bug）
- **infra**: 下载系统——Skill 用 GitHub API tar.gz + Rust reqwest/flate2/tar，MCP 用 npm/uv install，篮子目录结构定稿

### 12 轮设计调研

**第 1-3 轮（功能基础）**：第一标签页功能需求提取、桌面布局参考（Finder/Xcode/VS Code/Chops 等）、现有代码分析（30+ 组件清单）

**第 4-5 轮（布局规格）**：精确布局尺寸（318 行，每个元素 px 值 + Apple HIG 对照）、用户操作流程（5 个完整流程 + 状态转换图）、树形结构内联标记（三级缩进 + 筛选联动 + 折叠记忆）

**第 6-7 轮（跨产品共识）**：生产力工具（Things/Linear/Raycast/1Password）+ 创意工具（Arc/Obsidian/Apple Music/Figma）→ 10 条跨产品设计共识

**第 8-9 轮（Apple 原生）**：6 个 Apple 原生 App（Notes/Mail/Photos/Finder/Reminders/Settings）→ 10 条可执行规则。Apple HIG + 设计心理学（Clarity/Deference/Depth、Hick's Law、渐进式披露、SF Pro 标准、Liquid Glass）→ 20 点设计审计清单

**第 10-11 轮（设计哲学根源）**：Dieter Rams → Steve Jobs → Jony Ive → 15 条法则。Apple 软件实践——无形设计、动效物理、乐观更新、反模式检查清单 13 条

**第 12 轮（实施汇合）**：4 agent 并行 UI 设计——总布局架构师、第一标签页设计师、交互系统设计师、视觉语言设计师，产出 4 份完整设计规格书

### 文档体系更新
- **docs**: `DESIGN.md` 重大更新——新增第一标签页详细设计（2.2）、篮子两态定位（3.1）、拖拽源/目标矩阵（4.2）、右键菜单三种场景（5.1）、UI 实施参考章节（八：视觉 Token/布局蓝图/组件树/篮子组件树/实施参考文件）
- **docs**: `DESIGN.md` 章节从 10 章扩展为 11 章（新增"UI 实施参考"），技术实现参考独立为第九章
- **docs**: 4 份 agent UI 设计报告存入 `plans/` 目录作为实施参考
- **infra**: 3 个专用 sub-agent 定义文件更新（tauri-frontend 232 行 / tauri-backend 138 行 / tauri-reviewer 111 行），每个嵌入 DESIGN.md 引用
- **infra**: `CLAUDE.md` Agent 调度协议完整定义（Agent 速查表 + 5 条调度规则 + 前后端协作并发/串行判断 + 接口合约要求）
- **infra**: 协同工作区配置更新为"AgentSense 产品协同"章节（4 条协同规则：读 DESIGN.md → 写灵感 → 读调度协议 → 同步 DEVLOG）
- **docs**: 三份讨论记录存档到 `讨论/` 目录
>
> 格式约定：
> - 标题：`## [YYYY-MM-DD] 简短描述`
> - 每条改动：`- **类别**: 做了什么（涉及文件）`
> - 类别：`feature / fix / refactor / infra / security / docs / strategy / verify`
> - `verify` 类别不只写编译检查，要写特定于任务的验证结果（"确认 X 按钮可点击"、"确认 Y 数字与树中一致"）
>
> 受众：开发者、协作者、未来的自己。

## [2026-05-26] 跨工作区协同规则同步

- **docs**: 更新关联本地工作区的协同规则章节 → 重写为"AgentSense 产品协同"，加入 DESIGN.md 引用 + 4 条协同规则（读 DESIGN.md → 写灵感 → 读调度协议 → 同步 DEVLOG）

- **infra**: 创建 3 个专用 sub-agent 定义文件（`.claude/agents/tauri-frontend.md` 232 行, `tauri-backend.md` 138 行, `tauri-reviewer.md` 111 行），每个嵌入了项目特有的设计约束和交互规则
- **infra**: CLAUDE.md 新增"Agent 调度协议"章节（Agent 速查表 + 5 条调度规则 + 前后端协作并发/串行判断 + 接口合约要求 + 红队评审流程）
- **docs**: 新建 `DESIGN.md`（产品设计手册，337 行，10 章）——交互体系总纲、篮子系统、拖拽部署、操作哲学、15 条设计红线、技术实现参考（多平台搜索/热插拔/下载）、开发方法论。作为所有 UI 实施的唯一权威来源
- **docs**: DESIGN.md 融入三份讨论记录精华：`agentsense初衷和功能20260526`（设计方向）、`agentsense搜索下载热插拔.md`（技术可行性）、`claudecode制作agentsense的方法论.md`（开发流程）
- **docs**: CLAUDE.md 文档体系从三层升级为四层（新增 DESIGN.md 作为源头），所有 agent 开始工作前必须先读 DESIGN.md
- **docs**: 讨论记录存档到 `讨论/agentsense初衷和功能20260526` 和 `讨论/agentsense搜索下载热插拔.md`

## [2026-05-25] Phase 6.1 修复：标签切换后卡片不可点击

- **fix**: 根因 — framer-motion `whileTap`/`whileHover` 手势在 `AnimatePresence`（`key={activeTab}`）退出/进入周期后断开，导致动态 `motion.button` 无法响应点击
- **fix**: `StatCard` / `MiniStat` 从 `motion.button`/`motion.div` 动态切换改为原生 `<button>` + CSS `hover:shadow-[var(--shadow-card-hover)]`（`BriefingPage.tsx`, `MainLayout.tsx`）
- **fix**: CoverageSection chips / EcoDynamics / behavior summary 等内联 `motion.button` → `<button>`，移除 `whileTap`/`whileHover`（`BriefingPage.tsx`, `MainLayout.tsx`, `DiscoverPage.tsx`, `AssetsPage.tsx`）
- **verify**: TypeScript `tsc --noEmit` 零错误；App 多次 Cmd+1/2/3 切换后卡片仍可正常点击

### 修改文件汇总

| 层 | 文件 |
|------|------|
| React | `app/src/components/briefing/BriefingPage.tsx`, `app/src/components/layout/MainLayout.tsx`, `app/src/components/discover/DiscoverPage.tsx`, `app/src/components/assets/AssetsPage.tsx` |

## [2026-05-25] Phase 6: UI 交互打磨 — 全指标可点击 + 右侧明细面板

- **feature**: 新建 `DetailPanelContext` 独立 context（6 种 type 的 discriminated union + sourceId 选中追踪），不膨胀 AppDataContext（`app/src/contexts/DetailPanelContext.tsx`）
- **feature**: 新建 5 个 detail 组件 — `DetailView`（路由+返回+抽屉）、`ListDetail`（通用列表）、`CoverageDetail`（覆盖度钻取）、`EcoDetail`（生态动态）、`RecommendDetail`（推荐展开）（`app/src/components/detail/`）
- **feature**: `StatCard` 和 `MiniStat` 支持 `onClick`/`selected`/`sourceId` props，值>0 渲染为 `motion.button`，值为 0 灰色不可点击（`BriefingPage.tsx`, `MainLayout.tsx`）
- **feature**: 情报简报页 3 个统计卡片 + CoverageSection chips + EcoDynamics 5 列全部接线可点击（`BriefingPage.tsx`）
- **feature**: 右侧情境面板所有 MiniStat 接线；AssetsContext agent 名称可点；DiscoverContext 行为摘要计数可点（`MainLayout.tsx`）
- **feature**: 资产页 AgentSection 头部名称可点（stopPropagation 防展开冲突）；选中态紫色 ring 边框（`AssetsPage.tsx`）
- **feature**: 发现页 RecommendCard star 数可点 → recommend_detail；分区标题 "(N)" 计数可点 → eco_detail（`DiscoverPage.tsx`）
- **feature**: 窄屏（<880px）抽屉回退 — `DetailView` 以 fixed 面板 + 半透明遮罩渲染，遮罩点击关闭（`MainLayout.tsx`, `DetailView.tsx`）
- **feature**: 扫描感知禁用 — `BriefingPage` 的 `interactive` flag 在扫描进行中关闭所有可点击（`BriefingPage.tsx`）
- **feature**: 标签页切换自动清除明细 — `AppShell` 中 `useEffect([activeTab])` 调用 `setDetail(null)`（`App.tsx`）
- **feature**: CSS 工具类 `.metric-clickable` / `.metric-nonclickable` / `.metric-selected`（`globals.css`）
- **refactor**: 红队评审驱动缩减 — type 变体 15→6，detail 组件 10→5，独立 context 替代 AppDataContext 膨胀
- **strategy**: "可改进的地方" StatCard 不设点击（启发式估算无有意义明细）；右侧面板内指标只读（v1 无嵌套明细）
- **verify**: TypeScript `tsc --noEmit` 零错误，Rust `cargo check` 零错误，Vite build 390KB JS，Tauri debug build 正常启动

### 修改文件汇总

| 层 | 文件 |
|------|------|
| New | `app/src/contexts/DetailPanelContext.tsx` |
| New | `app/src/components/detail/DetailView.tsx` |
| New | `app/src/components/detail/ListDetail.tsx` |
| New | `app/src/components/detail/CoverageDetail.tsx` |
| New | `app/src/components/detail/EcoDetail.tsx` |
| New | `app/src/components/detail/RecommendDetail.tsx` |
| React | `app/src/App.tsx`, `app/src/components/layout/MainLayout.tsx` |
| React | `app/src/components/briefing/BriefingPage.tsx` |
| React | `app/src/components/assets/AssetsPage.tsx` |
| React | `app/src/components/discover/DiscoverPage.tsx` |
| CSS | `app/src/styles/globals.css` |
| Docs | `MEMO.md` |

## [2026-05-25] DMG 测试修复：图标/关闭按钮/扫描/菜单 四个问题

- **fix**: 图标 — 从 `images/logo-2048-warm.png` 用 `sips` + `iconutil` 重新生成所有尺寸图标（32x32/128x128/256x256/512x512/icns/ico），icns 从 13KB → 184KB（`app/src-tauri/icons/`）
- **fix**: 关闭按钮 — 红色关闭改为隐藏窗口到托盘后台。`on_window_event` 拦截 `CloseRequested` 事件调用 `window.hide()` + `api.prevent_close()`；托盘右键菜单（显示/退出）；托盘左键恢复窗口；MEMO 设计决策 #5 更新为"关闭=隐藏到托盘"（`lib.rs`, `MEMO.md`）
- **fix**: 扫描卡住 — `tauri.conf.json` 新增 `bundle.resources` 打包 Python 脚本和配置文件到 DMG；`python.rs` 新增 `resolve_script()` 函数（dev 用 manifest_dir，release 用 resource_dir）；注入 `AGENTSENSE_DATA_DIR` 环境变量指向 `app_data_dir`；首次启动复制 `curated.yaml` 到 `app_data_dir`（`tauri.conf.json`, `python.rs`, `lib.rs`）
- **fix**: 菜单 Settings 无反应 — 菜单事件改用 `app.get_webview_window("main").emit()` 定向发送，确保事件可靠送达前端窗口（`lib.rs`）
- **verify**: TypeScript `tsc --noEmit` 零错误，Rust `cargo check` 零错误零 warning

### 修改文件汇总

| 层 | 文件 |
|------|------|
| Rust | `app/src-tauri/src/lib.rs`, `app/src-tauri/src/python.rs`, `app/src-tauri/tauri.conf.json` |
| Assets | `app/src-tauri/icons/*` (6 个图标文件全部替换) |
| Docs | `MEMO.md`, `DEVLOG.md` |

## [2026-05-25] v2 Phase 1+2：阻塞发版 + 质量加固（8 项全部完成）

### Phase 1 — 阻塞发版（6/6）

- **fix**: #1.1 修复两处硬编码开发者路径 — `load_inventory` 和 `load_trend_result` 中硬编码 `<repo>/data/` 路径改为 `app_data_dir`，用户机器上不再静默失败（`app/src-tauri/src/lib.rs`）
- **verify**: #1.2 中文界面 — 全量审查 18 个 TSX/TS 文件，确认已是中文，无需改动
- **infra**: #1.3 开源准备 — 新建 `LICENSE`（MIT）；重写 `README.md`（英文桌面 App 版，产品简介+下载+截图占位+开发指南）；新建 `README_zh.md`（中文版）（`LICENSE`, `README.md`, `README_zh.md`）
- **infra**: #1.4 Apple 代码签名 + 公证配置 — `tauri.conf.json` 新增 `bundle.macOS`（minimumSystemVersion 12.0, signingIdentity, entitlements）；`Entitlements.plist` 新增 `network.client` 权限（`tauri.conf.json`, `Entitlements.plist`）
- **feature**: #1.5 自动更新 — `Cargo.toml` 加 `tauri-plugin-updater`；`package.json` 加 `@tauri-apps/plugin-updater`；`lib.rs` 注册 updater 插件；`tauri.conf.json` 新增 `plugins.updater`（endpoint + pubkey）；新建 `useUpdater.ts` hook；`StatusBar.tsx` 显示"vX.Y.Z 可用"徽章（`Cargo.toml`, `package.json`, `lib.rs`, `tauri.conf.json`, `useUpdater.ts`, `StatusBar.tsx`）
- **infra**: #1.6 GitHub Actions CI/CD — 新建 `.github/workflows/release.yml`（`v*` 标签触发 + workflow_dispatch；macOS arm64+x64 矩阵构建；tauri-action 签名公证；上传 DMG artifact；softprops action-gh-release 创建 draft Release）（`.github/workflows/release.yml`）

### Phase 2 — 质量加固（2/2）

- **fix**: #2.1 启动时扫描状态清理 — `db.rs` 新增 `migrate()` 函数（`ended_at` 列缺失时 ALTER TABLE ADD）+ `cleanup_orphaned_scans()` 函数（启动时把 `scan_status='running'` 且无 `ended_at` 的记录标记为 `crashed`），解决 App 被杀后 UI 永久旋转的 bug（`app/src-tauri/src/db.rs`）
- **feature**: #2.2 数据导出 — `Cargo.toml` 加 `tauri-plugin-dialog`；`lib.rs` 新增 `export_data` 命令（读取 app_config 排除 github_token + user_feedback + scan_log → 序列化 JSON → 写入 app_data_dir）；`PreferencesDialog.tsx` 底部新增"导出数据"按钮，导出中/完成状态提示（`Cargo.toml`, `lib.rs`, `PreferencesDialog.tsx`）

### 顺手做的

- **refactor**: macOS 菜单栏全部中文化 — AgentSense/文件/编辑/视图/窗口/帮助 + 所有菜单项标签从英文改为中文（`lib.rs`）

### 编译验证

- **verify**: TypeScript `tsc --noEmit` 零错误，Rust `cargo check` 零错误

### 修改文件汇总

| 层 | 文件 |
|------|------|
| Rust | `app/src-tauri/Cargo.toml`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/Entitlements.plist`, `app/src-tauri/src/lib.rs`, `app/src-tauri/src/db.rs` |
| TypeScript | `app/package.json`, `app/src/lib/useUpdater.ts` (new), `app/src/components/layout/StatusBar.tsx`, `app/src/components/settings/PreferencesDialog.tsx` |
| CI/CD | `.github/workflows/release.yml` (new) |
| Docs | `LICENSE` (new), `README.md`, `README_zh.md` (new), `MEMO.md`, `DEVLOG.md` |

## [2026-05-25] 方案制作流程：多 Agent 协作 + 红队评审

- **strategy**: CLAUDE.md 新增"方案制作流程"章节 — orchestrator 动态生成 agent 角色 + 红队独立质疑 + 阻断/警告/备注三级处置。强制用于所有架构规划和方案设计（`CLAUDE.md`）

## [2026-05-25] v1 改进第二轮：P0+P1 共 11 项完成

### P0 — 低风险高收益（4/4）

- **fix**: #14 GitHub API 缓存 TTL 5min → 1h，内存缓存重启清空（`app/src/lib/github.ts`）
- **feature**: #3 大目录自动采样 — `_sample_dir_entries()` 函数，MAX_DIR_ENTRIES=500，CRITICAL_FILES 硬编码始终包含，子项目上限 50（`scripts/skill_auditor.py`）
- **fix**: #10 VPN 代理 toast 文案改为中性告知 + localStorage 持久化仅展示一次 + 端口号 group-hover 显示（`app/src/components/layout/StatusBar.tsx`）
- **feature**: #4 扫描动画改进 — 真实进度条"已完成 X/Y 个 Agent" + collector 卡片 + 绿色勾标签；Python 端 progress 消息新增 total_collectors/completed_count 字段；Types 同步（`MainLayout.tsx`, `BriefingPage.tsx`, `types.ts`, `skill_auditor.py`）

### P1 — 核心功能（7/7）

- **feature**: #13 Tier 2 Agent collector 默认不启用 — `TIER2_COLLECTORS` 集合 + load_all(enabled_tier2) 过滤；db.rs 新增 get_config/set_config；python.rs 读 app_config 拼接 --tier2 CLI；PreferencesDialog 重写（invoke get/set_app_config + 4 个独立复选框 + 真持久化）（`collectors/__init__.py`, `db.rs`, `python.rs`, `PreferencesDialog.tsx`, `lib.rs`）
- **feature**: #6 扫描前权限说明 — 新建 `ScanPermissionDialog.tsx`（三行大白话 + 折叠目录详情 + "下次不再显示"）；AppDataContext 拦截 startScan 检查 localStorage；App.tsx 拆分 AppShell 承载对话框（`ScanPermissionDialog.tsx`, `AppDataContext.tsx`, `App.tsx`）
- **feature**: #1 智能推荐衰减 — load_feedback 新增 dismissed_counts 字典；30 天内 dismiss→排除，30-180 天→降优先级，≥3 次→移出，≥180 天→淘汰。纯运行时计算，不跨扫描累积（`scripts/recommend.py`）
- **fix**: #7 GitHub API 指数退避重试 — gh_api() 加 retries=3 参数，403/rate-limit 自动等待 5s→10s→20s 上限 60s（`scripts/common.py`）
- **feature**: #5 完整 macOS 菜单栏 — File/Edit/View/Window/Help 标准结构，Cmd+1/2/3 切换标签，Cmd+R 扫描，Cmd+W 退出；AppDataContext 监听 menu:switch-tab；App.tsx 监听 agentsense:switch-tab（`lib.rs`, `AppDataContext.tsx`, `App.tsx`）
- **verify**: #12 Reddit 情感分析已隔离 — 前端零引用 + Rust 只调 recommend.py + JSON 输出不含 Reddit 数据。代码保留供 v2，无需改动
- **feature**: #8 Onboarding 零步横幅 — OnboardingBanner 组件（三条大白话 + 可关闭），localStorage 计数最多 3 次后永久消失，不替换现有单屏欢迎页（`DiscoverPage.tsx`）

### 编译验证

- **verify**: TypeScript `tsc --noEmit` 零错误，Rust `cargo check` 零错误

### 修改文件汇总

| 层 | 文件 |
|------|------|
| Python | `scripts/skill_auditor.py`, `scripts/recommend.py`, `scripts/collectors/__init__.py`, `scripts/common.py` |
| Rust | `app/src-tauri/src/lib.rs`, `app/src-tauri/src/python.rs`, `app/src-tauri/src/db.rs` |
| TypeScript | `app/src/lib/github.ts`, `app/src/lib/types.ts`, `app/src/contexts/AppDataContext.tsx`, `app/src/App.tsx`, `app/src/components/layout/MainLayout.tsx`, `app/src/components/layout/StatusBar.tsx`, `app/src/components/briefing/BriefingPage.tsx`, `app/src/components/discover/DiscoverPage.tsx`, `app/src/components/settings/PreferencesDialog.tsx`, `app/src/components/settings/ScanPermissionDialog.tsx` (new) |

### P2 — 打磨（2/2，2026-05-25 同日完成）

- **feature**: #9 空状态设计 — 新建共享 `EmptyState.tsx`（icon + title + description + action），BriefingPage idle 时替换 3 个"—"占位卡片，AssetsPage idle/scanning 时替换纯文本提示，DiscoverPage 社区热门内置内容保证永不空（`EmptyState.tsx`, `BriefingPage.tsx`, `AssetsPage.tsx`, `DiscoverPage.tsx`）
- **feature**: #11 数据来源标注 — BehaviorInsightCard 加"信息来源：本地项目文件"（按 insight_type 附加如"从 CLAUDE.md 推断项目用途"），CrossAgentCard 加"信息来源：跨 Agent 技能清单对比"，RecommendEngineCard source 字段大白话化（`DiscoverPage.tsx`）
- **verify**: TypeScript `tsc --noEmit` 零错误

---

## [2026-05-25] Phase 4 前端适配 — 跨 Agent 盲区 + 行为洞察卡片

- **feature**: DiscoverPage 新增 CrossAgentCard 和 BehaviorInsightCard 两种推荐卡片（`app/src/components/discover/DiscoverPage.tsx`）
- **fix**: 删除局部 `RecommendItem` 类型定义，统一用 types.ts 导出，解决类型分裂（`DiscoverPage.tsx`, `app/src/lib/types.ts`）
- **fix**: `RecommendEngineCard` reason 取值路径修正：`item.reason` → `item.evidence?.reason`（`DiscoverPage.tsx`）
- **fix**: handleUndo 接入 Rust 后端 `undo_feedback`，新增 `undoFeedback` context 方法，撤销后同步移除本地 `feedbackHistory`（`app/src/contexts/AppDataContext.tsx`）
- **feature**: CrossAgentCard — 盲区/深度差距双色标签、翠绿/红色技能对比网格、`[MCP] ` 前缀剥离、建议操作按 action 着色（port/discover/equivalent）、展开/折叠、feedback 闭环（`DiscoverPage.tsx`）
- **feature**: BehaviorInsightCard — 4 种 insight_type 独立尾部区域（tool_usage_gap 缺口列表 / unmanaged_project 建议 / file_pattern_anomaly 警告 / activity_classification 仅分类）、置信度图标、活动状态圆点、展开/折叠（`DiscoverPage.tsx`）
- **feature**: DiscoverContext 右侧面板增强 — 统计网格 3→5 列（新增盲区/行为计数）、行为摘要小部件（活跃/近期/冷却/休眠项目数 + top 活动模式），prefer 后端预计算 fallback 前端统计（`app/src/components/layout/MainLayout.tsx`）
- **feature**: EcoDynamics 统计网格 3→5 列（新增跨 Agent 盲区/行为洞察计数），可选链 + `?? "—"` 防御旧版后端（`app/src/components/briefing/BriefingPage.tsx`）
- **feature**: recommend.py meta 新增 `compute_behavior_summary()` + `cross_agent_blind_spots`/`behavior_insights`/`behavior_summary` 字段（`scripts/recommend.py`）
- **types**: 新增 `BehaviorSummary` 接口（`app/src/lib/types.ts`）
- **infra**: TypeScript `tsc --noEmit` 零错误，Vite build 通过（343KB JS + 22KB CSS）

## [2026-05-25] VPN 代理自动检测方案确认

- **strategy**: 确认 AgentSense 加入隐藏 VPN 代理自动检测功能——Rust 后端启动时 TCP 扫描 6 个常用 localhost 端口（Clash Verge:7890 / V2Ray:10808,1080 / Surge:6152 / V2RayN:10809），二次验证走代理请求 GitHub 确认有效，写入 proxy_state.json，Python 层读取并复用。前端绿色圆点图标提示，不设开关。实现量极小~45 行代码（新增 MEMO.md 路线图中优先级）

## [2026-05-25] 精细功能第二轮多 Agent + 红队讨论定案

- **strategy**: 第二轮多 Agent 协同讨论（创意提案 28 项 + 红队评审），确定 v1 功能边界（修改 MEMO.md 路线图中优先级节，新增"保留/修正/砍掉/推迟"完整分类）
- **strategy**: 红队通过 9 项 v1 新增待办：智能推荐衰减、扫描断点续传、大目录采样、扫描动画改进、macOS 完整菜单栏、扫描前权限说明、API 速率调度、Onboarding 3 步引导、空状态设计
- **strategy**: 红队修正 5 项已有设计：VPN 代理检测改为首次透明告知、BehaviorInsightCard 标注"基于本地分析"、Reddit 情感不展示 v1 UI、Tier 2 collector 默认不启用、GitHub 缓存 5min→1h
- **strategy**: 红队确认 v1 设置项上限 8 个（当前 2 个），砍掉 Spotlight/自动定时扫描/导出 PDF/skills.sh 依赖，推迟 Recharts/Cmd+K/系统推送/自定义权重到 v2

---

## [2026-05-25] Cloudflare 域名配置全套完成 + Apple 签名公证说明

- **infra**: agentsense.net 完整配置：DNS（6 条记录）+ CDN 全站代理 + SSL Full (strict) + HTTPS 自动跳转 + DNSSEC + Email Routing（contact@/sponsor@ → Gmail）。API 密钥隔离存放于本地受限目录（不入库）
- **docs**: 新增 MEMO.md "Apple 代码签名 + 公证"子节，解释签名（防伪封条）/公证（Apple 安全扫描）的含义、$99/年 Developer Program 开通流程、各阶段是否需要签名公证的对照表、CI/CD 自动化思路

## [2026-05-25] Phase 2 多 agent 扫描：Tier 2 四 agent collector 就绪

- **feature**: 新增 4 个 Tier 2 agent collector（`scripts/collectors/codebuddy.py` · `trae.py` · `lingma.py` · `comate.py`），均实现 `detect()` / `get_version()` / `collect()` 三函数接口
- **feature**: CodeBuddy（腾讯）— 检测 `~/.codebuddy` 目录，扫描 `~/.codebuddy/skills/` + `.codebuddy/skills/` 项目级，MCP 从 `mcp.json` 读取，版本优先 CLI `codebuddy --version` 回退 npm
- **feature**: Trae Agent（字节）— 检测 `trae-cli` CLI + pip show trae-agent，无全局配置目录（项目级 `trae_config.yaml`），解析 YAML 中 `mcp_servers` 段，扫描 `.agents/skills/` 通用 skill 目录
- **feature**: Lingma 通义灵码（阿里）— 检测 `~/.lingma` 目录，扫描 `~/.lingma/skills/` + `.lingma/skills/`，版本从 `~/.lingma/bin/x.x.x/lingma --version` 获取回退 bin 目录名
- **feature**: Comate 文心快码（百度）— 检测 `~/.comate` 目录或 `zulu --version`（npm `@comate/zulu`），扫描 `~/.comate/skills/` + `.comate/skills/` + `.claude/skills/` 等 6 种项目级目录
- **infra**: 更新 `scripts/collectors/__init__.py`（COLLECTOR_MODULES + _STATIC_IMPORTS 增至 9 个）+ `scripts/agentsense.spec`（hiddenimports 新增 4 个 collector）
- **verify**: 导入验证通过，`skill_auditor.py` 通过 `load_all()` 自动发现全部 9 个 collector，本机检测到 3 个已安装 agent（claude/openclaw/hermes），新 collector 在不存在的 agent 上正确返回 detect=False

## [2026-05-25] Phase 2 项目行为分析：从领域覆盖度升级到行为模式

- **feature**: 新建 `scripts/behavior_analysis.py`（~480 行，零新依赖）——三阶段文件扫描 + 标题驱动 CLAUDE.md 解析 + 6 类活动签名加权分类 + 主领域工具缺口检测
- **feature**: 活动分类体系（6 签名）：quantitative_analysis / content_writing / ecommerce_ops / agent_automation / personal_finance / data_monitoring
- **feature**: 权重修正（经红队讨论）：CLAUDE.md 意图 40% + 文件扩展名 35% + 标记文件 25%（而非原方案的 60/25/15），解决了 .jpg 文件误导分类的问题
- **feature**: 三阶段文件扫描 + 硬上限（MAX_FILES_PER_DIR=200, MAX_TOTAL_FILES=500），某 19,008 个 `.npy` 文件的大型本地数据仓在 0.02s 内完成
- **feature**: 缓存策略——inventory mtime 未变时跳过重跑（二次运行 0.04s vs 首次 0.3s）
- **feature**: 冷启动三级降级——空项目跳过 / 无 CLAUDE.md 标记 unmanaged / 低置信度分类
- **feature**: 洞察类型精简——4 种（activity_classification / tool_usage_gap / unmanaged_project / file_pattern_anomaly），砍掉噪音型的 recency_alert
- **infra**: `recommend.py` 集成——`run()` 中加载 `behavior_analysis.json` 并合并 `behavior_insights` 到输出；Pipeline 全流程：gap_fills(1) + alternatives(4) + trending(32) + cross_agent(9) + behavior(9)
- **verify**: 12 个本地测试项目扫描 → 9 条洞察，7/9 正确分类（覆盖 Agent 自动化、数据监控、电商运营、内容写作、量化研究、财务分析等 6 类样本），2 个 borderline 项目正确标注中等置信度；缓存命中 0.04s

## [2026-05-25] Phase 2 跨 agent 盲区补全：core engine 就绪

- **feature**: 新建 `scripts/cross_agent.py`（~350 行）——跨 agent 盲区检测核心模块，从 `agents[]` per-agent 数据中比较能力覆盖差异，三层匹配过滤（精确名 → Token Jaccard 相似度 → curated 映射），输出 schema 兼容的 RecommendationItem
- **feature**: 领域分类器大幅改进——新增 5 个领域（agent_ops / data_scraping / social_content / finance / verification），覆盖度从 53% 提升至 100%（46 个 skill 全部分类），新增描述回退匹配（仅对名称阶段未匹配的 skill 检查描述中的长关键词）
- **fix**: Hermes collector 全局 skills 按名称去重（修复 gemini-watermark-remover 在 cc 项目中重复出现的问题）
- **infra**: Schema 更新（source/category 新增 cross_agent_gap，visual_style 新增 green_arrow，recommendations 新增 cross_agent_blind_spots 数组，recommendationItem 新增 cross_agent 详情字段）
- **infra**: `scripts/common.py` 新增 `CROSS_AGENT_RESULT_PATH`；`data/curated.yaml` 新增 `cross_agent_mappings` 种子数据（systematic-debugging↔dogfood 等 6 组等价映射）
- **infra**: `recommend.py` 集成——`run()` 中调用 `cross_agent.generate_cross_agent_recommendations()`，结果合并到 `recommendations["cross_agent_blind_spots"]`；`format_markdown_raw()` 新增第四节「跨 Agent 盲区」
- **verify**: 本机 3 agent 实测：9 条真实盲区（Claude→OpenClaw: 文档/设计/电商，Claude→Hermes: 文档/设计/电商，Hermes→Claude: Agent运维/数据采集，Hermes→OpenClaw: Agent运维/数据采集），无误报

## [2026-05-25] agentsense.net 域名注册完成

- **infra**: 通过 Cloudflare Registrar 成功注册 `agentsense.net`，$11.86/年，到期 2027-05-25，开启自动续费。WHOIS 隐私保护已生效（修改 MEMO.md 最后更新行 + GitHub 速查表）

## [2026-05-25] 域名调研与 Cloudflare 全栈方案定案

- **strategy**: 调研 AgentSense 六大后缀——.com（域名贩子）/ .io（Velza LLC 今年1月抢注）/ .ai（多伦多公司）全被占，确认使用 **agentsense.net**（修改 MEMO.md 第七节，新增"域名与网站"子节）
- **strategy**: 域名方案：Cloudflare Registrar $11.86/年（注册续费同价）+ 免费 DNS/CDN/Pages/Email Routing。参照 CC Switch 模式但一步到位（CC Switch 因 .io 不支持而用 Spaceship 注册 + Cloudflare DNS 分开）
- **strategy**: 确认总持有成本 $110.86/年（$99 苹果税 + $11.86 域名，其余全部免费），网站走 Cloudflare Pages + GitHub Releases 分发 DMG

## [2026-05-25] CC Switch 变现模式深度调研

- **strategy**: 深入调研 ccsitch.io 网站、域名（CloudFlare + .io $45-75/年）和完整赞助商体系——确认 21 家赞助商分两层（横幅级 1 家 MiniMax + 表格级 20 家），定价不公开需直接联系作者，保守估计年收入 $5-25 万美元（修改 MEMO.md 第七节变现模式子节，全面重写）
- **strategy**: 确认 CC Switch 本质是"双边市场"——免费工具吸引 79.7K 开发者流量 → 卖给 API 中继商作为精准广告位。每家赞助商带专属追踪链接 + CC Switch 用户专属折扣码
- **strategy**: 梳理对 AgentSense 的 5 条启示：.io 域名低成本、不公开定价灵活性高、赞助商池比 CC Switch 更广（三层金字塔）、关键启动条件是先有用户量

## [2026-05-25] 桌面 App UI 设计：两轮多 Agent + 红队讨论定案

- **strategy**: 两轮多 Agent 协同讨论（UI 架构师 + CC Switch 界面分析 + 红队评审），产出 AgentSense 桌面 App 完整 UI 设计方案（新增 MEMO.md 第七节"桌面 App UI 设计"子节，含布局/配色/冷启动/文案/窗口策略/12 项设计决策红线）
- **strategy**: 确认非对称双栏布局（58:42），水平文字标签导航（简报/资产/发现），无侧边栏。紫色主调（`#7c3aed`）+ 暖纸底色（`#fdfbf7`），浅色优先，刻意差异化于 CC Switch 的橙色+深色
- **strategy**: 确认冷启动策略——社区热门 + 编辑精选（确定性内容，0ms 展示）→ 本机资产全景（扫描完成后）→ 个性化推荐（行为分析完成后）三层渐进式叠加
- **strategy**: 确认窗口行为——1100×750 默认窗口，关闭 = 退出（不进系统托盘），Cmd+, 独立 Preferences 窗口，Dock 右键菜单
- **strategy**: 确认推荐可解释性采用"轻量模式"（首屏标题+一句话理由，详细证据折叠），第一版红线——不做"管理"功能（不编辑/不禁用/不删除），只做发现 + 安装引导
- **strategy**: 实施路线图从通用清单升级为四阶段详细步骤（Phase 1 骨架+冷启动 7 步，Phase 2 核心功能 10 步，Phase 3 打磨+macOS 原生 6 步，Phase 4 构建分发 7 步）（修改 MEMO.md 第十节）
- **docs**: 完整讨论记录写入 `~/.claude/plans/agentsense-dmg-macos-app-peppy-eclipse.md`

## [2026-05-24] CC Switch 完整技术栈调研与文档化

- **strategy**: 深入检查本机安装的 CC Switch v3.15.0（54MB Tauri 2 二进制），确认完整技术栈：后端 Rust/Tauri 2（10 个插件 + axum 代理 + rusqlite）、前端 React 18/TypeScript/Vite 7/Tailwind CSS/Radix UI/shadcn/ui 风格/Framer Motion/Recharts/CodeMirror 6/i18next（修改 MEMO.md 第六节，新增 CC Switch 参考技术栈子节）
- **strategy**: 确认 CC Switch 零遥测验证结果（无 Sentry/Mixpanel/PostHog/GA/Firebase/Umeng），CSP 策略仅 `'self' ipc: http://ipc.localhost https: http:`，唯一外连为 GitHub Releases 更新检查
- **strategy**: 整理 AgentSense 可复用 CC Switch 模式的 6 个环节：Tauri 2 构建配置、DMG 打包流程、自动更新机制、pnpm workspace 结构、Radix UI 组件体系、零上传隐私架构

## [2026-05-24] 项目命名：AgentSense

- **strategy**: 深度搜索 30+ 候选名称，确认 AgentSense 在 GitHub/npm/PyPI 基本干净，域名可用（新增 MEMO.md、SKILL.md、CLAUDE.md、SUMMARY.md、DEVLOG.md、MONETIZATION_MEMO.md 标题更新）

## [2026-05-24] 多 Agent 采集器架构部署

- **feature**: 新建 `scripts/collectors/` 目录，实现 Per-agent Collector + 统一中间格式架构（新建 `__init__.py`、`claude.py`、`openclaw.py`、`hermes.py`、`codex.py`、`opencode.py`）
- **refactor**: `skill_auditor.py` 重构为 collector 驱动，自动检测并扫描所有已安装 agent，输出统一格式 `local_inventory.json`（修改 `skill_auditor.py`）
- **feature**: `pipeline_ai_runner.py` 版本检测升级为多 agent，简报显示所有已安装 agent 版本（修改 `pipeline_ai_runner.py`）
- **feature**: `ai_ecosystem.yaml` 哨兵仓库从 11 个扩展到 12 个，新增 openclaw/openclaw、NousResearch/hermes-agent、anomalyco/opencode，替换 openai/codex-cli→openai/codex（修改 `ai_ecosystem.yaml`）
- **feature**: `discovery.py` GitHub topic 搜索从 4 个扩展到 10 个话题标签
- **docs**: 新建 `decisions/0006-multi-agent-collector-architecture.md`，记录 collector 接口规范（detect/get_version/collect）、统一中间格式、Tier 策略
- **test**: 全量扫描验证——检测到 4 个 agent（claude v2.1.150、hermes v0.12.0、openclaw、codex），12 个哨兵仓库监控正常

## [2026-05-24] 战略讨论：赞助收款与税务合规路径

- **strategy**: 调研 CC Switch 收款方式：Jason Young 个人身份收 20 个赞助商，走自然人代开 + 个体工商户路线，未注册公司
- **strategy**: 确认中国自然人 2026 年可通过电子税务局 APP 代开数电发票，单次上限 ¥10 万，手机三分钟搞定
- **strategy**: 建立分阶段税务路线：月入 <¥3 万→自然人代开、月入 ¥3-10 万→个体工商户核定征收 0.5-1.5%、月入 ¥10 万+→美国 LLC + Stripe
- **strategy**: 确认关键优惠：小规模纳税人月 <¥10 万增值税全免，境外已缴税款可抵免中国个税
- **strategy**: 确认起步阶段不需要注册公司，收入上来了再优化税务
- **docs**: MEMO.md 第七节新增"收款与税务路线"子章节（MEMO.md）

## [2026-05-24] 战略讨论：Skills 取代 SaaS 的"省钱推荐"与扫描范围扩展

- **strategy**: 确认 Skills 取代付费 SaaS 趋势：AI agent 正在取代 50% SaaS（LinkedIn 投资人预测），MCP 已接入 8,000+ SaaS 应用
- **strategy**: 确认"省钱推荐"价值主张：每一条替代推荐附带直接经济利益（"省 ¥XXX"），让用户一看就懂为什么装这个 App
- **strategy**: 确认扫描范围从 GitHub 扩展到全球 Agent 生态：国内 7 个技能商店（扣子/QoderWork/WorkBuddy/MiniMax/智谱/百度/钉钉）+ 海外 skillsmp（6 万 skill）+ 官方仓库
- **strategy**: 确认中国 AI 智能体前十名全部拥有独立 skill 生态，互不相通——跨生态盲区补全是核心差异化
- **docs**: MEMO.md 第八节新增"Skills 取代付费 SaaS"和"扫描范围扩展"两个子章节，模块 1 待实施更新（MEMO.md）

## [2026-05-24] 战略讨论：Skill 生态爆炸与时机验证

- **strategy**: 深度调研验证核心判断：Skill 生态正从"可管理"到"不可管理"的临界点。公开 skill 已达 40,285 个（学术论文），超过 80 个检索即不可靠
- **strategy**: 学术界发现全部验证 ai 项目功能设计：平铺不规模化→需智能推荐、生态同质性→需替代品推荐、无垃圾回收→需升级提醒、供需失衡→需缺口发现
- **strategy**: 确认 Skill 生态未来格局：短期碎片化→中期标准化→长期经验交易市场。在"混乱期"入场占品类心智
- **strategy**: 确认 8 家大模型厂商全部投入 Skill 开发，但无人在做 Skill 发现和推荐——赛道空白双重验证
- **strategy**: 确认时机：刚好踩在 Skill 爆炸曲线从"可管理"到"不可管理"的拐点上
- **docs**: MEMO.md 新增第八节"Skill 生态爆炸与时机验证"，含学术数据、厂商投入表、生态预测、功能对照表（MEMO.md）

## [2026-05-24] 战略讨论：竞争护城河分析

- **strategy**: 建立四层护城河模型：数据积累（时间）、人工精选知识库（认知）、用户行为数据（网络效应）、品牌信任（声誉）
- **strategy**: 确认开源策略：MIT 协议，不怕抄——抄代码的不抄数据、不抄判断、不抄用户
- **strategy**: 确认产品策略：切换成本随使用时间增长（推荐历史、个性化模型、生态快照对比）
- **strategy**: 确认内容策略：占领"agent 生态情报"品类心智
- **strategy**: 确认节奏策略：永远比模仿者快一步——模仿者追昨天，你在跑明天
- **strategy**: 识别真正风险：大厂内置（应对=做深不做广）、已有工具加入（应对=抢品类心智）
- **strategy**: 建立功能决策检查清单：每次功能决策对照四层护城河，判断是加固还是消耗
- **docs**: MEMO.md 新增第八节"竞争护城河与应对策略"（MEMO.md）

## [2026-05-24] 战略讨论：市场验证与赞助商金字塔模型

- **strategy**: 深度市场调研验证核心判断：AI Agent 市场 2026 年 $116 亿、CAGR 43.57%、企业支出一年翻 3.2 倍
- **strategy**: 建立赞助商三层金字塔模型：第一层模型厂商（战略预算，字节 ¥1600 亿/阿里 ¥1000 亿+/Google $1850 亿）、第二层云厂商和 Agent 平台（渠道预算）、第三层 API 中继（利润预算，CC Switch 已验证）
- **strategy**: 确认月活用户 = 三种战略权利（分发权、数据权、入口权），价值远超用户付费
- **strategy**: 确认 Google I/O 2026 宣告"聊天机器人时代结束"，三大厂全部转向 agentic AI
- **strategy**: 确认中国 AI 竞争格局：字节阿里"两强领跑"，春节四家 AI 营销砸 ¥45 亿
- **docs**: MEMO.md 更新赞助商市场三层金字塔模型和市场背景数据（MEMO.md）

## [2026-05-24] 战略讨论：变现路径、合规、技术选型、产品节奏

- **strategy**: 确认产品形态：Tauri 2 桌面 App（React + TS + TailwindCSS + shadcn/ui），Python CLI 引擎保持不变，Rust 后端通过进程调用
- **strategy**: 确认分发方式：GitHub Releases 直接分发（DMG/MSI/deb/rpm/AppImage）+ Homebrew cask，不经过应用商店
- **strategy**: 确认变现模式：免费开源（MIT）+ 赞助商合作，参考 CC Switch 的 20+ 赞助商广告位模式
- **strategy**: 确认两阶段产品路线：第一阶段做情报推荐（赛道空白），第二阶段叠加模型管理（高频入口）
- **strategy**: 确认国内合规路径：软著优先（个人可申请，60 天），ICP 备案视联网情况而定，先海外用户起量
- **strategy**: 竞品调研更新：CC Switch 分析完成，技术栈（Tauri 2 + React + SQLite）、分发（DMG + Homebrew）、变现（赞助商广告位）
- **strategy**: 变现研究：海外 Open Core $10K-100K/月、桌面 App 一次性购买 $2-9、捐赠中位数 <$200/月
- **docs**: MEMO.md 更新产品形态、变现路径、路线图，新增国内合规章节（MEMO.md）
- **docs**: 新建 ADR-0006：两阶段产品策略（decisions/0006-two-phase-product-strategy.md）

## [2026-05-24] 文档体系重构：单文件 → 四层文档体系

- **docs**: 创建四层文档体系（MEMO + DEVLOG + CHANGELOG + decisions/），基于 Common Changelog + ADR + DEVLOG 行业标准（新增 decisions/0001~0005 共 5 个 ADR 文件、DEVLOG.md、CHANGELOG.md）
- **docs**: 精简 MEMO.md，移除已完成功能清单和决策记录表，只保留战略蓝图内容
- **docs**: 更新多个本地项目的文档体系引用和自动更新规则
- **strategy**: MEMO.md 修正产品形态结论：从"放弃桌面管家"更正为"桌面 App 是正确外壳"，V4 结论从"放弃"翻转为"重新评估"
- **strategy**: 竞品调研结论更新：那五款桌面工具是"配置管理器"，我们是"情报顾问"，品类不同赛道空白

## [2026-05-24] MEMO.md 创建

- **docs**: 创建 MEMO.md 作为建设蓝图 + 实时状态板，整合项目定位、四大功能模块、竞品地图、变现路径、决策记录（新建 MEMO.md）
- **docs**: 创建 SUMMARY.md 项目汇总文件

## [2026-05-24] 自进化引擎首次运行

- **feature**: `star_velocity.py` 首次运行，11 个仓库均返回 `insufficient_data`（需要多次积累）
- **feature**: `reddit_sentiment.py` 首次运行，返回 0 篇帖子（可能被限流或无结果）
- **feature**: `discovery.py` 首次运行，候选池为空（首次扫描，后续逐渐积累）
- **feature**: `pipeline_ai_runner.py` full 模式首次集成三大新模块

## [2026-05-24] 第二次生态扫描

- **feature**: Claude Code 本地和 npm 均升级到 2.1.150（`pipeline_ai_runner.py`）
- **feature**: 资产增长到 6 个项目、18 个项目级 skills、5 个 MCP 服务器、22 个全局 skills、14 个全局 plugins（`skill_auditor.py`）
- **feature**: 补齐跨工作区示例 skill 与 MCP 工具扫描样本识别
- **feature**: 空白领域从 3 个减少到 2 个（安全从空白变为基础覆盖）（`recommend.py`）

## [2026-05-22] 自进化引擎开发

- **feature**: 实现 `star_velocity.py`，MAD 算法替代简单百分比阈值，28 天窗口、3.0 阈值（新建）
- **feature**: 实现 `reddit_sentiment.py`，VADER + 投票信号双重情感分析，搜索 3 个子版块、7 天间隔（新建）
- **feature**: 实现 `discovery.py`，三源自动发现：GitHub topic + skills.sh API + Aider 排行榜（新建）
- **feature**: `ai_ecosystem.yaml` 配置新增 star_velocity、reddit、discovery 参数段
- **feature**: `common.py` 新增数据校验函数（检测资产异常下降）

## [2026-05-20] 安全修复

- **security**: API 密钥脱敏，`local_inventory.json` 中密钥替换为 `***`（`skill_auditor.py`）
- **security**: 原子写入文件，防止写入中断导致数据损坏（`common.py`）
- **security**: GitHub API 限流状态可见，`rate_limit_remaining` 输出到日志（`common.py`）
- **security**: 数据有效性校验，资产项目数异常下降时自动警告（`common.py`）

## [2026-05-20] 项目初始化

- **feature**: 实现 `skill_auditor.py`，扫描 6 种目标类型：`.claude/skills/`、`.mcp.json`、CLAUDE.md 引用、全局 skills、全局 plugins、全局 settings.json（新建）
- **feature**: 实现 `pipeline_ai_runner.py`，三种运行模式 batch/trend/full，GitHub release/star 变化追踪（新建）
- **feature**: 实现 `recommend.py`，15 个功能领域分类、四级覆盖度（空白/基础/充分/冗余）、替代品推荐、多维度评分（新建）
- **feature**: 实现 `common.py` 共享模块：路径常量、配置加载、GitHub API（通过 gh CLI）、安全写入（新建）
- **infra**: 创建 `config/ai_ecosystem.yaml`，定义 11 个哨兵仓库、3 个 skill 目录 URL、评分权重
- **infra**: 创建 `data/curated.yaml`，5 条替代品映射 + 8 个精选热门仓库
- **infra**: 创建 `SKILL.md`，注册为 Claude Code `/ai` 命令
- **docs**: 创建 CLAUDE.md 项目指令文件，包含推荐引擎逻辑文档和搜索优先级
- **docs**: 生成首批报告：2026-05-20-ai-briefing.md、2026-05-20-ai-trend.md、security-audit-20260520.md
