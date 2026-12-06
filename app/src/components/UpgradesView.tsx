import { useLocale } from "../contexts/LocaleContext";
import type { CuratedRulesInfo, PrescriptionAction, PrescriptionItem } from "../lib/contract.generated";
import type { CheckupMetrics } from "../lib/metrics";
import { FindingRow } from "./FindingRow";

interface UpgradesViewProps {
  metrics: CheckupMetrics;
  rulesInfo: CuratedRulesInfo | null;
  busyRxId: string | null;
  onAction: (rx: PrescriptionItem, action: PrescriptionAction) => Promise<void>;
  onOpenPrefsRules: () => void;
}

export function UpgradesView({
  metrics,
  rulesInfo,
  busyRxId,
  onAction,
  onOpenPrefsRules,
}: UpgradesViewProps) {
  const { isZh } = useLocale();
  const upgrades = metrics.activeRx.filter((r) => r.category === "upgrade");

  return (
    <section aria-label={isZh ? "官方升级" : "Upgrades"}>
      <header className="sheet-head">
        <div className="sheet-title-wrap">
          <h1>{isZh ? "官方升级" : "Official Upgrades"}</h1>
          <p className="sheet-lead">
            {isZh ? (
              <>
                基于内置映射表
                {rulesInfo
                  ? `（v${rulesInfo.version} · ${rulesInfo.mapping_count} 组）`
                  : ""}
                与本机已装插件，筛出可换用官方维护版的技能。
              </>
            ) : (
              <>
                Matches loose community skills against the curated registry
                {rulesInfo
                  ? ` (v${rulesInfo.version} · ${rulesInfo.mapping_count} entries)`
                  : ""}{" "}
                and locally installed official plugins.
              </>
            )}
          </p>
        </div>
        <div className="score-monolith">
          <button
            type="button"
            className="btn-editorial-ghost"
            onClick={onOpenPrefsRules}
          >
            {isZh ? "规则表" : "Registry"}
          </button>
        </div>
      </header>

      <div style={{ marginTop: "8px" }}>
        {upgrades.length === 0 ? (
          <div className="state-panel">
            <h2>
              {isZh ? "暂无可替换的旧版技能" : "No official upgrades pending"}
            </h2>
            <p>
              {isZh
                ? "未检测到落后于官方维护版本的手动副本。"
                : "No standalone copies superseded by official vendor plugins were found."}
            </p>
          </div>
        ) : (
          upgrades.map((rx) => (
            <FindingRow
              key={rx.id}
              rx={rx}
              busy={busyRxId === rx.id}
              onAction={onAction}
            />
          ))
        )}
      </div>
    </section>
  );
}
