import { useLocale } from "../contexts/LocaleContext";
import type { ByokConfig, ByokDiagnosisResult, CheckupProgressEvent, CheckupReport, PrescriptionAction, PrescriptionItem } from "../lib/contract.generated";
import { formatKb, formatTokens, type CheckupMetrics } from "../lib/metrics";
import { FindingRow } from "./FindingRow";

export type FilterCategory = "all" | "danger" | "upgrade" | "prune";

interface ReportViewProps {
  report: CheckupReport | null;
  metrics: CheckupMetrics;
  filter: FilterCategory;
  onFilterChange: (next: FilterCategory) => void;
  scanning: boolean;
  progress: CheckupProgressEvent | null;
  error: string | null;
  busyRxId: string | null;
  byokConfig: ByokConfig;
  byokDiagnosis: ByokDiagnosisResult | null;
  byokRunning: boolean;
  onRescan: () => void;
  onCancelScan: () => void;
  onRunByok: () => void;
  onOpenPrefs: () => void;
  onGotoBills: () => void;
  onGotoBackup: () => void;
  onAction: (rx: PrescriptionItem, action: PrescriptionAction) => Promise<void>;
}

export function ReportView({
  report,
  metrics,
  filter,
  onFilterChange,
  scanning,
  progress,
  error,
  busyRxId,
  byokConfig,
  byokDiagnosis,
  byokRunning,
  onRescan,
  onCancelScan,
  onRunByok,
  onOpenPrefs,
  onGotoBills,
  onGotoBackup,
  onAction,
}: ReportViewProps) {
  const { isZh } = useLocale();
  const byokReady =
    byokConfig.enabled &&
    (byokConfig.has_api_key || byokConfig.provider === "ollama");

  const maxTok = Math.max(...metrics.agents.map((a) => a.totalTokens), 1);
  const filteredRx =
    filter === "all"
      ? metrics.activeRx
      : metrics.activeRx.filter((r) => r.category === filter);

  const pctProgress =
    progress && progress.total > 0
      ? Math.min(100, Math.round((progress.completed / progress.total) * 100))
      : 35;

  return (
    <section aria-label={isZh ? "概览" : "Overview"}>
      <header className="sheet-head">
        <div className="sheet-title-wrap">
          {scanning ? (
            <>
              <h1>{isZh ? "正在扫描本地配置…" : "Scanning local setups…"}</h1>
              <p className="sheet-lead">
                {progress?.detail ||
                  (isZh
                    ? "读取已装 AI Agent 的技能与 MCP 配置，全部在本地完成。"
                    : "Reading installed agent skills and MCP configs offline.")}
              </p>
            </>
          ) : !report ? (
            <>
              <h1>{isZh ? "检查本机 AI Agent 配置" : "Check your local AI agents"}</h1>
              <p className="sheet-lead">
                {isZh
                  ? "统计每轮常驻 Token 开销，排查重复拷贝、官方替代与明文密钥风险，全程离线。"
                  : "Measure always-on token overhead, catch duplicates, official upgrades, and plaintext secrets—100% offline."}
              </p>
            </>
          ) : metrics.counts.all === 0 ? (
            <>
              <h1>
                {isZh ? (
                  <>
                    配置状态<span className="accent-good">良好</span>
                  </>
                ) : (
                  <>
                    Setup looks <span className="accent-good">clean</span>
                  </>
                )}
              </h1>
              <p className="sheet-lead">
                {isZh ? (
                  <>
                    当前每轮常驻 {formatTokens(metrics.totalTokens)} Token
                    {metrics.realizedTrim > 0
                      ? `（已省 ${formatTokens(metrics.realizedTrim)} Token）`
                      : ""}
                    ，已停用项保留在隔离区，随时可还原。
                  </>
                ) : (
                  <>
                    Currently {formatTokens(metrics.totalTokens)} tokens/turn
                    {metrics.realizedTrim > 0
                      ? ` (${formatTokens(metrics.realizedTrim)} saved)`
                      : ""}
                    . Disabled items stay safely in Quarantine with instant restore.
                  </>
                )}
              </p>
            </>
          ) : (
            <>
              <h1>
                {metrics.totalTrim > 0 ? (
                  isZh ? (
                    <>
                      可减少{" "}
                      <span className="accent-num tabular">{metrics.trimPct}%</span>{" "}
                      常驻上下文
                    </>
                  ) : (
                    <>
                      Trim{" "}
                      <span className="accent-num tabular">{metrics.trimPct}%</span>{" "}
                      always-on context
                    </>
                  )
                ) : isZh ? (
                  <>
                    发现{" "}
                    <span className="accent-num tabular">{metrics.counts.all}</span>{" "}
                    项待处理项
                  </>
                ) : (
                  <>
                    <span className="accent-num tabular">{metrics.counts.all}</span>{" "}
                    {metrics.counts.all === 1 ? "item" : "items"} to review
                  </>
                )}
              </h1>
              <p className="sheet-lead">
                {isZh ? (
                  <>
                    {metrics.agents.length} 个 AI Agent 每轮开场先占{" "}
                    {formatTokens(metrics.totalTokens)}&nbsp;Token
                    {metrics.totalTrim > 0
                      ? `；停用下方冗余项可省 ${formatTokens(metrics.totalTrim)}\u00A0Token，随时可还原。`
                      : "。"}
                  </>
                ) : (
                  <>
                    {metrics.agents.length}{" "}
                    {metrics.agents.length === 1 ? "agent loads" : "agents load"}{" "}
                    {formatTokens(metrics.totalTokens)}&nbsp;tokens every turn
                    {metrics.totalTrim > 0
                      ? `; disabling clutter below saves ${formatTokens(metrics.totalTrim)}\u00A0tokens with one-click restore.`
                      : "."}
                  </>
                )}
              </p>
            </>
          )}
        </div>

        <div className="score-monolith">
          <div className="score-block">
            <div className="score-big tabular">
              {report ? metrics.score : "—"}
              <span className="score-denom"> /100</span>
            </div>
            <div className="score-after tabular">
              {scanning
                ? isZh
                  ? "扫描中"
                  : "Scanning"
                : !report
                  ? isZh
                    ? "未扫描"
                    : "Not scanned"
                  : metrics.counts.all === 0
                    ? isZh
                      ? "状态良好"
                      : "Healthy"
                    : isZh
                      ? `优化后 ${metrics.targetScore} 分`
                      : `Up to ${metrics.targetScore}`}
            </div>
          </div>

          <div className="head-actions">
            {scanning ? (
              <button
                type="button"
                className="btn-editorial-ghost"
                onClick={onCancelScan}
              >
                {isZh ? "取消" : "Cancel"}
              </button>
            ) : (
              <button type="button" className="btn-editorial" onClick={onRescan}>
                {report
                  ? isZh
                    ? "重新扫描"
                    : "Rescan"
                  : isZh
                    ? "开始扫描"
                    : "Scan Now"}
              </button>
            )}
            {report && !scanning && byokReady && (
              <button
                type="button"
                className="btn-text"
                disabled={byokRunning}
                onClick={onRunByok}
              >
                {byokRunning
                  ? isZh
                    ? "复诊中…"
                    : "Reviewing…"
                  : isZh
                    ? "模型复诊"
                    : "AI Review"}
              </button>
            )}
          </div>
        </div>
      </header>

      {report && (
        <section
          className="portability-strip"
          aria-label={isZh ? "防绑死与安全备份摘要" : "Portability & safe backup summary"}
        >
          <div className="portability-strip-left">
            <div className="portability-score-inline">
              <div className="portability-score-num tabular">
                {metrics.portability.score}
                <span> / 100</span>
              </div>
              <div className="portability-score-label">
                {isZh ? "防绑死评分" : "Portability"}
              </div>
            </div>
            <div className="portability-copy">
              <div className="portability-copy-title tabular">
                {metrics.portability.issueCount > 0 ? (
                  <span className="warn-inline">
                    {isZh
                      ? `${metrics.portability.issueCount} 项待优化`
                      : `${metrics.portability.issueCount} to fix`}
                  </span>
                ) : (
                  <span className="ok-inline">
                    {isZh ? "状态良好" : "Healthy"}
                  </span>
                )}
                {" · "}
                {isZh
                  ? `${metrics.portability.archiveCount} 项配置与技能可安全打包（约 ${formatKb(metrics.portability.archiveBytes)}）`
                  : `${metrics.portability.archiveCount} configs & skills ready to pack (~${formatKb(metrics.portability.archiveBytes)})`}
              </div>
              <div className="portability-copy-sub">
                {metrics.portability.redactedCount > 0 ? (
                  isZh ? (
                    <>
                      离线备份将
                      <strong>
                        自动抹除 {metrics.portability.redactedCount} 处明文密码
                      </strong>
                      ，钥匙串与 .env 绝不入包
                    </>
                  ) : (
                    <>
                      Offline backup will{" "}
                      <strong>
                        auto-redact {metrics.portability.redactedCount} plaintext{" "}
                        {metrics.portability.redactedCount === 1 ? "secret" : "secrets"}
                      </strong>
                      ; Keychain &amp; .env never included
                    </>
                  )
                ) : isZh ? (
                  <>未检出明文密码，钥匙串与 .env 绝不入包</>
                ) : (
                  <>No plaintext secrets detected; Keychain &amp; .env never included</>
                )}
              </div>
            </div>
          </div>
          <button
            type="button"
            className="btn-editorial-ghost"
            onClick={onGotoBackup}
          >
            {isZh ? "备份与防绑死 ›" : "Backup & Portability ›"}
          </button>
        </section>
      )}

      {error && (
        <div className="error-banner" role="alert">
          <span>{error}</span>
          <button type="button" className="btn-text" onClick={onRescan}>
            {isZh ? "重试" : "Retry"}
          </button>
        </div>
      )}

      {scanning && (
        <div className="progress-strip" role="status" aria-live="polite">
          <span style={{ fontSize: "12.5px", color: "var(--ink-2)" }}>
            {progress?.detail ||
              (isZh ? "正在扫描本地目录…" : "Scanning local directories…")}
          </span>
          <div className="progress-bar-bg" aria-hidden="true">
            <div
              className="progress-bar-fill"
              style={{ width: `${pctProgress}%` }}
            />
          </div>
        </div>
      )}

      {byokConfig.enabled && byokDiagnosis && (
        <div className="ai-summary-banner">
          <div>
            <div className="ai-summary-title">
              {isZh
                ? `模型复诊 · ${byokDiagnosis.model}（建议核实）`
                : `AI Review · ${byokDiagnosis.model} (verify before applying)`}
            </div>
            <p className="ai-summary-body">{byokDiagnosis.summary_eli5}</p>
          </div>
          <button
            type="button"
            className="btn-text"
            disabled={byokRunning}
            onClick={onRunByok}
          >
            {byokRunning
              ? isZh
                ? "复诊中…"
                : "Reviewing…"
              : isZh
                ? "重新分析"
                : "Re-run"}
          </button>
        </div>
      )}

      {metrics.agents.length > 0 && (
        <section
          className="figure-box"
          aria-label={isZh ? "每轮常驻上下文" : "Always-on context per turn"}
        >
          <div className="figure-head">
            <span className="figure-title">
              {isZh ? "每轮常驻上下文" : "Always-on context"}{" "}
              <span className="figure-unit">tok</span>
            </span>
            <div className="figure-legend">
              <span className="leg">
                <span className="swatch" style={{ background: "var(--bar-keep)" }} />
                {isZh ? "指令与技能" : "Rules & Skills"}
              </span>
              <span className="leg">
                <span className="swatch" style={{ background: "var(--bar-mcp)" }} />
                MCP
              </span>
              <span className="leg">
                <span className="swatch swatch-bloat" />
                <span className="tabular">
                  {metrics.totalTrim > 0
                    ? isZh
                      ? `可精简 (-${formatTokens(metrics.totalTrim)})`
                      : `Trimmable (-${formatTokens(metrics.totalTrim)})`
                    : isZh
                      ? "无冗余"
                      : "Clean"}
                </span>
              </span>
            </div>
          </div>

          <div className="bar-grid tabular">
            {metrics.agents.map((ag) => {
              const wKeep = (ag.keepTokens / maxTok) * 100;
              const wMcp = (ag.mcpTokens / maxTok) * 100;
              const wTrim = (ag.trimTokens / maxTok) * 100;
              return (
                <div key={ag.bill.id} style={{ display: "contents" }}>
                  <span className="ag-label" title={ag.bill.display_name}>
                    {ag.bill.display_name}
                  </span>
                  <div
                    className="bar-track"
                    role="img"
                    aria-label={
                      isZh
                        ? `${ag.bill.display_name} 每轮 ${ag.totalTokens} Token`
                        : `${ag.bill.display_name}: ${ag.totalTokens} tokens per turn`
                    }
                  >
                    <div
                      className="seg-keep"
                      title={
                        isZh
                          ? `指令与核心技能 ${formatTokens(ag.keepTokens)} tok`
                          : `Rules & core skills: ${formatTokens(ag.keepTokens)} tok`
                      }
                      style={{ width: `${wKeep.toFixed(1)}%` }}
                    />
                    {wMcp > 0 && (
                      <div
                        className="seg-mcp"
                        title={
                          isZh
                            ? `MCP 连接估算 ${formatTokens(ag.mcpTokens)} tok`
                            : `Estimated MCP overhead: ${formatTokens(ag.mcpTokens)} tok`
                        }
                        style={{ width: `${wMcp.toFixed(1)}%` }}
                      />
                    )}
                    {wTrim > 0 && (
                      <div
                        className="seg-trim"
                        title={
                          isZh
                            ? `可精简冗余 ${formatTokens(ag.trimTokens)} tok`
                            : `Trimmable clutter: ${formatTokens(ag.trimTokens)} tok`
                        }
                        style={{ width: `${wTrim.toFixed(1)}%` }}
                      />
                    )}
                  </div>
                  <span className="ag-val">
                    <span className="ag-val-total">
                      {formatTokens(ag.totalTokens)}
                    </span>
                    <span className="ag-val-trim">
                      {ag.trimTokens > 0 ? `-${formatTokens(ag.trimTokens)}` : ""}
                    </span>
                  </span>
                </div>
              );
            })}
          </div>
        </section>
      )}

      <div className="findings-head">
        <h2>{isZh ? "待处理项" : "Findings"}</h2>
        <div
          className="filter-strip"
          role="tablist"
          aria-label={isZh ? "筛选" : "Filter findings"}
        >
          {(
            [
              ["all", isZh ? "全部" : "All", metrics.counts.all],
              ["danger", isZh ? "安全" : "Security", metrics.counts.danger],
              ["upgrade", isZh ? "官方升级" : "Upgrades", metrics.counts.upgrade],
              ["prune", isZh ? "精简" : "Trim", metrics.counts.prune],
            ] as const
          ).map(([key, label, count]) => (
            <button
              key={key}
              type="button"
              className="filter-tab"
              role="tab"
              aria-selected={filter === key}
              onClick={() => onFilterChange(key)}
            >
              <span>{label}</span>
              <span className="filter-count tabular">{count}</span>
            </button>
          ))}
        </div>
      </div>

      {scanning && !report ? (
        <div className="state-panel">
          <h2>{isZh ? "正在扫描本机 AI Agent 配置" : "Scanning local agent configs"}</h2>
          <p>
            {isZh
              ? "读取已装 AI Agent 的技能、指令文件与 MCP 配置，全程离线。"
              : "Reading installed skills, instruction files, and MCP configs offline."}
          </p>
        </div>
      ) : !report ? (
        <div className="state-panel">
          <h2>{isZh ? "尚未扫描" : "No scan yet"}</h2>
          <p>
            {isZh
              ? "点击开始即可在本地完成扫描，不上传任何文件或密钥。"
              : "Run a fast local checkup—nothing leaves your Mac."}
          </p>
          <button type="button" className="btn-editorial" onClick={onRescan}>
            {isZh ? "开始扫描" : "Scan Now"}
          </button>
        </div>
      ) : filteredRx.length === 0 ? (
        <div className="state-panel">
          <h2>
            {isZh ? "当前分类无待处理项" : "Nothing to action in this category"}
          </h2>
          <p>
            {isZh
              ? "可以查看各 AI Agent 的 Token 账单，或在设置中开启自有模型做语义重叠分析。"
              : "Review per-agent Token Bills or enable an optional BYOK model in Settings for semantic overlap checks."}
          </p>
          <div style={{ display: "inline-flex", gap: "10px" }}>
            <button type="button" className="btn-editorial" onClick={onGotoBills}>
              {isZh ? "查看账单" : "View Bills"}
            </button>
            {!byokReady && (
              <button
                type="button"
                className="btn-editorial-ghost"
                onClick={onOpenPrefs}
              >
                {isZh ? "配置模型" : "Configure Model"}
              </button>
            )}
          </div>
        </div>
      ) : (
        <div>
          {filteredRx.map((rx) => (
            <FindingRow
              key={rx.id}
              rx={rx}
              busy={busyRxId === rx.id}
              onAction={onAction}
            />
          ))}
        </div>
      )}
    </section>
  );
}
