// Single Source of Truth (SSOT) pure metrics aggregator for AgentSense v2.
// All sidebar counters, headline numbers, Figure 1 chart segments, Agent bills,
// Quarantine savings, and Export Markdown report derive strictly from this module.

import type { ResolvedLocale } from "../contexts/LocaleContext";
import type { AgentBill, BackupPreview, ByokDiagnosisResult, CheckupReport, McpBillItem, PrescriptionItem, QuarantineRecord, SkillBillItem } from "./contract.generated";

export type PortabilityFindingKind =
  | "secret_risk"
  | "unpinned_dynamic"
  | "hardcoded_path"
  | "broken_symlink"
  | "siloed_skill";

export interface PortabilityFinding {
  id: string;
  kind: PortabilityFindingKind;
  ruleId: string;
  category: "danger" | "warning" | "prune";
  count: number;
  penalty: number;
  kindLabelZh: string;
  kindLabelEn: string;
  titleZh: string;
  titleEn: string;
  metaZh: string;
  metaEn: string;
  eli5Zh: string;
  eli5En: string;
  detailZh: string;
  detailEn: string;
  impactZh: string;
  impactEn: string;
  actionType: "reveal" | "copy";
  actionLabelZh: string;
  actionLabelEn: string;
  copyTextZh?: string;
  copyTextEn?: string;
  targetPaths: string[];
}

export interface PortabilityMetrics {
  score: number;
  issueCount: number;
  sharedSkillCount: number;
  userSkillCount: number;
  brokenSymlinkCount: number;
  unpinnedMcpCount: number;
  secretRiskCount: number;
  hardcodedPathCount: number;
  backupAssetCount: number;
  backupTextBytes: number;
  archiveCount: number;
  archiveBytes: number;
  redactedCount: number;
  excludedCount: number;
  suggestedPath: string | null;
  findings: PortabilityFinding[];
}

export interface ComputedAgentMetrics {
  bill: AgentBill;
  liveSkills: SkillBillItem[];
  keepTokens: number;
  mcpTokens: number;
  trimTokens: number;
  totalTokens: number;
  liveSkillCount: number;
  mcpCount: number;
}

export interface CheckupMetrics {
  agents: ComputedAgentMetrics[];
  activeRx: PrescriptionItem[];
  resolvedCount: number;
  totalTokens: number;
  totalTrim: number;
  trimPct: string;
  totalSkills: number;
  totalMcp: number;
  realizedTrim: number;
  allQuarantineSaved: number;
  baseScore: number;
  score: number;
  targetScore: number;
  counts: {
    all: number;
    danger: number;
    upgrade: number;
    prune: number;
  };
  portability: PortabilityMetrics;
}

/**
 * Identical integer saturating health-score formula as Rust `auditor.rs`:
 * rawPenalty == 0 => 100, typical clutter (~30) => 70, heavy host (~140) => 43.
 */
export function computeScoreFromPenalty(rawPenalty: number): number {
  if (rawPenalty <= 0) return 100;
  const denom = rawPenalty + 45;
  const curved = Math.floor((75 * rawPenalty + Math.floor(denom / 2)) / denom);
  return Math.max(20, Math.min(100, 100 - curved));
}

export function formatTokens(n: number): string {
  return Math.round(n).toLocaleString("en-US");
}

export function formatKb(bytes: number): string {
  const kb = bytes / 1024;
  return kb >= 10 ? `${Math.round(kb)} KB` : `${kb.toFixed(1)} KB`;
}

export function formatScanTime(iso: string): string {
  try {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    const pad = (v: number) => String(v).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  } catch {
    return iso;
  }
}

export function shortenHomePath(raw: string): string {
  return raw.replace(/^\/(?:Users|home)\/[^/]+/, "~").replace(/^[A-Za-z]:\\Users\\[^\\]+/, "~");
}

