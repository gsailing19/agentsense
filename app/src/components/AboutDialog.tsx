import { useEffect, useRef } from "react";
import { useLocale } from "../contexts/LocaleContext";

interface AboutDialogProps {
  open: boolean;
  rulesVersion: string;
  onClose: () => void;
}

export function AboutDialog({ open, rulesVersion, onClose }: AboutDialogProps) {
  const { isZh } = useLocale();
  const dlgRef = useRef<HTMLDialogElement | null>(null);
  const titleRef = useRef<HTMLHeadingElement | null>(null);

  useEffect(() => {
    const dlg = dlgRef.current;
    if (!dlg) return;
    if (open) {
      if (!dlg.open) {
        dlg.showModal();
        titleRef.current?.focus({ preventScroll: true });
      }
    } else if (dlg.open) {
      dlg.close();
    }
  }, [open]);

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
      aria-labelledby="about-dialog-title"
      style={{ width: "min(400px, calc(100vw - 32px))" }}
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
          <h2 id="about-dialog-title" ref={titleRef} tabIndex={-1}>
            {isZh ? "关于 AgentSense" : "About AgentSense"}
          </h2>
          <button
            type="button"
            className="btn-icon-close"
            aria-label={isZh ? "关闭关于窗口" : "Close About"}
            onClick={onClose}
          >
            ✕
          </button>
        </div>

        <div className="dialog-body" style={{ textAlign: "center" }}>
          <svg
            width="44"
            height="44"
            viewBox="0 0 100 100"
            aria-hidden="true"
            style={{ marginBottom: "10px" }}
          >
            <rect width="100" height="100" rx="22" fill="#1A1918" />
            <path d="M 50 6 L 88 92 L 73 92 L 50 20 Z" fill="#FAF8F4" />
            <path d="M 50 6 L 12 92 L 27 92 L 50 20 Z" fill="#D6CFC2" />
            <circle
              cx="50"
              cy="46"
              r="13"
              fill="none"
              stroke="#C85F3B"
              strokeWidth="3.2"
            />
            <circle cx="50" cy="46" r="4.5" fill="#FAF8F4" />
          </svg>
          <div
            style={{
              fontFamily: "var(--font-serif)",
              fontSize: "19px",
              fontWeight: 600,
              marginBottom: "4px",
            }}
          >
            AgentSense 0.2.0
          </div>
          <p style={{ margin: "0 0 14px", color: "var(--ink-2)", fontSize: "13px" }}>
            {isZh
              ? "本地多 AI 助手上下文体检与精简工具"
              : "Local checkup & subtraction advisor for AI agents"}
          </p>
          <div
            className="callout-warm"
            style={{ marginTop: 0, textAlign: "left", fontSize: "12.5px" }}
          >
            <div>
              {isZh
                ? "• 本地离线扫描，不上传代码与路径"
                : "• 100% offline local scan—no code or paths leave your Mac"}
            </div>
            <div>
              {isZh
                ? "• API Key 仅存 macOS 钥匙串"
                : "• BYOK API keys stored exclusively in macOS Keychain"}
            </div>
            <div>
              {isZh
                ? `• 规则表 v${rulesVersion} · MIT 开源`
                : `• Registry v${rulesVersion} · MIT Open Source`}
            </div>
          </div>
        </div>

        <div className="dialog-foot">
          <span
            style={{
              fontFamily: "var(--font-mono)",
              fontSize: "11.5px",
              color: "var(--ink-3)",
            }}
          >
            github.com/gsailing19/agentsense
          </span>
          <button type="button" className="btn-editorial" onClick={onClose}>
            {isZh ? "好的" : "Done"}
          </button>
        </div>
      </div>
    </dialog>
  );
}
