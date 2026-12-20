import { useLocale } from "../contexts/LocaleContext";
import type { ByokConfig } from "../lib/contract.generated";
import { formatTokens, type CheckupMetrics } from "../lib/metrics";
import { getProviderPreset, getProviderShortLabel } from "../lib/providers";

export type NavChapter = "report" | "bills" | "upgrades" | "quarantine" | "backup";

interface SidebarRailProps {
  nav: NavChapter;
  onSelectNav: (next: NavChapter) => void;
  onJumpAgentBill: (agentId: string) => void;
  metrics: CheckupMetrics;
  quarantineCount: number;
  scanning: boolean;
  byokConfig: ByokConfig;
  onOpenPrefs: () => void;
  onOpenExport: () => void;
}

function NavIcon({ kind }: { kind: NavChapter }) {
  switch (kind) {
    case "report":
      return (
        <svg className="nav-icon" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path
            d="M2.2 8.4h2.5l1.6-4.2 2.4 7.6 1.7-3.4h3.4"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "bills":
      return (
        <svg className="nav-icon" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path
            d="M3 12.5V8.5M8 12.5V3.5M13 12.5V6.2"
            stroke="currentColor"
            strokeWidth="1.6"
            strokeLinecap="round"
          />
        </svg>
      );
    case "upgrades":
      return (
        <svg className="nav-icon" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <circle cx="8" cy="8" r="5.8" stroke="currentColor" strokeWidth="1.4" />
          <path
            d="M8 10.7V5.4M5.7 7.6 8 5.3l2.3 2.3"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "quarantine":
      return (
        <svg className="nav-icon" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <rect
            x="2.3"
            y="3"
            width="11.4"
            height="3"
            rx="1"
            stroke="currentColor"
            strokeWidth="1.4"
          />
          <path
            d="M3.3 6v6.2a1 1 0 0 0 1 1h7.4a1 1 0 0 0 1-1V6M6.4 9h3.2"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinecap="round"
          />
        </svg>
      );
    case "backup":
      return (
        <svg className="nav-icon" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path
            d="M8 2.2 13 4.2v3.7c0 3.1-2.1 5.1-5 6-2.9-.9-5-2.9-5-6V4.2L8 2.2Z"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinejoin="round"
          />
          <path
            d="M6.1 8.1 7.5 9.5 10.2 6.6"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
  }
}

export function SidebarRail({
  nav,
  onSelectNav,
  onJumpAgentBill,
  metrics,
  quarantineCount,
  scanning,
  byokConfig,
  onOpenPrefs,
  onOpenExport,
}: SidebarRailProps) {
  const { locale, isZh } = useLocale();
  const preset = getProviderPreset(byokConfig.provider);
  const byokReady =
    byokConfig.enabled &&
    (byokConfig.has_api_key || byokConfig.provider === "ollama");

  const aiModelLabel =
    byokConfig.model.trim() !== ""
      ? byokConfig.model
      : getProviderShortLabel(preset, locale);

  const navItems: readonly { id: NavChapter; label: string; count: number }[] = [
    { id: "report", label: isZh ? "概览" : "Overview", count: metrics.counts.all },
    { id: "bills", label: isZh ? "Token 账单" : "Token Bills", count: metrics.agents.length },
    { id: "upgrades", label: isZh ? "官方升级" : "Upgrades", count: metrics.counts.upgrade },
    { id: "quarantine", label: isZh ? "隔离区" : "Quarantine", count: quarantineCount },
    {
      id: "backup",
      label: isZh ? "备份与防绑死" : "Backup & Portability",
      count: metrics.portability.issueCount,
    },
  ];

  return (
    <aside className="rail">
      <div>
        <div className="rail-top-bar" data-tauri-drag-region>
          {scanning && (
            <span className="rail-scanning">
              <span className="pulse-dot" aria-hidden="true" />
              {isZh ? "扫描中" : "Scanning"}
            </span>
          )}
        </div>

        <div className="brand" data-tauri-drag-region>
          <img
            src="/brand-icon.png"
            width={26}
            height={26}
            alt=""
            aria-hidden="true"
            style={{ display: "block", borderRadius: "6px" }}
          />
          <span className="brand-title">AgentSense</span>
        </div>

        <nav className="nav-list" aria-label={isZh ? "主导航" : "Primary navigation"}>
          {navItems.map((item) => (
            <button
              key={item.id}
              type="button"
              className="nav-btn"
              title={item.label}
              aria-current={nav === item.id ? "page" : undefined}
              onClick={() => onSelectNav(item.id)}
            >
              <span className="nav-btn-left">
                <NavIcon kind={item.id} />
                <span>{item.label}</span>
              </span>
              <span className="nav-num tabular">{item.count}</span>
            </button>
          ))}
        </nav>

        <div className="rail-section-title">{isZh ? "已装 AI Agent" : "Agents"}</div>
        <div className="agent-mini-list tabular">
          {metrics.agents.length === 0 ? (
            <div
              style={{
                padding: "4px 10px",
                fontSize: "12px",
                color: "var(--ink-3)",
              }}
            >
              {scanning ? (isZh ? "正在扫描…" : "Scanning…") : isZh ? "暂无数据" : "No agents"}
            </div>
          ) : (
            metrics.agents.map((ag) => {
              const dotColor =
                ag.trimTokens >= 1500
                  ? "var(--terra)"
                  : ag.trimTokens > 0
                    ? "var(--amber)"
                    : "var(--sage)";
              return (
                <button
                  key={ag.bill.id}
                  type="button"
                  className="agent-mini"
                  onClick={() => onJumpAgentBill(ag.bill.id)}
                  title={
                    isZh
                      ? `${ag.bill.display_name} · ${formatTokens(ag.totalTokens)} tok/轮`
                      : `${ag.bill.display_name} · ${formatTokens(ag.totalTokens)} tok/turn`
                  }
                >
                  <span className="agent-mini-left">
                    <span className="dot" style={{ background: dotColor }} />
                    <span className="agent-mini-name">
                      {ag.bill.display_name}
                    </span>
                  </span>
                  <span>{formatTokens(ag.totalTokens)}</span>
                </button>
              );
            })
          )}
        </div>
      </div>

      <div className="rail-footer">
        <button
          type="button"
          className="byok-pill"
          onClick={onOpenPrefs}
          title={isZh ? "配置自有模型（可选）" : "Configure optional BYOK model"}
        >
          <span className="byok-pill-left">
            <span
              className="dot"
              style={{
                background: byokReady ? "var(--sage)" : "var(--ink-3)",
              }}
            />
            <span className="byok-pill-label">
              {byokReady ? aiModelLabel : isZh ? "模型复诊" : "AI Review"}
            </span>
          </span>
          <span
            className="byok-pill-state"
            style={{ color: byokReady ? "var(--sage)" : "var(--ink-3)" }}
          >
            {byokReady ? (isZh ? "已连接" : "Ready") : isZh ? "未启用 ›" : "Off ›"}
          </span>
        </button>

        <div className="rail-actions">
          <button type="button" className="rail-link" onClick={onOpenExport}>
            {isZh ? "导出报告" : "Export Report"}
          </button>
          <button type="button" className="rail-link" onClick={onOpenPrefs}>
            {isZh ? "设置 ⌘," : "Settings ⌘,"}
          </button>
        </div>
      </div>
    </aside>
  );
}
