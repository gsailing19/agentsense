import { useMemo, useState } from "react";
import { useLocale } from "../contexts/LocaleContext";
import type { BackupAssetItem, BackupExportResult, BackupPreview, CheckupProgressEvent } from "../lib/contract.generated";
import { copyTextToClipboard } from "../lib/ipc";
import { formatKb, shortenHomePath, type CheckupMetrics, type PortabilityFinding } from "../lib/metrics";

interface BackupViewProps {
  hasReport: boolean;
  scanning: boolean;
  scanProgress: (CheckupProgressEvent & { message?: string }) | null;
  scanError: string | null;
  metrics: CheckupMetrics;
  backupPreview: BackupPreview | null;
  exported: BackupExportResult | null;
  exporting: boolean;
  backupError: string | null;
  onRunCheckup: () => void;
  onExport: () => void;
  onReveal: (path: string) => void;
  onCopied: (message: string) => void;
}

function excludedReasonLabel(reason: string, isZh: boolean): string {
  switch (reason) {
    case "secret_risk":
      return isZh ? "含密钥或敏感凭据" : "Secret or credential risk";
    case "broken_symlink":
      return isZh ? "失效软链" : "Broken symlink";
    case "unreadable":
      return isZh ? "不可读或超过体积上限" : "Unreadable or oversized";
    case "outside_allowlist":
      return isZh ? "软链指向白名单之外" : "Symlink outside allowlist";
    default:
      return reason;
  }
}

function assetKindLabel(kind: BackupAssetItem["kind"], isZh: boolean): string {
  if (kind === "instruction") return isZh ? "规则" : "Rule";
  if (kind === "skill") return isZh ? "技能" : "Skill";
  return isZh ? "MCP 配置" : "MCP config";
}