const HARDCODED_PATH_RE = /(^|[\s="'])(~\/|\/Users\/|\/home\/|\/root\/|[A-Za-z]:\\)/;

function isHardcodedPathArg(arg: string): boolean {
  return HARDCODED_PATH_RE.test(arg);
}

function uniqueStrings(values: string[]): string[] {
  return Array.from(new Set(values.filter((value) => value.trim() !== "")));
}

function ensurePinnedSpec(spec: string): string {
  const atVersion = (name: string): string => `${name}@<version>`;
  if (spec.startsWith("@")) {
    const slash = spec.indexOf("/");
    if (slash > 0) {
      const scope = spec.slice(0, slash);
      const rest = spec.slice(slash + 1);
      const at = rest.indexOf("@");
      const pkg = at >= 0 ? rest.slice(0, at) : rest;
      return atVersion(`${scope}/${pkg}`);
    }
  }
  const at = spec.indexOf("@");
  const pkg = at > 0 ? spec.slice(0, at) : spec;
  return atVersion(pkg);
}

function suggestPinnedMcpCommand(mcp: McpBillItem): string {
  const args = [...mcp.args];
  for (let i = 0; i < args.length; i += 1) {
    const arg = args[i];
    if (arg === "--from" || arg === "-p" || arg === "--package") {
      if (i + 1 < args.length) args[i + 1] = ensurePinnedSpec(args[i + 1]);
      return `${mcp.command} ${args.join(" ")}`.trim();
    }
    if (arg.startsWith("--from=") || arg.startsWith("--package=")) {
      const eq = arg.indexOf("=");
      args[i] = `${arg.slice(0, eq + 1)}${ensurePinnedSpec(arg.slice(eq + 1))}`;
      return `${mcp.command} ${args.join(" ")}`.trim();
    }
    if (arg.startsWith("-")) continue;
    args[i] = ensurePinnedSpec(arg);
    break;
  }
  return `${mcp.command} ${args.join(" ")}`.trim();
}

function emptyPortability(): PortabilityMetrics {
  return {
    score: 100,
    issueCount: 0,
    sharedSkillCount: 0,
    userSkillCount: 0,
    brokenSymlinkCount: 0,
    unpinnedMcpCount: 0,
    secretRiskCount: 0,
    hardcodedPathCount: 0,
    backupAssetCount: 0,
    backupTextBytes: 0,
    archiveCount: 0,
    archiveBytes: 0,
    redactedCount: 0,
    excludedCount: 0,
    suggestedPath: null,
    findings: [],
  };
}

export function formatTimeShort(iso: string, locale: ResolvedLocale = "zh"): string {
  const zh = locale === "zh";
  try {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    const now = new Date();
    const diffMs = now.getTime() - d.getTime();
    if (diffMs >= 0 && diffMs < 60_000) return zh ? "刚刚" : "Just now";
    if (diffMs >= 0 && diffMs < 3_600_000) {
      const mins = Math.floor(diffMs / 60_000);
      return zh ? `${mins} 分钟前` : `${mins}m ago`;
    }
    const hh = String(d.getHours()).padStart(2, "0");
    const mm = String(d.getMinutes()).padStart(2, "0");
    if (d.toDateString() === now.toDateString()) {
      return zh ? `今天 ${hh}:${mm}` : `Today ${hh}:${mm}`;
    }
    return `${d.getMonth() + 1}/${d.getDate()} ${hh}:${mm}`;
  } catch {
    return iso;
  }
}

function isPrescriptionQuarantined(
  rx: PrescriptionItem,
  quarantinedRxIds: Set<string>,
  quarantinedSkillIds: Set<string>,
  quarantinedOrigPaths: Set<string>,
): boolean {
  if (quarantinedRxIds.has(rx.id)) return true;
  if (rx.affected_skill_ids.length > 0) {
    return rx.affected_skill_ids.every((sid) => quarantinedSkillIds.has(sid));
  }
  const canQuarantine =
    rx.primary_action.action_type === "quarantine" ||
    rx.secondary_action?.action_type === "quarantine";
  if (canQuarantine && rx.target_paths.length > 0) {
    return rx.target_paths.every((p) => quarantinedOrigPaths.has(p));
  }
  return false;
}

export function computeCheckupMetrics(
  report: CheckupReport | null,
  quarantine: QuarantineRecord[],
  byokDiagnosis: ByokDiagnosisResult | null,
  byokEnabled: boolean,
  backupPreview: BackupPreview | null = null,
): CheckupMetrics {
  const allQuarantineSaved = quarantine.reduce((sum, q) => sum + Math.max(0, q.saved_tokens), 0);

  if (!report) {
    return {
      agents: [],
      activeRx: [],
      resolvedCount: 0,
      totalTokens: 0,
      totalTrim: 0,
      trimPct: "0.0",
      totalSkills: 0,
      totalMcp: 0,
      realizedTrim: 0,
      allQuarantineSaved,
      baseScore: 100,
      score: 100,
      targetScore: 100,
      counts: { all: 0, danger: 0, upgrade: 0, prune: 0 },
      portability: emptyPortability(),
    };
  }

  const quarantinedSkillIds = new Set<string>();
  const quarantinedRxIds = new Set<string>();
  const quarantinedOrigPaths = new Set<string>();
  for (const q of quarantine) {
    if (q.prescription_id) quarantinedRxIds.add(q.prescription_id);
    for (const sid of q.skill_ids) quarantinedSkillIds.add(sid);
    for (const p of q.original_paths) quarantinedOrigPaths.add(p);
  }

  // Merge static prescriptions + optional BYOK semantic prescriptions
  const combinedRx: PrescriptionItem[] = [...report.prescriptions];
  const staticClaimedSkills = new Set<string>();
  for (const ag of report.agents) {
    for (const s of ag.skills) {
      if (s.trimmable) staticClaimedSkills.add(s.id);
    }
  }

  const byokTrimSkillIds = new Set<string>();
  if (byokEnabled && byokDiagnosis) {
    for (const aiRx of byokDiagnosis.prescriptions) {
      combinedRx.push(aiRx);
      for (const sid of aiRx.affected_skill_ids) {
        if (!staticClaimedSkills.has(sid)) {
          byokTrimSkillIds.add(sid);
        }
      }
    }
  }

  const activeRx: PrescriptionItem[] = [];
  let resolvedCount = 0;
  for (const rx of combinedRx) {
    if (
      isPrescriptionQuarantined(
        rx,
        quarantinedRxIds,
        quarantinedSkillIds,
        quarantinedOrigPaths,
      )
    ) {
      resolvedCount += 1;
    } else {
      activeRx.push(rx);
    }
  }

  const agents: ComputedAgentMetrics[] = report.agents
    .map((bill) => {
      const liveSkills = bill.skills.filter(
        (s) => !quarantinedSkillIds.has(s.id) && !quarantinedOrigPaths.has(s.path),
      );
      let trimTokens = 0;
      let keepSkillTokens = 0;
      for (const s of liveSkills) {
        const isTrim = s.trimmable || byokTrimSkillIds.has(s.id);
        if (isTrim) {
          trimTokens += s.meta_tokens;
        } else {
          keepSkillTokens += s.meta_tokens;
        }
      }
      const keepTokens = bill.instruction_tokens + keepSkillTokens;
      const totalTokens = keepTokens + bill.mcp_tokens + trimTokens;
      return {
        bill,
        liveSkills,
        keepTokens,
        mcpTokens: bill.mcp_tokens,
        trimTokens,
        totalTokens,
        liveSkillCount: liveSkills.length,
        mcpCount: bill.mcp_count,
      };
    })
    .sort((a, b) => b.totalTokens - a.totalTokens || a.bill.id.localeCompare(b.bill.id));

  const totalTokens = agents.reduce((sum, a) => sum + a.totalTokens, 0);
  const totalTrim = agents.reduce((sum, a) => sum + a.trimTokens, 0);
  const totalSkills = agents.reduce((sum, a) => sum + a.liveSkillCount, 0);
  const totalMcp = agents.reduce((sum, a) => sum + a.mcpCount, 0);

  const reportRxIdSet = new Set(combinedRx.map((r) => r.id));
  const realizedTrim = quarantine
    .filter((q) => q.prescription_id && reportRxIdSet.has(q.prescription_id))
    .reduce((sum, q) => sum + Math.max(0, q.saved_tokens), 0);

  const activePenalty = activeRx.reduce((sum, r) => sum + Math.max(0, r.score_gain), 0);
  const score = computeScoreFromPenalty(activePenalty);

  // Projected score if user resolves every actionable/quarantable item
  const residualPenalty = activeRx
    .filter(
      (r) =>
        r.primary_action.action_type !== "quarantine" &&
        r.secondary_action?.action_type !== "quarantine" &&
        r.category === "danger",
    )
    .reduce((sum, r) => sum + Math.max(0, Math.floor(r.score_gain / 2)), 0);
  const targetScore = Math.max(score, computeScoreFromPenalty(residualPenalty));

  const trimPct = totalTokens > 0 ? ((totalTrim / totalTokens) * 100).toFixed(1) : "0.0";

  const counts = {
    all: activeRx.length,
    danger: activeRx.filter((r) => r.category === "danger").length,
    upgrade: activeRx.filter((r) => r.category === "upgrade").length,
    prune: activeRx.filter((r) => r.category === "prune").length,
  };

  // ---- v0.3 Portability & Safe Backup (SSOT) ----
  // Strictly derived from post-quarantine live agents + active prescriptions.
  const instructions = agents.flatMap((a) => a.bill.instruction_files);
  const liveSkills = agents.flatMap((a) =>
    a.liveSkills.map((skill) => ({ agent: a.bill, skill })),
  );
  const mcpServers = agents.flatMap((a) =>
    a.bill.mcp_servers.map((mcp) => ({ agent: a.bill, mcp })),
  );

  const sharedSkillCount = liveSkills.filter(
    ({ skill }) => skill.source_tier === "shared",
  ).length;
  const userSkills = liveSkills.filter(
    ({ skill }) =>
      skill.source_tier === "user" &&
      !skill.trimmable &&
      !skill.path.replace(/\\/g, "/").includes("/.agents/skills/"),
  );
  const brokenSkills = liveSkills.filter(({ skill }) => skill.symlink_broken);
  const unpinnedMcps = mcpServers.filter(({ mcp }) => mcp.unpinned_dynamic);
  const hardcodedMcps = mcpServers.filter(({ mcp }) =>
    mcp.args.some((arg) => isHardcodedPathArg(arg)),
  );
  const secretRx = activeRx.filter((rx) => rx.rule_id === "SEC-01");

  const userSkillCount = userSkills.length;
  const brokenSymlinkCount = brokenSkills.length;
  const unpinnedMcpCount = unpinnedMcps.length;
  const hardcodedPathCount = hardcodedMcps.length;
  const secretRiskCount = secretRx.length;

  const rawPenalty =
    userSkillCount * 4 +
    brokenSymlinkCount * 10 +
    unpinnedMcpCount * 8 +
    secretRiskCount * 12 +
    hardcodedPathCount * 6;
  const portabilityScore = Math.max(0, 100 - Math.min(100, rawPenalty));

  const findings: PortabilityFinding[] = [];

  if (secretRiskCount > 0) {
    const paths = uniqueStrings(secretRx.flatMap((rx) => rx.target_paths));
    const agentNames = uniqueStrings(secretRx.flatMap((rx) => rx.agents));
    const detail = secretRx
      .map((rx) => `[${rx.agents.join(" / ") || "AI Agent"}] ${rx.title}\n${rx.tech_detail}`)
      .join("\n\n");
    findings.push({
      id: "portability-secret-risk",
      kind: "secret_risk",
      ruleId: "SEC-01",
      category: "danger",
      count: secretRiskCount,
      penalty: secretRiskCount * 12,
      kindLabelZh: "安全脱敏",
      kindLabelEn: "Secret risk",
      titleZh: `${secretRiskCount} 处明文密码直接写死在配置文件里`,
      titleEn: `${secretRiskCount} plaintext ${secretRiskCount === 1 ? "secret" : "secrets"} hardcoded in configs`,
      metaZh: `${agentNames.join("、") || "本机配置"} · 共 ${secretRiskCount} 处疑似 API 密钥`,
      metaEn: `${agentNames.join(", ") || "Local configs"} · ${secretRiskCount} suspected API ${secretRiskCount === 1 ? "key" : "keys"}`,
      eli5Zh:
        "密码明文留在配置文件里，换电脑备份、同步网盘或发给别人时最容易泄露。导出安全备份包时会自动抹掉，平时也建议改用环境变量或系统钥匙串。",
      eli5En:
        "Plaintext credentials in config files leak easily when backing up, syncing, or sharing. The safe backup redacts them automatically—moving them to environment variables or Keychain is safer day to day.",
      detailZh: `${detail}\n\n导出备份时会自动替换为 <REDACTED_BY_AGENTSENSE>，原文件不会被修改。`,
      detailEn: `${detail}\n\nBackup copies replace every detected value with <REDACTED_BY_AGENTSENSE>; original files stay untouched.`,
      impactZh: `扣 ${secretRiskCount * 12} 分 · 导出自动脱敏`,
      impactEn: `-${secretRiskCount * 12} pts · auto-redacted on backup`,
      actionType: "reveal",
      actionLabelZh: "在访达查看",
      actionLabelEn: "Reveal in Finder",
      targetPaths: paths,
    });
  }

  if (unpinnedMcpCount > 0) {
    const agentNames = uniqueStrings(unpinnedMcps.map(({ agent }) => agent.display_name));
    const serverNames = uniqueStrings(unpinnedMcps.map(({ mcp }) => mcp.name));
    const detailZhLines = unpinnedMcps.map(({ agent, mcp }) => {
      const pinned = suggestPinnedMcpCommand(mcp);
      return `[${agent.display_name}] ${mcp.name} · ${mcp.config_path}\n  当前命令：${mcp.command} ${mcp.args.join(" ")}\n  建议锁定：${pinned}`;
    });
    const detailEnLines = unpinnedMcps.map(({ agent, mcp }) => {
      const pinned = suggestPinnedMcpCommand(mcp);
      return `[${agent.display_name}] ${mcp.name} · ${mcp.config_path}\n  Current: ${mcp.command} ${mcp.args.join(" ")}\n  Pin to: ${pinned}`;
    });
    const copyZh = `把以下 MCP 启动命令锁定到具体版本后再备份或迁移：\n${unpinnedMcps
      .map(({ mcp }) => `- ${mcp.name}: ${suggestPinnedMcpCommand(mcp)}`)
      .join("\n")}`;
    const copyEn = `Pin these MCP launchers to explicit versions before backing up or migrating:\n${unpinnedMcps
      .map(({ mcp }) => `- ${mcp.name}: ${suggestPinnedMcpCommand(mcp)}`)
      .join("\n")}`;
    findings.push({
      id: "portability-unpinned-mcp",
      kind: "unpinned_dynamic",
      ruleId: "SEC-03",
      category: "warning",
      count: unpinnedMcpCount,
      penalty: unpinnedMcpCount * 8,
      kindLabelZh: "动态版本",
      kindLabelEn: "Unpinned",
      titleZh: `${unpinnedMcpCount} 个 MCP 工具未锁定版本号，换机容易变样`,
      titleEn: `${unpinnedMcpCount} MCP ${unpinnedMcpCount === 1 ? "tool is" : "tools are"} not pinned to a version`,
      metaZh: `${agentNames.join("、")} · ${serverNames.join("、")}`,
      metaEn: `${agentNames.join(", ")} · ${serverNames.join(", ")}`,
      eli5Zh:
        "每次启动都要临时联网拉最新版，遇到断网或上游改版，在新电脑恢复备份时可能直接报错。把版本号锁死就稳多了。",
      eli5En:
        "These launchers fetch the latest package every time they start—offline or after an upstream change they can break on a new machine. Pinning an explicit version keeps restores predictable.",
      detailZh: detailZhLines.join("\n\n"),
      detailEn: detailEnLines.join("\n\n"),
      impactZh: `扣 ${unpinnedMcpCount * 8} 分 · 锁版本更稳`,
      impactEn: `-${unpinnedMcpCount * 8} pts · pin versions`,
      actionType: "copy",
      actionLabelZh: "复制建议",
      actionLabelEn: "Copy hint",
      copyTextZh: copyZh,
      copyTextEn: copyEn,
      targetPaths: uniqueStrings(unpinnedMcps.map(({ mcp }) => mcp.config_path)),
    });
  }

  if (hardcodedPathCount > 0) {
    const agentNames = uniqueStrings(hardcodedMcps.map(({ agent }) => agent.display_name));
    const detailZhLines = hardcodedMcps.map(({ agent, mcp }) => {
      const badArgs = mcp.args.filter((arg) => isHardcodedPathArg(arg));
      return `[${agent.display_name}] ${mcp.name} · ${mcp.config_path}\n  写死参数：${badArgs.join(" ")}\n  建议改为：$HOME/... 或相对路径`;
    });
    const detailEnLines = hardcodedMcps.map(({ agent, mcp }) => {
      const badArgs = mcp.args.filter((arg) => isHardcodedPathArg(arg));
      return `[${agent.display_name}] ${mcp.name} · ${mcp.config_path}\n  Hardcoded args: ${badArgs.join(" ")}\n  Use instead: $HOME/... or a relative path`;
    });
    const copyZh = `以下 MCP 参数写死了本机路径，换机前请改为环境变量或相对路径：\n${hardcodedMcps
      .map(
        ({ agent, mcp }) =>
          `- [${agent.display_name}] ${mcp.name}: ${mcp.args
            .filter((arg) => isHardcodedPathArg(arg))
            .join(" ")} → $HOME/... 或相对路径`,
      )
      .join("\n")}`;
    const copyEn = `These MCP args hardcode local paths—switch them to env vars or relative paths before moving machines:\n${hardcodedMcps
      .map(
        ({ agent, mcp }) =>
          `- [${agent.display_name}] ${mcp.name}: ${mcp.args
            .filter((arg) => isHardcodedPathArg(arg))
            .join(" ")} → $HOME/... or relative path`,
      )
      .join("\n")}`;
    findings.push({
      id: "portability-hardcoded-paths",
      kind: "hardcoded_path",
      ruleId: "PORT-PATH",
      category: "warning",
      count: hardcodedPathCount,
      penalty: hardcodedPathCount * 6,
      kindLabelZh: "本机路径",
      kindLabelEn: "Local path",
      titleZh: `${hardcodedPathCount} 个 MCP 工具把本机绝对路径写死在参数里`,
      titleEn: `${hardcodedPathCount} MCP ${hardcodedPathCount === 1 ? "tool hardcodes" : "tools hardcode"} local absolute paths`,
      metaZh: `${agentNames.join("、")} · ${hardcodedPathCount} 处本机路径参数`,
      metaEn: `${agentNames.join(", ")} · ${hardcodedPathCount} hardcoded path ${hardcodedPathCount === 1 ? "arg" : "args"}`,
      eli5Zh:
        "参数里绑死了当前电脑的用户名或文件夹位置，换一台电脑或换用户名后就找不到路径。改用环境变量或相对路径就能随身带走。",
      eli5En:
        "These args bind to a local username or folder, so they break on another machine. Environment variables or relative paths travel safely.",
      detailZh: detailZhLines.join("\n\n"),
      detailEn: detailEnLines.join("\n\n"),
      impactZh: `扣 ${hardcodedPathCount * 6} 分 · 改相对路径`,
      impactEn: `-${hardcodedPathCount * 6} pts · use portable paths`,
      actionType: "copy",
      actionLabelZh: "复制路径建议",
      actionLabelEn: "Copy path hint",
      copyTextZh: copyZh,
      copyTextEn: copyEn,
      targetPaths: uniqueStrings(hardcodedMcps.map(({ mcp }) => mcp.config_path)),
    });
  }

  if (brokenSymlinkCount > 0) {
    const agentNames = uniqueStrings(brokenSkills.map(({ agent }) => agent.display_name));
    const detailZhLines = brokenSkills.map(
      ({ agent, skill }) =>
        `[${agent.display_name}] ${skill.name}: ${skill.path}（软链目标不存在）`,
    );
    const detailEnLines = brokenSkills.map(
      ({ agent, skill }) =>
        `[${agent.display_name}] ${skill.name}: ${skill.path} (symlink target missing)`,
    );
    findings.push({
      id: "portability-broken-symlink",
      kind: "broken_symlink",
      ruleId: "HLT-01",
      category: "danger",
      count: brokenSymlinkCount,
      penalty: brokenSymlinkCount * 10,
      kindLabelZh: "失效软链",
      kindLabelEn: "Broken link",
      titleZh: `${brokenSymlinkCount} 个技能软链已失效，换机同步会报错`,
      titleEn: `${brokenSymlinkCount} broken skill ${brokenSymlinkCount === 1 ? "symlink" : "symlinks"} will break sync`,
      metaZh: `${agentNames.join("、")} · 共 ${brokenSymlinkCount} 处失效链接`,
      metaEn: `${agentNames.join(", ")} · ${brokenSymlinkCount} dangling ${brokenSymlinkCount === 1 ? "link" : "links"}`,
      eli5Zh:
        "这个快捷方式指向的原文件已经不见了，留着不仅占目录还会拖累跨机同步；导出备份时会自动跳过，建议直接移入隔离区清理。",
      eli5En:
        "The target of this shortcut is gone—it clutters the folder and breaks sync. Backups skip it automatically; quarantining it cleans things up.",
      detailZh: `${detailZhLines.join("\n")}\n\n备份时会自动跳过失效软链。`,
      detailEn: `${detailEnLines.join("\n")}\n\nBroken symlinks are skipped automatically in backups.`,
      impactZh: `扣 ${brokenSymlinkCount * 10} 分 · 建议清理`,
      impactEn: `-${brokenSymlinkCount * 10} pts · clean up`,
      actionType: "reveal",
      actionLabelZh: "在访达查看",
      actionLabelEn: "Reveal in Finder",
      targetPaths: uniqueStrings(brokenSkills.map(({ skill }) => skill.path)),
    });
  }

  if (userSkillCount > 0) {
    const agentNames = uniqueStrings(userSkills.map(({ agent }) => agent.display_name));
    const detailZhLines = userSkills.map(
      ({ agent, skill }) =>
        `[${agent.display_name}] ${skill.name}\n  当前私有路径：${shortenHomePath(skill.path)}\n  建议公共目录：~/.agents/skills/${skill.dir_name}`,
    );
    const detailEnLines = userSkills.map(
      ({ agent, skill }) =>
        `[${agent.display_name}] ${skill.name}\n  Private path: ${shortenHomePath(skill.path)}\n  Shared target: ~/.agents/skills/${skill.dir_name}`,
    );
    const copyZh = `mkdir -p ~/.agents/skills\n${userSkills
      .map(
        ({ skill }) =>
          `mv "${shortenHomePath(skill.path)}" "~/.agents/skills/${skill.dir_name}"`,
      )
      .join("\n")}`;
    const copyEn = `mkdir -p ~/.agents/skills\n${userSkills
      .map(
        ({ skill }) =>
          `mv "${shortenHomePath(skill.path)}" "~/.agents/skills/${skill.dir_name}"`,
      )
      .join("\n")}`;
    findings.push({
      id: "portability-siloed-skills",
      kind: "siloed_skill",
      ruleId: "PORT-01",
      category: "prune",
      count: userSkillCount,
      penalty: userSkillCount * 4,
      kindLabelZh: "工具锁死",
      kindLabelEn: "Tool lock-in",
      titleZh: `${userSkillCount} 个技能只装在私有目录，换 AI Agent 带不走`,
      titleEn: `${userSkillCount} ${userSkillCount === 1 ? "skill lives" : "skills live"} only in a private folder`,
      metaZh: `${agentNames.join("、")} 独享 · 共 ${userSkillCount} 个私有技能`,
      metaEn: `Private to ${agentNames.join(", ")} · ${userSkillCount} ${userSkillCount === 1 ? "skill" : "skills"}`,
      eli5Zh:
        "这些技能目前只放在单个 AI Agent 的专属文件夹里，切换别的 AI Agent 就认不出来。移到跨工具公共目录 ~/.agents/skills/ 后，多款 AI Agent 都能直接共用。",
      eli5En:
        "These skills live only inside one AI Agent's private folder, so other AI Agents cannot see them. Moving them into the shared ~/.agents/skills/ folder makes them reusable everywhere.",
      detailZh: detailZhLines.join("\n\n"),
      detailEn: detailEnLines.join("\n\n"),
      impactZh: `扣 ${userSkillCount * 4} 分 · 跨工具共享`,
      impactEn: `-${userSkillCount * 4} pts · share across agents`,
      actionType: "copy",
      actionLabelZh: "复制迁移路径",
      actionLabelEn: "Copy migration",
      copyTextZh: copyZh,
      copyTextEn: copyEn,
      targetPaths: uniqueStrings(userSkills.map(({ skill }) => skill.path)),
    });
  }

  const issueCount = findings.reduce((sum, finding) => sum + finding.count, 0);
  const backupAssetCount = totalSkills + totalMcp + instructions.length;
  const backupTextBytes =
    liveSkills.reduce((sum, { skill }) => sum + skill.body_bytes, 0) +
    instructions.reduce((sum, file) => sum + file.bytes, 0);
  const portability: PortabilityMetrics = {
    score: portabilityScore,
    issueCount,
    sharedSkillCount,
    userSkillCount,
    brokenSymlinkCount,
    unpinnedMcpCount,
    secretRiskCount,
    hardcodedPathCount,
    backupAssetCount,
    backupTextBytes,
    archiveCount: backupPreview ? backupPreview.asset_count : backupAssetCount,
    archiveBytes: backupPreview ? backupPreview.total_bytes : backupTextBytes,
    redactedCount: backupPreview
      ? backupPreview.redacted_secret_count
      : secretRiskCount,
    excludedCount: backupPreview ? backupPreview.excluded.length : 0,
    suggestedPath: backupPreview?.suggested_path ?? null,
    findings,
  };

  return {
    agents,
    activeRx,
    resolvedCount,
    totalTokens,
    totalTrim,
    trimPct,
    totalSkills,
    totalMcp,
    realizedTrim,
    allQuarantineSaved,
    baseScore: report.base_score,
    score,
    targetScore,
    counts,
    portability,
  };
}

export function buildMarkdownReport(
  report: CheckupReport | null,
  m: CheckupMetrics,
  quarantine: QuarantineRecord[],
  locale: ResolvedLocale = "zh",
): string {
  const zh = locale === "zh";
  const lines: string[] = zh
    ? [
        "# AgentSense 体检报告",
        "",
        `- 健康分：${m.baseScore} -> ${m.score} / 100（优化后预计 ${m.targetScore}）`,
        `- 已装 AI Agent (${m.agents.length})：${m.agents.map((a) => a.bill.display_name).join("、") || "无"}`,
        `- 每轮常驻上下文：${formatTokens(m.totalTokens)} tok（已省 ${formatTokens(m.realizedTrim)}，还可省 ${formatTokens(m.totalTrim)}）`,
        `- 隔离区：${quarantine.length} 项（累计省 ${formatTokens(m.allQuarantineSaved)} tok/轮）`,
      ]
    : [
        "# AgentSense Checkup Report",
        "",
        `- Health Score: ${m.baseScore} -> ${m.score} / 100 (projected ${m.targetScore} after trims)`,
        `- Detected Agents (${m.agents.length}): ${m.agents.map((a) => a.bill.display_name).join(", ") || "None"}`,
        `- Always-on Context: ${formatTokens(m.totalTokens)} tok/turn (saved ${formatTokens(m.realizedTrim)}, trimmable ${formatTokens(m.totalTrim)})`,
        `- Quarantine: ${quarantine.length} ${quarantine.length === 1 ? "item" : "items"} (${formatTokens(m.allQuarantineSaved)} tok/turn saved total)`,
      ];

  if (report) {
    lines.push(
      zh
        ? `- 扫描时间：${formatScanTime(report.scanned_at)}（${report.duration_ms} ms · 规则表 v${report.curated_rules_version}）`
        : `- Scanned: ${formatScanTime(report.scanned_at)} (${report.duration_ms} ms · Registry v${report.curated_rules_version})`,
    );
  }

  lines.push("", zh ? "## 各 AI Agent Token 账单" : "## Token Bills by Agent");
  for (const a of m.agents) {
    if (zh) {
      const trimSuffix = a.trimTokens > 0 ? `，可省 ${formatTokens(a.trimTokens)}` : "";
      lines.push(
        `- **${a.bill.display_name}**：${formatTokens(a.totalTokens)} tok/轮（${a.liveSkillCount} 技能 · ${a.mcpCount} MCP${trimSuffix}）`,
      );
    } else {
      const trimSuffix = a.trimTokens > 0 ? `, trimmable ${formatTokens(a.trimTokens)}` : "";
      lines.push(
        `- **${a.bill.display_name}**: ${formatTokens(a.totalTokens)} tok/turn (${a.liveSkillCount} ${a.liveSkillCount === 1 ? "skill" : "skills"} · ${a.mcpCount} MCP${trimSuffix})`,
      );
    }
  }

  if (m.activeRx.length > 0) {
    lines.push("", zh ? `## 待处理项（${m.activeRx.length}）` : `## Actionable Findings (${m.activeRx.length})`);
    for (const rx of m.activeRx.slice(0, 12)) {
      lines.push(
        zh
          ? `- **[${rx.rule_id}] ${rx.title}**（${rx.impact_text}）`
          : `- **[${rx.rule_id}] ${rx.title}** (${rx.impact_text})`,
      );
      lines.push(`  - ${rx.eli5}`);
    }
  }

  const p = m.portability;
  lines.push(
    "",
    zh ? "## 备份与防绑死" : "## Backup & Portability",
    zh ? `- 可迁移健康分：${p.score} / 100` : `- Portability Score: ${p.score} / 100`,
    zh
      ? `- 待优化项：${p.issueCount} 项`
      : `- Items to optimize: ${p.issueCount}`,
    zh
      ? `- 可安全打包：${p.archiveCount} 项配置与技能（约 ${formatKb(p.archiveBytes)}，自动脱敏 ${p.redactedCount} 处明文密码${p.excludedCount > 0 ? `，自动排除 ${p.excludedCount} 项` : ""}）`
      : `- Safe backup: ${p.archiveCount} configs & skills (~${formatKb(p.archiveBytes)}, ${p.redactedCount} plaintext ${p.redactedCount === 1 ? "secret" : "secrets"} auto-redacted${p.excludedCount > 0 ? `, ${p.excludedCount} excluded` : ""})`,
  );
  if (p.suggestedPath) {
    lines.push(
      zh
        ? `- 建议备份路径：${shortenHomePath(p.suggestedPath)}`
        : `- Suggested backup path: ${shortenHomePath(p.suggestedPath)}`,
    );
  }
  for (const finding of p.findings) {
    lines.push(
      zh
        ? `- **${finding.titleZh}**（${finding.count} 项 · ${finding.ruleId}）`
        : `- **${finding.titleEn}** (${finding.count} · ${finding.ruleId})`,
    );
  }

  return lines.join("\n");
}
