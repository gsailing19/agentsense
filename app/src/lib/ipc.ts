// Runtime IPC helpers + safe clipboard + Tauri event subscriptions.
// Never fakes data inside Tauri; only provides an explicit DEV-only preview helper
// when inspecting Vite directly in a standalone browser with `?demo=1`.

import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { ResolvedLocale } from "../contexts/LocaleContext";
import { export_local_backup, preview_local_backup } from "./contract.generated";
import type { BackupAssetItem, BackupExportResult, BackupPreview, ByokConfig, CheckupReport, ContractEventPayload, CuratedRulesInfo, QuarantineRecord } from "./contract.generated";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

export async function subscribeTauriEvent<K extends keyof ContractEventPayload>(
  eventName: K,
  handler: (payload: ContractEventPayload[K]) => void,
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<ContractEventPayload[K]>(eventName, (event) => {
    handler(event.payload);
  });
}

export async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fallback below
  }
  try {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    document.body.appendChild(ta);
    ta.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}

export function isDevPreviewDemoMode(): boolean {
  if (!import.meta.env.DEV || isTauriRuntime()) return false;
  const params = new URLSearchParams(window.location.search);
  return params.get("demo") !== "0";
}

export function buildDevPreviewFixture(locale: ResolvedLocale = "zh"): {
  report: CheckupReport;
  quarantine: QuarantineRecord[];
  byokConfig: ByokConfig;
  rulesInfo: CuratedRulesInfo;
} {
  const zh = locale === "zh";

  const report: CheckupReport = {
    schema_version: "2.0",
    scanned_at: new Date().toISOString(),
    duration_ms: 412,
    scan_root: "~",
    base_score: 75,
    curated_rules_version: "2026.12.06",
    locale,
    scan_errors: [],
    agents: [
      {
        id: "antigravity",
        display_name: "Antigravity",
        display_root: "~/.gemini/config/",
        kind: "mainstream",
        instruction_tokens: 1770,
        skill_meta_tokens: 4764,
        mcp_tokens: 840,
        mcp_count: 2,
        skill_count: 3,
        instruction_files: [
          {
            agent_id: "antigravity",
            path: "~/.gemini/GEMINI.md",
            scope: "global",
            bytes: 4280,
            estimated_tokens: 1770,
          },
        ],
        mcp_servers: [
          {
            id: "ag-mcp-1",
            agent_id: "antigravity",
            name: "cloudflare",
            config_path: "~/.gemini/config/mcp_config.json",
            command: "npx",
            args: ["-y", "@cloudflare/mcp@1.4.2"],
            estimated_tokens: 420,
            has_secret_risk: false,
            unpinned_dynamic: false,
          },
          {
            id: "ag-mcp-2",
            agent_id: "antigravity",
            name: "chrome-devtools",
            config_path: "~/.gemini/config/mcp_config.json",
            command: "npx",
            args: ["-y", "chrome-devtools-mcp@0.12.0"],
            estimated_tokens: 420,
            has_secret_risk: false,
            unpinned_dynamic: false,
          },
        ],
        skills: [
          {
            id: "ag-cf",
            agent_id: "antigravity",
            name: "cloudflare",
            dir_name: "cloudflare",
            description: "Cloudflare official plugin skill suite",
            path: "~/.gemini/config/plugins/cloudflare/skills/cloudflare",
            source_tier: "plugin",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 2145,
            body_bytes: 32900,
            content_hash: "a1b2c3d4",
            trimmable: false,
            status_note: zh ? "官方维护" : "Official",
          },
          {
            id: "ag-gem",
            agent_id: "antigravity",
            name: "gemini-api-dev",
            dir_name: "gemini-api-dev",
            description: "Official Gemini API SDK development skill",
            path: "~/.gemini/config/plugins/gemini-api/skills/gemini-api-dev",
            source_tier: "plugin",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 1219,
            body_bytes: 18400,
            content_hash: "b2c3d4e5",
            trimmable: false,
            status_note: zh ? "官方维护" : "Official",
          },
          {
            id: "ag-core",
            agent_id: "antigravity",
            name: "design",
            dir_name: "design",
            description: "Visual art director and poster studio workflow",
            path: "~/.agents/skills/design",
            source_tier: "shared",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 1400,
            body_bytes: 7600,
            content_hash: "c3d4e5f6",
            trimmable: false,
            status_note: zh ? "跨工具复用" : "Shared",
          },
        ],
      },
      {
        id: "claude",
        display_name: "Claude Code",
        display_root: "~/.claude/",
        kind: "mainstream",
        instruction_tokens: 1985,
        skill_meta_tokens: 4218,
        mcp_tokens: 840,
        mcp_count: 2,
        skill_count: 4,
        instruction_files: [
          {
            agent_id: "claude",
            path: "~/.claude/CLAUDE.md",
            scope: "global",
            bytes: 4920,
            estimated_tokens: 1985,
          },
        ],
        mcp_servers: [
          {
            id: "cc-mcp-1",
            agent_id: "claude",
            name: "legacy-helper",
            config_path: "~/.claude.json",
            command: "node",
            args: ["server.js"],
            estimated_tokens: 420,
            has_secret_risk: true,
            unpinned_dynamic: false,
          },
          {
            id: "cc-mcp-2",
            agent_id: "claude",
            name: "filesystem",
            config_path: "~/.claude.json",
            command: "npx",
            args: ["-y", "@modelcontextprotocol/server-filesystem@0.6.2", "~/Projects"],
            estimated_tokens: 420,
            has_secret_risk: false,
            unpinned_dynamic: false,
          },
        ],
        skills: [
          {
            id: "cc-cf",
            agent_id: "claude",
            name: "cloudflare",
            dir_name: "cloudflare",
            description: "Loose copy of cloudflare skill",
            path: "~/.claude/skills/cloudflare",
            source_tier: "user",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 1620,
            body_bytes: 9011,
            content_hash: "old11111",
            trimmable: true,
            status_note: zh ? "已有本机官方插件" : "Official plugin installed",
            prescription_id: "rx-upg02-curated-cloudflare",
          },
          {
            id: "cc-pdf",
            agent_id: "claude",
            name: "pdf",
            dir_name: "pdf",
            description: "Community PDF extraction and form skill",
            path: "~/.claude/skills/pdf",
            source_tier: "user",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 320,
            body_bytes: 4820,
            content_hash: "pdf11111",
            trimmable: true,
            status_note: zh ? "有官方维护版" : "Official version available",
            prescription_id: "rx-upg01-anthropic-pdf",
          },
          {
            id: "cc-sec",
            agent_id: "claude",
            name: "security-check",
            dir_name: "security-check",
            description: "Oversized manual security review checklist",
            path: "~/.claude/skills/security-check",
            source_tier: "user",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 580,
            body_bytes: 42036,
            content_hash: "sec99999",
            trimmable: true,
            status_note: zh ? "正文超 12 KB" : "Body > 12 KB",
            prescription_id: "rx-tok02-cc-sec",
          },
          {
            id: "cc-core",
            agent_id: "claude",
            name: "code-review",
            dir_name: "code-review",
            description: "Structured pull request review guide",
            path: "~/.agents/skills/code-review",
            source_tier: "shared",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 1698,
            body_bytes: 3400,
            content_hash: "cr000001",
            trimmable: false,
            status_note: zh ? "跨工具复用" : "Shared",
          },
        ],
      },
      {
        id: "codex",
        display_name: "Codex",
        display_root: "~/.codex/",
        kind: "mainstream",
        instruction_tokens: 1450,
        skill_meta_tokens: 2221,
        mcp_tokens: 420,
        mcp_count: 1,
        skill_count: 2,
        instruction_files: [
          {
            agent_id: "codex",
            path: "~/.codex/AGENTS.md",
            scope: "global",
            bytes: 3600,
            estimated_tokens: 1450,
          },
        ],
        mcp_servers: [
          {
            id: "cx-mcp-1",
            agent_id: "codex",
            name: "github",
            config_path: "~/.codex/config.toml",
            command: "npx",
            args: ["-y", "@modelcontextprotocol/server-github@0.6.2"],
            estimated_tokens: 420,
            has_secret_risk: false,
            unpinned_dynamic: false,
          },
        ],
        skills: [
          {
            id: "cx-cf",
            agent_id: "codex",
            name: "cloudflare",
            dir_name: "cloudflare",
            description: "Loose Cloudflare workers copy",
            path: "~/.codex/skills/cloudflare",
            source_tier: "user",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 1248,
            body_bytes: 8400,
            content_hash: "old22222",
            trimmable: true,
            status_note: zh ? "已有本机官方插件" : "Official plugin installed",
            prescription_id: "rx-upg02-curated-cloudflare",
          },
          {
            id: "cx-core",
            agent_id: "codex",
            name: "rust-audit",
            dir_name: "rust-audit",
            description: "Cargo workspace safety & benchmark helper",
            path: "~/.agents/skills/rust-audit",
            source_tier: "shared",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 973,
            body_bytes: 4120,
            content_hash: "rs123456",
            trimmable: false,
            status_note: zh ? "跨工具复用" : "Shared",
          },
        ],
      },
      {
        id: "grok",
        display_name: "Grok Build",
        display_root: "~/.grok/",
        kind: "mainstream",
        instruction_tokens: 680,
        skill_meta_tokens: 540,
        mcp_tokens: 420,
        mcp_count: 1,
        skill_count: 1,
        instruction_files: [],
        mcp_servers: [
          {
            id: "gb-mcp-1",
            agent_id: "grok",
            name: "x-docs",
            config_path: "~/.grok/config.toml",
            command: "uvx",
            args: ["x-docs-mcp==1.2.0"],
            estimated_tokens: 420,
            has_secret_risk: false,
            unpinned_dynamic: false,
          },
        ],
        skills: [
          {
            id: "gb-core",
            agent_id: "grok",
            name: "grok-workflow",
            dir_name: "grok-workflow",
            description: "Lightweight Grok Build repo helper",
            path: "~/.grok/skills/grok-workflow",
            source_tier: "user",
            scope: "global",
            is_symlink: false,
            symlink_broken: false,
            meta_tokens: 540,
            body_bytes: 2850,
            content_hash: "gb000001",
            trimmable: false,
            status_note: zh ? "正常" : "Healthy",
          },
        ],
      },
    ],
    prescriptions: [
      {
        id: "rx-sec01-mcp-claude-demo",
        rule_id: "SEC-01",
        category: "danger",
        severity: "high",
        kind_label: zh ? "安全" : "Security",
        source: "static_rule",
        title: zh
          ? "Claude Code 的 MCP 配置含明文密钥 OPENAI_API_KEY"
          : "Plaintext secret OPENAI_API_KEY in Claude Code MCP config",
        eli5: zh
          ? "明文密钥（指纹 sk-p***）在同步或分享配置时容易泄露，建议改为环境变量并轮换旧密钥。"
          : "A hardcoded secret (sk-p***) can leak when syncing or sharing configs. Move it to an environment variable and rotate the key.",
        agents: ["Claude Code"],
        impact_text: zh ? "高风险" : "High risk",
        impact_tone: "risk",
        score_gain: 8,
        token_save: 0,
        affected_skill_ids: [],
        target_paths: ["~/.claude.json"],
        tech_detail: zh
          ? "规则: SEC-01\n文件: ~/.claude.json\n- 服务 legacy-helper: 键 OPENAI_API_KEY (指纹 sk-p***，全文已脱敏)"
          : "Rule: SEC-01\nFile: ~/.claude.json\n- Server legacy-helper: key OPENAI_API_KEY (fingerprint sk-p***, value redacted)",
        primary_action: {
          action_type: "reveal",
          label: zh ? "显示文件" : "Reveal File",
          target_paths: ["~/.claude.json"],
        },
        secondary_action: {
          action_type: "copy",
          label: zh ? "复制建议" : "Copy Fix",
          copy_text: zh
            ? "将 ~/.claude.json 中的明文键 OPENAI_API_KEY 改为 ${OPENAI_API_KEY} 并轮换旧密钥。"
            : "Replace plaintext OPENAI_API_KEY in ~/.claude.json with ${OPENAI_API_KEY}, then rotate the key.",
          target_paths: [],
        },
      },
      {
        id: "rx-upg02-curated-cloudflare",
        rule_id: "UPG-02",
        category: "upgrade",
        severity: "medium",
        kind_label: zh ? "升级" : "Upgrade",
        source: "curated_upgrade",
        title: zh
          ? "Cloudflare 有 2 份旧副本，已装 Cloudflare 官方插件集"
          : "2 loose Cloudflare copies already covered by Cloudflare Official Plugin",
        eli5: zh
          ? "Claude Code、Codex 已装官方自动维护版，停用这 2 份手动拷贝可避免版本过时，每轮省 2,868 Token。"
          : "Claude Code, Codex already have the maintained official plugin. Disabling these 2 manual copies saves 2,868 tokens per turn and prevents stale overrides.",
        agents: ["Claude Code", "Codex"],
        impact_text: zh ? "省 2,868 tok" : "Save 2,868 tok",
        impact_tone: "upgrade",
        score_gain: 8,
        token_save: 2868,
        affected_skill_ids: ["cc-cf", "cx-cf"],
        target_paths: ["~/.claude/skills/cloudflare", "~/.codex/skills/cloudflare"],
        tech_detail: zh
          ? "规则: UPG-02（同 AI Agent 已安装官方插件 Cloudflare 官方插件集）\n待停用副本:\n- [Claude Code] ~/.claude/skills/cloudflare\n- [Codex] ~/.codex/skills/cloudflare\n停用后移至 ~/.agentsense/quarantine/，随时可还原"
          : "Rule: UPG-02 (Official Cloudflare plugin installed)\nCopies to disable:\n- [Claude Code] ~/.claude/skills/cloudflare\n- [Codex] ~/.codex/skills/cloudflare\nMoves atomically to ~/.agentsense/quarantine/ with instant restore.",
        diagram: {
          grid_compact: false,
          left_label: zh ? "旧副本 2 项 · 17 KB" : "2 old copies · 17 KB",
          right_title: zh ? "Cloudflare 官方插件集" : "Cloudflare Official Plugin",
          right_meta: zh ? "32 KB · 官方维护" : "32 KB · Official",
        },
        primary_action: {
          action_type: "quarantine",
          label: zh ? "停用 2 项" : "Disable 2 copies",
          target_paths: ["~/.claude/skills/cloudflare", "~/.codex/skills/cloudflare"],
        },
        secondary_action: {
          action_type: "reveal",
          label: zh ? "打开位置" : "Reveal",
          target_paths: ["~/.claude/skills/cloudflare"],
        },
      },
      {
        id: "rx-upg01-anthropic-pdf",
        rule_id: "UPG-01",
        category: "upgrade",
        severity: "medium",
        kind_label: zh ? "升级" : "Upgrade",
        source: "curated_upgrade",
        title: zh
          ? "pdf 可替换为 anthropics/skills · pdf"
          : "Upgrade pdf to anthropics/skills · pdf",
        eli5: zh
          ? "Anthropic 官方现已持续维护正式版 PDF 技能，复杂表格与表单处理更稳定。复制命令安装后即可停用旧版。"
          : "Anthropic maintains an official PDF skill with reliable table and form handling. Switch to it and disable the standalone copy.",
        agents: ["Claude Code"],
        impact_text: zh ? "省 320 tok" : "Save 320 tok",
        impact_tone: "upgrade",
        score_gain: 4,
        token_save: 320,
        affected_skill_ids: ["cc-pdf"],
        target_paths: ["~/.claude/skills/pdf"],
        tech_detail: zh
          ? "规则: UPG-01（规则表 v2026.12.06）\n旧路径: ~/.claude/skills/pdf\n安装命令: claude plugin install pdf@anthropic-agent-skills"
          : "Rule: UPG-01 (Registry v2026.12.06)\nLegacy paths: ~/.claude/skills/pdf\nInstall command: claude plugin install pdf@anthropic-agent-skills",
        diagram: {
          grid_compact: false,
          left_label: zh ? "旧版 pdf · 4.7 KB" : "Legacy pdf · 4.7 KB",
          right_title: "anthropics/skills · pdf",
          right_meta: zh ? "Anthropic 官方维护" : "Official by Anthropic",
        },
        primary_action: {
          action_type: "copy",
          label: zh ? "复制命令" : "Copy Command",
          copy_text: "claude plugin install pdf@anthropic-agent-skills",
          target_paths: [],
        },
        secondary_action: {
          action_type: "quarantine",
          label: zh ? "停用旧版" : "Disable Old",
          target_paths: ["~/.claude/skills/pdf"],
        },
      },
      {
        id: "rx-tok02-cc-sec",
        rule_id: "TOK-02",
        category: "prune",
        severity: "info",
        kind_label: zh ? "过长" : "Oversized",
        source: "static_rule",
        title: zh
          ? "security-check 正文达 41 KB（超过 12 KB）"
          : "security-check SKILL.md is 41 KB (over 12 KB)",
        eli5: zh
          ? "触发后会占用较多上下文并拖慢回复，不常用可先移入隔离区，需要时随时还原。"
          : "Loads a large prompt body whenever triggered. Quarantine it if rarely used—you can restore it anytime.",
        agents: ["Claude Code"],
        impact_text: zh ? "省 580 tok" : "Save 580 tok",
        impact_tone: "save",
        score_gain: 3,
        token_save: 580,
        affected_skill_ids: ["cc-sec"],
        target_paths: ["~/.claude/skills/security-check"],
        tech_detail: zh
          ? "规则: TOK-02（SKILL.md > 12 KB）\n路径: ~/.claude/skills/security-check/SKILL.md (42,036 bytes)"
          : "Rule: TOK-02 (SKILL.md > 12 KB)\nPath: ~/.claude/skills/security-check/SKILL.md (42,036 bytes)",
        primary_action: {
          action_type: "quarantine",
          label: zh ? "移入隔离区" : "Quarantine",
          target_paths: ["~/.claude/skills/security-check"],
        },
        secondary_action: {
          action_type: "reveal",
          label: zh ? "打开位置" : "Reveal",
          target_paths: ["~/.claude/skills/security-check"],
        },
      },
    ],
  };

  const quarantine: QuarantineRecord[] = [
    {
      id: "q-preview-seed",
      display_name: "old-web-scraper",
      agent_name: "Claude Code",
      original_paths: ["~/.claude/skills/old-web-scraper"],
      quarantined_paths: ["~/.agentsense/quarantine/q-preview-seed/00-old-web-scraper"],
      skill_ids: [],
      saved_tokens: 410,
      quarantined_at: new Date(Date.now() - 3 * 3600_000).toISOString(),
    },
  ];

  const byokConfig: ByokConfig = {
    enabled: false,
    provider: "xai",
    model: "grok-4-1-fast",
    endpoint: "https://api.x.ai/v1",
    has_api_key: false,
  };

  const rulesInfo: CuratedRulesInfo = {
    version: "2026.12.06",
    mapping_count: 7,
    static_rule_count: 12,
    source: "builtin",
  };

  return { report, quarantine, byokConfig, rulesInfo };
}

