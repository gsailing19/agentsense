import { useEffect, useRef, useState } from "react";
import { useLocale } from "../contexts/LocaleContext";
import type { CheckupReport, QuarantineRecord } from "../lib/contract.generated";
import { copyTextToClipboard } from "../lib/ipc";
import { buildMarkdownReport, formatTokens, type CheckupMetrics } from "../lib/metrics";

interface ExportReportDialogProps {
  open: boolean;
  report: CheckupReport | null;
  metrics: CheckupMetrics;
  quarantine: QuarantineRecord[];
  onClose: () => void;
  onCopied: () => void;
}

export function ExportReportDialog({
  open,
  report,
  metrics,
  quarantine,
  onClose,
  onCopied,
}: ExportReportDialogProps) {
  const { locale, isZh } = useLocale();
  const dlgRef = useRef<HTMLDialogElement | null>(null);
  const titleRef = useRef<HTMLHeadingElement | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    const dlg = dlgRef.current;
    if (!dlg) return;
    if (open) {
      setCopied(false);
      if (!dlg.open) {
        dlg.removeAttribute("data-closing");
        dlg.showModal();
        titleRef.current?.focus({ preventScroll: true });
      }
    } else if (dlg.open) {
      dlg.close();
    }
  }, [open]);

  const markdown = buildMarkdownReport(report, metrics, quarantine, locale);

  const handleBackdropClick = (e: React.MouseEvent<HTMLDialogElement>) => {
    const dlg = dlgRef.current;
    if (!dlg || e.target !== dlg) return;
    if ("closedBy" in HTMLDialogElement.prototype) return;
    const r = dlg.getBoundingClientRect();
    const inside =
      r.top <= e.clientY &&
      e.clientY <= r.bottom &&
      r.left <= e.clientX &&
      e.clientX <= r.right;
    if (!inside) onClose();
  };

  return (
    <dialog
      ref={dlgRef}
      {...({ closedby: "any" } as Record<string, string>)}
      aria-labelledby="export-dialog-title"
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClose={() => {
        if (open) onClose();
      }}
      onClick={handleBackdropClick}
    >
      <div className="dialog-shell">
        <div className="dialog-head">
          <h2 id="export-dialog-title" ref={titleRef} tabIndex={-1}>
            {isZh ? "导出报告" : "Export Report"}
          </h2>
          <button
            type="button"
            className="btn-icon-close"
            aria-label={isZh ? "关闭导出窗口" : "Close Export"}
            onClick={onClose}
          >
            ✕
          </button>
        </div>

        <div className="dialog-body">
          <div className="report-hero tabular">
            <div>
              <div className="rep-label">{isZh ? "健康分" : "Health Score"}</div>
              <div className="rep-val good">
                {metrics.baseScore} → {metrics.score}
              </div>
            </div>
            <div>
              <div className="rep-label">{isZh ? "本次已省" : "Saved"}</div>
              <div className="rep-val good">
                {formatTokens(metrics.realizedTrim)} tok
              </div>
            </div>
            <div>
              <div className="rep-label">{isZh ? "隔离区" : "Quarantine"}</div>
              <div className="rep-val">
                {isZh
                  ? `${quarantine.length} 项`
                  : `${quarantine.length} ${quarantine.length === 1 ? "item" : "items"}`}
              </div>
            </div>
          </div>
          <div className="tech-body">{markdown}</div>
        </div>

        <div className="dialog-foot">
          <span style={{ fontSize: "12px", color: "var(--ink-3)" }}>
            {isZh
              ? "仅含脱敏统计，不含密钥与源码"
              : "Redacted summary only—no keys or source code"}
          </span>
          <div className="dialog-foot-right">
            <button type="button" className="btn-text" onClick={onClose}>
              {isZh ? "关闭" : "Close"}
            </button>
            <button
              type="button"
              className="btn-editorial"
              onClick={async () => {
                await copyTextToClipboard(markdown);
                setCopied(true);
                onCopied();
                window.setTimeout(() => setCopied(false), 1800);
              }}
            >
              {copied
                ? isZh
                  ? "已复制 ✓"
                  : "Copied ✓"
                : isZh
                  ? "复制 Markdown"
                  : "Copy Markdown"}
            </button>
          </div>
        </div>
      </div>
    </dialog>
  );
}
