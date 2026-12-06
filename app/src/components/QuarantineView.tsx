import { useState } from "react";
import { useLocale } from "../contexts/LocaleContext";
import type { QuarantineRecord } from "../lib/contract.generated";
import { formatTimeShort, formatTokens, shortenHomePath } from "../lib/metrics";

interface QuarantineViewProps {
  records: QuarantineRecord[];
  allSavedTokens: number;
  busyId: string | null;
  onRestore: (id: string) => Promise<void>;
  onPurge: (id: string) => Promise<void>;
}

export function QuarantineView({
  records,
  allSavedTokens,
  busyId,
  onRestore,
  onPurge,
}: QuarantineViewProps) {
  const { locale, isZh } = useLocale();
  const [confirmPurgeId, setConfirmPurgeId] = useState<string | null>(null);

  return (
    <section aria-label={isZh ? "隔离区" : "Quarantine"}>
      <header className="sheet-head">
        <div className="sheet-title-wrap">
          <h1>{isZh ? "隔离区" : "Quarantine"}</h1>
          <p className="sheet-lead">
            {isZh ? (
              <>
                已停用项目移至 <code>~/.agentsense/quarantine/</code>
                ，保留原结构，随时可还原。
              </>
            ) : (
              <>
                Disabled items move atomically to{" "}
                <code>~/.agentsense/quarantine/</code> with full structure preserved for instant restore.
              </>
            )}
          </p>
        </div>
        <div className="score-monolith">
          <div className="score-block">
            <div className="score-big tabular" style={{ fontSize: "28px" }}>
              {formatTokens(allSavedTokens)}
            </div>
            <div className="score-after">
              {isZh ? "已省 tok / 轮" : "saved tok / turn"}
            </div>
          </div>
        </div>
      </header>

      {records.length === 0 ? (
        <div className="state-panel">
          <h2>{isZh ? "隔离区为空" : "Quarantine is empty"}</h2>
          <p>
            {isZh
              ? "停用的技能会暂存在这里，需要时可一键恢复原位置。"
              : "Disabled skills are held here safely and can be restored to their original paths anytime."}
          </p>
        </div>
      ) : (
        <div style={{ marginTop: "10px" }}>
          {records.map((q) => {
            const isBusy = busyId === q.id;
            const confirming = confirmPurgeId === q.id;
            const shortPaths = q.original_paths.map(shortenHomePath);
            const pathDisplay =
              shortPaths.length <= 2
                ? shortPaths.join(" · ")
                : isZh
                  ? `${shortPaths[0]} 等 ${shortPaths.length} 处`
                  : `${shortPaths[0]} (+${shortPaths.length - 1} more)`;

            return (
              <article key={q.id} className="q-card">
                <div className="q-card-main">
                  <div className="q-card-title">{q.display_name}</div>
                  <div className="q-card-path">
                    {q.agent_name} · {pathDisplay}
                  </div>
                  <div className="q-card-meta">
                    {formatTimeShort(q.quarantined_at, locale)} ·{" "}
                    <span
                      style={{ color: "var(--sage)", fontWeight: 600 }}
                      className="tabular"
                    >
                      {isZh
                        ? `省 ${formatTokens(q.saved_tokens)} tok/轮`
                        : `Saved ${formatTokens(q.saved_tokens)} tok/turn`}
                    </span>
                  </div>
                </div>

                <div className="q-card-actions">
                  {confirming ? (
                    <>
                      <button
                        type="button"
                        className="btn-editorial-ghost btn-editorial-risk"
                        disabled={isBusy}
                        onClick={async () => {
                          setConfirmPurgeId(null);
                          await onPurge(q.id);
                        }}
                      >
                        {isZh ? "确认删除" : "Confirm Delete"}
                      </button>
                      <button
                        type="button"
                        className="btn-text"
                        disabled={isBusy}
                        onClick={() => setConfirmPurgeId(null)}
                      >
                        {isZh ? "取消" : "Cancel"}
                      </button>
                    </>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="btn-editorial"
                        disabled={isBusy}
                        onClick={() => onRestore(q.id)}
                      >
                        {isBusy
                          ? isZh
                            ? "还原中…"
                            : "Restoring…"
                          : isZh
                            ? "还原"
                            : "Restore"}
                      </button>
                      <button
                        type="button"
                        className="btn-text btn-text-danger"
                        disabled={isBusy}
                        onClick={() => setConfirmPurgeId(q.id)}
                      >
                        {isZh ? "永久删除" : "Delete"}
                      </button>
                    </>
                  )}
                </div>
              </article>
            );
          })}
        </div>
      )}
    </section>
  );
}