function backupBasename(rawPath: string): string {
  const parts = rawPath.replace(/\\/g, "/").split("/");
  return parts[parts.length - 1] || "file";
}

export function buildDevBackupPreview(): BackupPreview {
  const { report } = buildDevPreviewFixture("zh");
  const assets: BackupAssetItem[] = [];
  const seenSources = new Set<string>();
  let redactedSecretCount = 0;

  const pushAsset = (item: Omit<BackupAssetItem, "id">) => {
    if (seenSources.has(item.source_path)) return;
    seenSources.add(item.source_path);
    assets.push({ id: `dev-asset-${assets.length + 1}`, ...item });
  };

  for (const agent of report.agents) {
    for (const instruction of agent.instruction_files) {
      pushAsset({
        kind: "instruction",
        agent_id: agent.id,
        display_name: agent.display_name,
        source_path: instruction.path,
        archive_path: `agents/${agent.id}/instruction/${backupBasename(instruction.path)}`,
        bytes: instruction.bytes,
        estimated_tokens: instruction.estimated_tokens,
        redacted: false,
      });
    }
    for (const skill of agent.skills) {
      pushAsset({
        kind: "skill",
        agent_id: agent.id,
        display_name: agent.display_name,
        source_path: skill.path,
        archive_path: `agents/${agent.id}/skill/${skill.dir_name}`,
        bytes: skill.body_bytes,
        estimated_tokens: skill.meta_tokens,
        redacted: false,
      });
    }
    const seenConfigs = new Set<string>();
    for (const server of agent.mcp_servers) {
      if (seenConfigs.has(server.config_path)) continue;
      seenConfigs.add(server.config_path);
      const redacted = agent.mcp_servers.some(
        (item) => item.config_path === server.config_path && item.has_secret_risk,
      );
      if (redacted) redactedSecretCount += 1;
      pushAsset({
        kind: "mcp_config",
        agent_id: agent.id,
        display_name: agent.display_name,
        source_path: server.config_path,
        archive_path: `agents/${agent.id}/mcp_config/${backupBasename(server.config_path)}`,
        bytes: redacted ? 3180 : 1260,
        estimated_tokens: server.estimated_tokens,
        redacted,
      });
    }
  }

  const totalBytes = assets.reduce((sum, asset) => sum + asset.bytes, 0);
  const agentCount = new Set(assets.map((asset) => asset.agent_id)).size;
  const archiveName = "AgentSense-Backup-20261220-105200.zip";

  return {
    generated_at: "2026-12-20T10:52:00+08:00",
    archive_name: archiveName,
    target_dir: "~/Downloads",
    suggested_path: `~/Downloads/${archiveName}`,
    agent_count: agentCount,
    asset_count: assets.length,
    file_count: assets.length,
    total_bytes: totalBytes,
    redacted_secret_count: redactedSecretCount,
    assets,
    excluded: [],
  };
}

function buildDevBackupExportResult(preview: BackupPreview): BackupExportResult {
  const mockSha = Array.from(
    { length: 64 },
    (_, index) => "0123456789abcdef"[(index * 7 + 3) % 16],
  ).join("");
  return {
    archive_name: preview.archive_name,
    archive_path: preview.suggested_path,
    asset_count: preview.asset_count,
    file_count: preview.file_count,
    bytes: Math.max(2048, Math.round(preview.total_bytes * 0.55)),
    sha256: mockSha,
    redacted_secret_count: preview.redacted_secret_count,
    exported_at: "2026-12-20T10:52:04+08:00",
  };
}

export function buildDevExportedBackup(): BackupExportResult {
  return buildDevBackupExportResult(buildDevBackupPreview());
}

export async function previewLocalBackup(): Promise<BackupPreview> {
  if (!isTauriRuntime()) {
    return buildDevBackupPreview();
  }
  return preview_local_backup();
}

export async function exportLocalBackup(): Promise<BackupExportResult> {
  if (!isTauriRuntime()) {
    return buildDevBackupExportResult(buildDevBackupPreview());
  }
  return export_local_backup();
}