export function BackupView({
  hasReport,
  scanning,
  scanProgress,
  scanError,
  metrics,
  backupPreview,
  exported,
  exporting,
  backupError,
  onRunCheckup,
  onExport,
  onReveal,
  onCopied,
}: BackupViewProps) {
  const { isZh } = useLocale();
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const portability = metrics.portability;
  const assetCount = backupPreview
    ? backupPreview.asset_count
    : portability.archiveCount;
  const archiveBytes = backupPreview
    ? backupPreview.total_bytes
    : portability.archiveBytes;
  const redactedCount = backupPreview
    ? backupPreview.redacted_secret_count
    : portability.redactedCount;
  const issueCount = portability.issueCount;
  const findings = portability.findings;
  const agentCount = backupPreview
    ? backupPreview.agent_count
    : metrics.agents.length;
  const scanDetail = scanProgress?.message || scanProgress?.detail || "";
  const suggestedPath =
    backupPreview?.suggested_path ??
    portability.suggestedPath ??
    "~/Downloads/AgentSense-Backup-YYYYMMDD-HHMMSS.zip";

  const breakdown = useMemo(() => {
    if (!backupPreview) return null;
    const buckets: Record<
      BackupAssetItem["kind"],
      { count: number; bytes: number }
    > = {
      instruction: { count: 0, bytes: 0 },
      skill: { count: 0, bytes: 0 },
      mcp_config: { count: 0, bytes: 0 },
    };
    for (const asset of backupPreview.assets) {
      buckets[asset.kind].count += 1;
      buckets[asset.kind].bytes += asset.bytes;
    }
    return buckets;
  }, [backupPreview]);

  const manifestDetail = useMemo(() => {
    if (!backupPreview) {
      return isZh ? "正在盘点可备份资产…" : "Planning backup assets…";
    }
    const lines: string[] = [];
    for (const asset of backupPreview.assets) {
      lines.push(
        `${asset.archive_path}  ·  ${asset.display_name}  ·  ${assetKindLabel(asset.kind, isZh)}  ·  ${formatKb(asset.bytes)}  ·  ${
          asset.redacted
            ? isZh
              ? "✓ 已抹除明文密码"
              : "✓ redacted"
            : isZh
              ? "✓ 原样打包"
              : "✓ packed"
        }`,
      );
    }
    lines.push(
      isZh
        ? "manifest.json (schema 0.3-backup-1 + SHA-256)  ·  零密钥校验清单"
        : "manifest.json (schema 0.3-backup-1 + SHA-256)  ·  zero-secret verification manifest",
    );
    if (backupPreview.excluded.length > 0) {
      lines.push(
        "",
        isZh
          ? `已自动排除（${backupPreview.excluded.length}）`
          : `Excluded (${backupPreview.excluded.length})`,
      );
      for (const item of backupPreview.excluded) {
        lines.push(
          `- ${item.source_path}  ·  ${excludedReasonLabel(item.reason, isZh)}`,
        );
      }
    }
    return lines.join("\n");
  }, [backupPreview, isZh]);

  const handleFindingAction = async (finding: PortabilityFinding) => {
    if (finding.actionType === "copy") {
      const text = isZh ? finding.copyTextZh : finding.copyTextEn;
      if (!text) return;
      await copyTextToClipboard(text);
      setCopiedId(finding.id);
      window.setTimeout(() => {
        setCopiedId((prev) => (prev === finding.id ? null : prev));
      }, 1500);
      onCopied(isZh ? "已复制到剪贴板" : "Copied to clipboard");
      return;
    }
    const target = finding.targetPaths[0];
    if (target) {
      onReveal(target);
    }
  };

  if (!hasReport) {
    return (
      <section aria-label={isZh ? "备份与防绑死" : "Backup & Portability"}>
        <header className="sheet-head">
          <div className="sheet-title-wrap">
            <h1>
              {isZh
                ? "你的 AI Agent 配置与技能，随时安全打包带走"
                : "Your AI Agent configs & skills, ready to pack safely"}
            </h1>
            <p className="sheet-lead tabular">
              {isZh
                ? "扫描仅在本机读取已装 AI Agent 的配置，不会上传任何文件或密钥。"
                : "A local scan reads installed AI Agent configs on this Mac—nothing is ever uploaded."}
            </p>
          </div>
        </header>

        {scanError && (
          <div className="error-banner" role="alert">
            <span>{scanError}</span>
            <button type="button" className="btn-text" onClick={onRunCheckup}>
              {isZh ? "重试" : "Retry"}
            </button>
          </div>
        )}

        {scanning ? (
          <div className="state-panel" role="status" aria-live="polite">
            <h2>
              {isZh
                ? "正在扫描本地 AI Agent 配置…"
                : "Scanning local AI Agent setups…"}
            </h2>
            <p>
              {scanDetail ||
                (isZh
                  ? "正在读取已装 AI Agent 的规则、技能与 MCP 配置，全部在本地完成。"
                  : "Reading installed AI Agent rules, skills, and MCP configs offline.")}
            </p>
          </div>
        ) : (
          <div className="state-panel">
            <h2>
              {isZh
                ? "先做一次本地扫描，再打包安全备份"
                : "Run a local checkup first"}
            </h2>
            <p>
              {isZh
                ? "扫描仅在本机读取已装 AI Agent 的规则、技能与扩展配置，自动识别跨工具绑死风险，并准备好自动抹除密钥的安全备份清单。"
                : "AgentSense scans your local AI Agent rules, skills, and MCP configs offline to check cross-agent portability and prepare a secret-scrubbed backup list."}
            </p>
            <button type="button" className="btn-editorial" onClick={onRunCheckup}>
              {isZh ? "开始扫描" : "Run Checkup"}
            </button>
          </div>
        )}
      </section>
    );
  }

  return (
    <section aria-label={isZh ? "备份与防绑死" : "Backup & Portability"}>
      <header className="sheet-head">
        <div className="sheet-title-wrap">
          <h1>
            {isZh
              ? "你的 AI Agent 配置与技能，随时安全打包带走"
              : "Your AI Agent configs & skills, ready to pack safely"}
          </h1>
          <p className="sheet-lead tabular">
            {isZh ? (
              <>
                已为本机 <strong style={{ color: "var(--ink-1)", fontWeight: 600 }}>{agentCount}</strong>{" "}
                个 AI Agent 盘点出{" "}
                <strong style={{ color: "var(--ink-1)", fontWeight: 600 }}>{assetCount}</strong>{" "}
                项规则、技能与扩展配置（约 <span>{formatKb(archiveBytes)}</span>），纯离线自动抹掉明文密码，换电脑或切换 Agent 随时带走。
              </>
            ) : (
              <>
                Scanned <strong style={{ color: "var(--ink-1)", fontWeight: 600 }}>{agentCount}</strong>{" "}
                local AI Agents and found{" "}
                <strong style={{ color: "var(--ink-1)", fontWeight: 600 }}>{assetCount}</strong>{" "}
                rule, skill &amp; extension configs (~<span>{formatKb(archiveBytes)}</span>). 100% offline
                redaction of plaintext secrets—pack and move across machines or AI Agents anytime.
              </>
            )}
          </p>
        </div>
        <div className="score-monolith">
          <div className="score-block">
            <div className="score-caption">
              {isZh ? "可迁移健康分" : "Portability Score"}
            </div>
            <div className="score-big tabular">
              {portability.score}
              <span className="score-denom"> / 100</span>
            </div>
            <div className="score-after">
              {portability.score >= 100
                ? isZh
                  ? "跨工具迁移健康"
                  : "Ready to migrate"
                : isZh
                  ? "优化后预计 100 分"
                  : "100 after fixes"}
            </div>
          </div>
        </div>
      </header>

      {scanError && (
        <div className="error-banner" role="alert">
          <span>{scanError}</span>
          <button type="button" className="btn-text" onClick={onRunCheckup}>
            {isZh ? "重试" : "Retry"}
          </button>
        </div>
      )}

      <section
        className="bill-card backup-card"
        aria-label={isZh ? "本地安全备份包" : "Safe local backup"}
      >
        <div className="backup-card-top">
          <div className="backup-card-info">
            <h2 className="backup-card-title">
              {isZh ? "本地安全备份包（离线 ZIP）" : "Safe Local Backup (Offline ZIP)"}
            </h2>
            <div className="backup-metrics-line tabular">
              <span>
                {isZh ? "共 " : ""}
                <strong>{assetCount}</strong>
                {isZh ? " 项配置与技能" : " configs & skills"}
              </span>
              <span className="meta-sep">·</span>
              <span>
                {isZh ? "覆盖 " : "across "}
                <strong>{agentCount}</strong>
                {isZh ? " 个 AI Agent" : " AI Agents"}
              </span>
              <span className="meta-sep">·</span>
              <span>
                {isZh ? "预计体积 " : "estimated "}
                <strong>{formatKb(archiveBytes)}</strong>
              </span>
            </div>
            {breakdown && (
              <div className="backup-breakdown tabular">
                <span>
                  {isZh
                    ? `规则与指令文件 ${breakdown.instruction.count} 份（${formatKb(breakdown.instruction.bytes)}）`
                    : `Rules & instructions ${breakdown.instruction.count} (${formatKb(breakdown.instruction.bytes)})`}
                </span>
                <span className="meta-sep">·</span>
                <span>
                  {isZh
                    ? `技能文件 ${breakdown.skill.count} 项（${formatKb(breakdown.skill.bytes)}）`
                    : `Skills ${breakdown.skill.count} (${formatKb(breakdown.skill.bytes)})`}
                </span>
                <span className="meta-sep">·</span>
                <span>
                  {isZh
                    ? `MCP 工具配置 ${breakdown.mcp_config.count} 份（${formatKb(breakdown.mcp_config.bytes)}）`
                    : `MCP configs ${breakdown.mcp_config.count} (${formatKb(breakdown.mcp_config.bytes)})`}
                </span>
              </div>
            )}
            <div className="backup-path-line" title={suggestedPath}>
              {shortenHomePath(suggestedPath)} ·{" "}
              {isZh
                ? "附 SHA-256 manifest.json 清单"
                : "SHA-256 manifest.json included"}
            </div>
          </div>

          <div className="backup-actions">
            <button
              type="button"
              className="btn-editorial"
              disabled={exporting || scanning}
              aria-busy={exporting || scanning}
              onClick={onExport}
            >
              {exporting
                ? isZh
                  ? "正在导出…"
                  : "Exporting…"
                : isZh
                  ? "一键导出安全备份包"
                  : "Export Safe Backup"}
            </button>
            <span className="backup-actions-sub">
              {isZh ? "纯离线打包 · 零云端上传" : "100% offline · zero upload"}
            </span>
          </div>
        </div>

        {backupError && (
          <div className="error-banner" role="alert" style={{ marginTop: "12px" }}>
            <span>{backupError}</span>
            <button
              type="button"
              className="btn-text"
              disabled={exporting || scanning}
              onClick={onExport}
            >
              {isZh ? "重试导出" : "Retry Export"}
            </button>
          </div>
        )}

        <div
          className={`callout-warm backup-callout ${
            redactedCount > 0 ? "" : "callout-safe"
          }`}
        >
          <span className="callout-dot" aria-hidden="true" />
          <div>
            {redactedCount > 0 ? (
              isZh ? (
                <>
                  <strong>已为您自动抹掉 {redactedCount} 处明文密码</strong>
                  （在备份副本中替换为 <code>&lt;REDACTED_BY_AGENTSENSE&gt;</code>{" "}
                  占位并记入清单，原文件不会被改写）。钥匙串密钥、项目{" "}
                  <code>.env</code> 与隔离区绝不入包。
                </>
              ) : (
                <>
                  <strong>
                    Auto-redacted {redactedCount} plaintext{" "}
                    {redactedCount === 1 ? "secret" : "secrets"} for you
                  </strong>{" "}
                  (replaced with <code>&lt;REDACTED_BY_AGENTSENSE&gt;</code> in the
                  backup copy and listed in the manifest; originals stay untouched).
                  Keychain keys, project <code>.env</code>, and Quarantine are never
                  included.
                </>
              )
            ) : isZh ? (
              <>
                未检出明文密码，所有配置均可直接安全归档。钥匙串密钥、项目{" "}
                <code>.env</code> 与隔离区绝不入包。
              </>
            ) : (
              <>
                No plaintext secrets detected—everything can be archived safely.
                Keychain keys, project <code>.env</code>, and Quarantine are never
                included.
              </>
            )}
          </div>
        </div>

        {exported && (
          <div className="backup-success" role="status">
            <div className="backup-success-info">
              <div className="backup-success-title">
                {isZh ? "已导出安全备份包" : "Safe backup exported"} ·{" "}
                <strong>{exported.archive_name}</strong>
              </div>
              <div className="backup-success-meta tabular">
                SHA-256 <code>{exported.sha256.slice(0, 12)}…</code> ·{" "}
                {formatKb(exported.bytes)} ({exported.bytes.toLocaleString("en-US")} B)
                {" · "}
                {isZh
                  ? `自动脱敏 ${exported.redacted_secret_count} 处`
                  : `${exported.redacted_secret_count} auto-redacted`}
              </div>
            </div>
            <button
              type="button"
              className="btn-editorial-ghost"
              onClick={() => onReveal(exported.archive_path)}
            >
              {isZh ? "在访达查看" : "Reveal in Finder"}
            </button>
          </div>
        )}

        <details className="tech-details">
          <summary>
            {isZh
              ? `查看本次将打包的 ${assetCount} 项清单与脱敏明细`
              : `Inspect ${assetCount} assets & redaction details`}
          </summary>
          <div className="tech-body">{manifestDetail}</div>
        </details>
      </section>

      <div className="findings-head">
        <h2>{isZh ? "跨工具防绑死建议" : "Portability Checkup"}</h2>
        <div className="findings-summary-note tabular">
          {issueCount > 0 ? (
            isZh ? (
              <>
                共 <strong>{issueCount}</strong> 项待优化 · 优化后可跨工具无痛迁移
              </>
            ) : (
              <>
                <strong>{issueCount}</strong>{" "}
                {issueCount === 1 ? "item" : "items"} to optimize · ready for smooth
                cross-tool migration
              </>
            )
          ) : isZh ? (
            "全部通过"
          ) : (
            "All clear"
          )}
        </div>
      </div>

      {findings.length === 0 ? (
        <div className="state-panel" style={{ marginTop: "14px" }}>
          <h2>
            {isZh ? "跨工具迁移很健康" : "Ready to migrate across tools"}
          </h2>
          <p>
            {isZh
              ? "所有技能与配置均无锁死隐患，随时可以换电脑或切换 AI Agent。"
              : "No lock-in risks found in your skills and configs—move across machines or AI Agents freely."}
          </p>
        </div>
      ) : (
        <div>
          {findings.map((finding) => {
            const kindCls =
              finding.category === "danger"
                ? "kind-danger"
                : finding.category === "warning"
                  ? "kind-upgrade"
                  : "kind-prune";
            const impactCls =
              finding.category === "danger"
                ? "risk"
                : finding.category === "warning"
                  ? "upgrade"
                  : "save";
            const actionCls =
              finding.category === "danger"
                ? "btn-editorial-ghost btn-editorial-risk"
                : "btn-editorial-ghost";
            return (
              <article key={finding.id} className="finding-row">
                <div className={`kind-col ${kindCls}`}>
                  <span className="kind-head">
                    <span className="kind-dot" aria-hidden="true" />
                    <span>
                      {isZh ? finding.kindLabelZh : finding.kindLabelEn}
                    </span>
                  </span>
                  <span className="kind-sub">
                    {finding.ruleId} · ×{finding.count}
                  </span>
                </div>

                <div className="finding-main">
                  <h3>{isZh ? finding.titleZh : finding.titleEn}</h3>
                  <div className="finding-meta">
                    {isZh ? finding.metaZh : finding.metaEn}
                  </div>
                  <p className="finding-eli5">
                    {isZh ? finding.eli5Zh : finding.eli5En}
                  </p>
                  <details className="tech-details">
                    <summary>{isZh ? "路径与依据" : "Paths & Details"}</summary>
                    <div className="tech-body">
                      {isZh ? finding.detailZh : finding.detailEn}
                    </div>
                  </details>
                </div>

                <div className="finding-action-col">
                  <span className={`impact-caption tabular ${impactCls}`}>
                    {isZh ? finding.impactZh : finding.impactEn}
                  </span>
                  <button
                    type="button"
                    className={actionCls}
                    onClick={() => void handleFindingAction(finding)}
                  >
                    {copiedId === finding.id
                      ? isZh
                        ? "已复制 ✓"
                        : "Copied ✓"
                      : isZh
                        ? finding.actionLabelZh
                        : finding.actionLabelEn}
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}
