import { useState } from "react";
import { useLocale } from "../contexts/LocaleContext";
import type { PrescriptionAction, PrescriptionItem } from "../lib/contract.generated";

interface FindingRowProps {
  rx: PrescriptionItem;
  busy?: boolean;
  onAction: (rx: PrescriptionItem, action: PrescriptionAction) => Promise<void> | void;
}

export function FindingRow({ rx, busy = false, onAction }: FindingRowProps) {
  const { isZh } = useLocale();
  const [copiedSlot, setCopiedSlot] = useState<"primary" | "secondary" | null>(null);

  const kindCls = rx.source === "byok_ai" ? "kind-ai" : `kind-${rx.category}`;
  const primaryBtnCls =
    rx.category === "danger"
      ? "btn-editorial-ghost btn-editorial-risk"
      : rx.primary_action.action_type === "quarantine" && rx.token_save >= 500
        ? "btn-editorial"
        : "btn-editorial-ghost";

  const handleTrigger = async (
    action: PrescriptionAction,
    slot: "primary" | "secondary",
  ) => {
    await onAction(rx, action);
    if (action.action_type === "copy") {
      setCopiedSlot(slot);
      window.setTimeout(() => {
        setCopiedSlot((prev) => (prev === slot ? null : prev));
      }, 1500);
    }
  };

  return (
    <article className="finding-row">
      <div className={`kind-col ${kindCls}`}>
        <span className="kind-head">
          <span className="kind-dot" aria-hidden="true" />
          <span>{rx.kind_label}</span>
        </span>
        <span className="kind-sub">{rx.rule_id}</span>
      </div>

      <div className="finding-main">
        <h3>{rx.title}</h3>
        <div className="finding-meta">{rx.agents.join(" · ")}</div>
        <p className="finding-eli5">{rx.eli5}</p>

        {rx.diagram && (
          <div className="diagram-inline">
            <span className="diag-text">{rx.diagram.left_label}</span>
            <svg width="20" height="10" viewBox="0 0 20 10" aria-hidden="true">
              <path
                d="M1 5h16M13 1.5L17 5l-4 3.5"
                fill="none"
                stroke="var(--terra)"
                strokeWidth="1.5"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
            <span className="diag-text">
              <strong>{rx.diagram.right_title}</strong> · {rx.diagram.right_meta}
            </span>
          </div>
        )}

        <details className="tech-details">
          <summary>{isZh ? "路径与依据" : "Paths & Details"}</summary>
          <div className="tech-body">{rx.tech_detail}</div>
        </details>
      </div>

      <div className="finding-action-col">
        <span className={`impact-caption tabular ${rx.impact_tone}`}>
          {rx.impact_text}
        </span>

        <button
          type="button"
          className={primaryBtnCls}
          disabled={busy}
          onClick={() => handleTrigger(rx.primary_action, "primary")}
        >
          {copiedSlot === "primary"
            ? isZh
              ? "已复制 ✓"
              : "Copied ✓"
            : rx.primary_action.label}
        </button>

        {rx.secondary_action && (
          <button
            type="button"
            className="btn-text"
            disabled={busy}
            onClick={() =>
              rx.secondary_action && handleTrigger(rx.secondary_action, "secondary")
            }
          >
            {copiedSlot === "secondary"
              ? isZh
                ? "已复制 ✓"
                : "Copied ✓"
              : rx.secondary_action.label}
          </button>
        )}
      </div>
    </article>
  );
}
