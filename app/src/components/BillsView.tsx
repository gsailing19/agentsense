import { useLocale } from "../contexts/LocaleContext";
import type { SkillBillItem } from "../lib/contract.generated";
import { formatKb, formatTokens, type CheckupMetrics } from "../lib/metrics";

interface BillsViewProps {
  metrics: CheckupMetrics;
  focusedAgentId: string | null;
  busySkillId: string | null;
  onJumpReport: () => void;
  onQuarantineSingleSkill: (agentName: string, skill: SkillBillItem) => Promise<void>;
  onRevealPath: (path: string) => void;
}

function tierLabel(tier: SkillBillItem["source_tier"], isZh: boolean): string {
  if (isZh) {
    switch (tier) {
      case "plugin":
        return "官方插件";
      case "builtin":
        return "内置";
      case "shared":
        return "共享";
      default:
        return "用户目录";
    }
  }
  switch (tier) {
    case "plugin":
      return "Plugin";
    case "builtin":
      return "Built-in";
    case "shared":
      return "Shared";
    default:
      return "User";
  }
}

export function BillsView({
  metrics,
  focusedAgentId,
  busySkillId,
  onJumpReport,
  onQuarantineSingleSkill,
  onRevealPath,
}: BillsViewProps) {
  const { isZh } = useLocale();
  const maxTok = Math.max(...metrics.agents.map((a) => a.totalTokens), 1);

  return (
    <section aria-label={isZh ? "Token 账单" : "Token Bills"}>
      <header className="sheet-head">
        <div className="sheet-title-wrap">
          <h1>{isZh ? "Token 账单" : "Token Bills"}</h1>
          <p className="sheet-lead tabular">
            {isZh
              ? `${metrics.agents.length} 个 AI Agent · ${metrics.totalSkills} 项技能 · ${metrics.totalMcp} 个 MCP，按每轮常驻开销排序。`
              : `${metrics.agents.length} ${metrics.agents.length === 1 ? "agent" : "agents"} · ${metrics.totalSkills} ${metrics.totalSkills === 1 ? "skill" : "skills"} · ${metrics.totalMcp} MCP, sorted by per-turn overhead.`}
          </p>
        </div>
        <div className="score-monolith">
          <div className="score-block">
            <div className="score-big tabular" style={{ fontSize: "28px" }}>
              {formatTokens(metrics.totalTokens)}
            </div>
            <div className="score-after" style={{ color: "var(--ink-2)" }}>
              {isZh ? "tokens / 轮" : "tokens / turn"}
            </div>
          </div>
        </div>
      </header>

      <details className="tech-details" style={{ marginTop: "14px" }}>
        <summary>{isZh ? "估算方式" : "How tokens are estimated"}</summary>
        <div className="tech-body tech-body-prose">
          {isZh
            ? "每轮对话会加载指令文件、技能摘要和 MCP 清单。文本按英文 4 字符、中文 1.5 字符约合 1 Token 估算，单个 MCP 按 420 Token 保守估算（实际取决于暴露的工具数量），全部在本地计算。"
            : "Each turn loads always-on instruction files, skill metadata, and MCP tool manifests. Text is estimated locally (~4 ASCII chars or ~1.5 CJK chars per token) and each MCP server is conservatively estimated at 420 tokens."}
        </div>
      </details>

      {metrics.agents.length === 0 ? (
        <div className="state-panel">
          <h2>{isZh ? "暂无账单数据" : "No token bills yet"}</h2>
          <p>
            {isZh
              ? "请先在「概览」页完成一次本地扫描。"
              : "Run a local checkup from Overview first."}
          </p>
        </div>
      ) : (
        metrics.agents.map((ag, idx) => {
          const wKeep = (ag.keepTokens / maxTok) * 100;
          const wMcp = (ag.mcpTokens / maxTok) * 100;
          const wTrim = (ag.trimTokens / maxTok) * 100;
          const defaultOpen =
            focusedAgentId !== null
              ? ag.bill.id === focusedAgentId
              : idx === 0;

          return (
            <article key={ag.bill.id} className="bill-card">
              <div className="bill-card-top">
                <div style={{ minWidth: 0 }}>
                  <div className="bill-ag-name">{ag.bill.display_name}</div>
                  <div className="bill-ag-path" title={ag.bill.display_root}>
                    {ag.bill.display_root}
                  </div>
                </div>

                <div className="bill-bar-slot">
                  <div className="bar-track">
                    <div
                      className="seg-keep"
                      style={{ width: `${wKeep.toFixed(1)}%` }}
                    />
                    {wMcp > 0 && (
                      <div
                        className="seg-mcp"
                        style={{ width: `${wMcp.toFixed(1)}%` }}
                      />
                    )}
                    {wTrim > 0 && (
                      <div
                        className="seg-trim"
                        style={{ width: `${wTrim.toFixed(1)}%` }}
                      />
                    )}
                  </div>
                  <div className="bill-sub-line tabular">
                    {isZh ? "指令与技能" : "Rules & Skills"}{" "}
                    {formatTokens(ag.keepTokens)} · MCP{" "}
                    {formatTokens(ag.mcpTokens)}
                    {ag.trimTokens > 0 && (
                      <>
                        {" · "}
                        <span style={{ color: "var(--terra)", fontWeight: 600 }}>
                          {isZh ? "可省" : "Trimmable"} {formatTokens(ag.trimTokens)}
                        </span>
                      </>
                    )}
                  </div>
                </div>

                <div className="bill-total-col tabular">
                  <div className="bill-total-num">
                    {formatTokens(ag.totalTokens)}
                  </div>
                  <div className="bill-total-sub">
                    {isZh
                      ? `${ag.liveSkillCount} 技能 · ${ag.mcpCount} MCP`
                      : `${ag.liveSkillCount} ${ag.liveSkillCount === 1 ? "skill" : "skills"} · ${ag.mcpCount} MCP`}
                  </div>
                </div>
              </div>

              <details className="tech-details" open={defaultOpen}>
                <summary>
                  {isZh
                    ? `资产明细（${ag.liveSkills.length} 技能 · ${ag.bill.mcp_servers.length} MCP · ${ag.bill.instruction_files.length} 指令）`
                    : `Breakdown (${ag.liveSkills.length} ${ag.liveSkills.length === 1 ? "skill" : "skills"} · ${ag.bill.mcp_servers.length} MCP · ${ag.bill.instruction_files.length} ${ag.bill.instruction_files.length === 1 ? "rule" : "rules"})`}
                </summary>

                {(ag.bill.instruction_files.length > 0 ||
                  ag.bill.mcp_servers.length > 0) && (
                  <div className="bill-meta-line tabular">
                    {ag.bill.instruction_files.length > 0 && (
                      <span>
                        {isZh ? "指令：" : "Rules: "}
                        {ag.bill.instruction_files
                          .map(
                            (ins) =>
                              `${ins.path.split("/").pop()} (${formatTokens(ins.estimated_tokens)})`,
                          )
                          .join(isZh ? "、" : ", ")}
                      </span>
                    )}
                    {ag.bill.instruction_files.length > 0 &&
                      ag.bill.mcp_servers.length > 0 && (
                        <span className="bill-meta-sep">·</span>
                      )}
                    {ag.bill.mcp_servers.length > 0 && (
                      <span>
                        {isZh ? "MCP：" : "MCP: "}
                        {ag.bill.mcp_servers.map((m, i) => (
                          <span key={m.id}>
                            {i > 0 ? (isZh ? "、" : ", ") : ""}
                            <span
                              style={
                                m.has_secret_risk
                                  ? { color: "var(--crimson)", fontWeight: 600 }
                                  : undefined
                              }
                              title={`${m.command} ${m.args.join(" ")}`}
                            >
                              {m.name}
                              {m.has_secret_risk
                                ? isZh
                                  ? " (明文密钥)"
                                  : " (plaintext secret)"
                                : ""}
                              {m.unpinned_dynamic
                                ? isZh
                                  ? " (未锁版本)"
                                  : " (unpinned)"
                                : ""}
                            </span>
                          </span>
                        ))}
                      </span>
                    )}
                  </div>
                )}

                {ag.liveSkills.length === 0 ? (
                  <div
                    style={{
                      padding: "10px 4px",
                      fontSize: "12.5px",
                      color: "var(--ink-3)",
                    }}
                  >
                    {isZh ? "暂无活跃技能。" : "No active skills."}
                  </div>
                ) : (
                  <table className="asset-table">
                    <thead>
                      <tr>
                        <th>{isZh ? "名称" : "Name"}</th>
                        <th>{isZh ? "说明" : "Note"}</th>
                        <th>{isZh ? "体积 / Token" : "Size / Tokens"}</th>
                        <th>{isZh ? "状态" : "Status"}</th>
                        <th
                          style={{ textAlign: "right" }}
                          aria-label={isZh ? "操作" : "Action"}
                        />
                      </tr>
                    </thead>
                    <tbody>
                      {ag.liveSkills.map((s) => (
                        <tr key={s.id}>
                          <td>
                            <span style={{ fontWeight: 600 }}>{s.name}</span>
                            <span className="tier-inline">
                              {tierLabel(s.source_tier, isZh)}
                            </span>
                          </td>
                          <td style={{ color: "var(--ink-2)" }}>
                            {s.status_note}
                          </td>
                          <td className="tabular">
                            {formatKb(s.body_bytes)} ·{" "}
                            <strong>{formatTokens(s.meta_tokens)}</strong> tok
                          </td>
                          <td
                            style={{
                              fontWeight: 600,
                              color: s.trimmable
                                ? "var(--terra)"
                                : "var(--sage)",
                            }}
                          >
                            {s.trimmable
                              ? isZh
                                ? "可精简"
                                : "Trimmable"
                              : isZh
                                ? "正常"
                                : "Healthy"}
                          </td>
                          <td style={{ textAlign: "right", whiteSpace: "nowrap" }}>
                            {s.trimmable && s.source_tier === "user" ? (
                              <button
                                type="button"
                                className="btn-text"
                                disabled={busySkillId === s.id}
                                onClick={() =>
                                  onQuarantineSingleSkill(
                                    ag.bill.display_name,
                                    s,
                                  )
                                }
                              >
                                {busySkillId === s.id
                                  ? isZh
                                    ? "停用中…"
                                    : "Disabling…"
                                  : isZh
                                    ? "停用"
                                    : "Disable"}
                              </button>
                            ) : s.trimmable ? (
                              <button
                                type="button"
                                className="btn-text"
                                onClick={onJumpReport}
                              >
                                {isZh ? "查看建议" : "View Finding"}
                              </button>
                            ) : (
                              <button
                                type="button"
                                className="btn-text"
                                onClick={() => onRevealPath(s.path)}
                                style={{ color: "var(--ink-3)" }}
                              >
                                {isZh ? "打开位置" : "Reveal"}
                              </button>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </details>
            </article>
          );
        })
      )}
    </section>
  );
}
