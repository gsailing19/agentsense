// Single Source of Truth (SSOT) pure metrics aggregator for AgentSense v2.
// All sidebar counters, headline numbers, Figure 1 chart segments, Agent bills,
// Quarantine savings, and Export Markdown report derive strictly from this module.

import type { ResolvedLocale } from "../contexts/LocaleContext";
import type { AgentBill, ByokDiagnosisResult, CheckupReport, PrescriptionItem, QuarantineRecord, SkillBillItem } from "./contract.generated";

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
        `- 已装助手 (${m.agents.length})：${m.agents.map((a) => a.bill.display_name).join("、") || "无"}`,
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

  lines.push("", zh ? "## 各助手 Token 账单" : "## Token Bills by Agent");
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

  return lines.join("\n");
}
