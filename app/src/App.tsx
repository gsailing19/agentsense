import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { AboutDialog } from "./components/AboutDialog";
import { BackupView } from "./components/BackupView";
import { BillsView } from "./components/BillsView";
import { ExportReportDialog } from "./components/ExportReportDialog";
import { PreferencesDialog, type PrefTab } from "./components/PreferencesDialog";
import { QuarantineView } from "./components/QuarantineView";
import { ReportView, type FilterCategory } from "./components/ReportView";
import { SidebarRail, type NavChapter } from "./components/SidebarRail";
import { Toast } from "./components/Toast";
import { UpgradesView } from "./components/UpgradesView";
import { LocaleProvider, useLocale } from "./contexts/LocaleContext";
import { ThemeProvider } from "./contexts/ThemeContext";
import {
  cancel_checkup,
  delete_byok_key,
  get_app_config,
  get_byok_config,
  get_curated_rules_info,
  list_quarantine,
  load_checkup,
  preview_byok_payload,
  purge_quarantine_item,
  quarantine_item,
  refresh_curated_rules,
  restore_quarantine_item,
  reveal_in_finder,
  run_byok_diagnosis,
  run_checkup,
  save_byok_config,
  set_app_config,
  test_byok_connection,
} from "./lib/contract.generated";
import type { BackupExportResult, BackupPreview, ByokConfig, ByokDiagnosisResult, ByokPayloadPreview, ByokTestResult, CheckupProgressEvent, CheckupReport, CuratedRulesInfo, PrescriptionAction, PrescriptionItem, QuarantineRecord, SaveByokConfigRequest, SkillBillItem } from "./lib/contract.generated";
import { buildDevExportedBackup, buildDevPreviewFixture, copyTextToClipboard, exportLocalBackup, isDevPreviewDemoMode, isTauriRuntime, previewLocalBackup, subscribeTauriEvent } from "./lib/ipc";
import { computeCheckupMetrics, formatTokens, shortenHomePath } from "./lib/metrics";

const DEFAULT_BYOK: ByokConfig = {
  enabled: false,
  provider: "xai",
  model: "grok-4-1-fast",
  endpoint: "https://api.x.ai/v1",
  has_api_key: false,
};

function readInitialNav(): NavChapter {
  try {
    const params = new URLSearchParams(window.location.search);
    const q = params.get("view") ?? params.get("nav");
    if (
      q === "report" ||
      q === "bills" ||
      q === "upgrades" ||
      q === "quarantine" ||
      q === "backup"
    ) {
      return q;
    }
    if (q === "overview") return "report";
  } catch {
    // Ignore URL parsing errors
  }
  return "report";
}

function readInitialPrefTab(): PrefTab {
  try {
    const q = new URLSearchParams(window.location.search).get("tab");
    if (q === "byok" || q === "appearance" || q === "rules") {
      return q;
    }
  } catch {
    // Ignore URL parsing errors
  }
  return "byok";
}

function AgentSenseApp() {
  const { locale, isZh, ready: localeReady } = useLocale();

  const [nav, setNav] = useState<NavChapter>(readInitialNav);
  const [filter, setFilter] = useState<FilterCategory>("all");
  const [focusedAgentId, setFocusedAgentId] = useState<string | null>(null);

  const [report, setReport] = useState<CheckupReport | null>(null);
  const [quarantine, setQuarantine] = useState<QuarantineRecord[]>([]);
  const [byokConfig, setByokConfig] = useState<ByokConfig>(DEFAULT_BYOK);
  const [byokDiagnosis, setByokDiagnosis] = useState<ByokDiagnosisResult | null>(null);
  const [rulesInfo, setRulesInfo] = useState<CuratedRulesInfo | null>(null);
  const [scanRoot, setScanRoot] = useState<string>("~");
  const [backupPreview, setBackupPreview] = useState<BackupPreview | null>(null);
  const [exportedBackup, setExportedBackup] = useState<BackupExportResult | null>(null);
  const [exportingBackup, setExportingBackup] = useState(false);
  const [backupError, setBackupError] = useState<string | null>(null);

  const [scanning, setScanning] = useState(false);
  const [progress, setProgress] = useState<CheckupProgressEvent | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [byokRunning, setByokRunning] = useState(false);
  const [busyRxId, setBusyRxId] = useState<string | null>(null);
  const [busySkillId, setBusySkillId] = useState<string | null>(null);
  const [busyQuarantineId, setBusyQuarantineId] = useState<string | null>(null);

  const [prefsOpen, setPrefsOpen] = useState(false);
  const [prefsTab, setPrefsTab] = useState<PrefTab>(readInitialPrefTab);
  const [exportOpen, setExportOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);

  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const [undoQuarantineId, setUndoQuarantineId] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);
  const initializedRef = useRef(false);
  const prevLocaleRef = useRef(locale);

  const scheduleToastDismiss = useCallback((durationMs: number) => {
    if (toastTimerRef.current !== null) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToastMsg(null);
      setUndoQuarantineId(null);
      toastTimerRef.current = null;
    }, durationMs);
  }, []);

  const showToast = useCallback(
    (msg: string, undoId: string | null = null) => {
      setToastMsg(msg);
      setUndoQuarantineId(undoId);
      scheduleToastDismiss(undoId ? 7500 : 4200);
    },
    [scheduleToastDismiss],
  );

  const refreshBackupPreview = useCallback(async () => {
    try {
      const preview = await previewLocalBackup();
      setBackupPreview(preview);
      return preview;
    } catch {
      setBackupPreview(null);
      return null;
    }
  }, []);

  const handleRunCheckup = useCallback(
    async (opts?: { silentToast?: boolean; targetLocale?: "en" | "zh"; targetRoot?: string }) => {
      const activeLocale = opts?.targetLocale ?? locale;
      const activeZh = activeLocale === "zh";
      const activeRoot = (opts?.targetRoot ?? scanRoot).trim() || undefined;

      setScanning(true);
      setError(null);
      setBackupError(null);
      setProgress({
        phase: "detecting",
        detail: activeZh
          ? "正在探测本机已安装的 AI Agent 环境..."
          : "Detecting installed local AI agents…",
        completed: 0,
        total: 10,
      });

      if (!isTauriRuntime()) {
        window.setTimeout(() => {
          if (isDevPreviewDemoMode()) {
            const demo = buildDevPreviewFixture(activeLocale);
            setReport(demo.report);
            setExportedBackup(null);
          }
          void refreshBackupPreview();
          setScanning(false);
          setProgress(null);
          if (!opts?.silentToast) {
            showToast(activeZh ? "扫描完成（预览模式）" : "Scan complete (preview mode)");
          }
        }, 450);
        return;
      }

      try {
        const next = await run_checkup(activeRoot, activeLocale);
        setReport(next);
        const qList = await list_quarantine().catch(() => []);
        setQuarantine(qList);
        setExportedBackup(null);
        await refreshBackupPreview();
        if (!opts?.silentToast) {
          showToast(
            activeZh
              ? `扫描完成（${next.duration_ms} ms）`
              : `Scan complete (${next.duration_ms} ms)`,
          );
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        setError(msg);
      } finally {
        setScanning(false);
        setProgress(null);
      }
    },
    [locale, refreshBackupPreview, scanRoot, showToast],
  );

  // Initial load once locale preference has resolved from SQLite / URL / localStorage
  useEffect(() => {
    if (!localeReady || initializedRef.current) return;
    initializedRef.current = true;
    prevLocaleRef.current = locale;

    let active = true;

    if (!isTauriRuntime()) {
      if (isDevPreviewDemoMode()) {
        const demo = buildDevPreviewFixture(locale);
        setReport(demo.report);
        setQuarantine(demo.quarantine);
        setByokConfig(demo.byokConfig);
        setRulesInfo(demo.rulesInfo);
        const params = new URLSearchParams(window.location.search);
        if (params.get("exported") === "1") {
          setExportedBackup(buildDevExportedBackup());
        }
      }
      void refreshBackupPreview();
      const params = new URLSearchParams(window.location.search);
      const qDlg = params.get("dialog");
      if (qDlg === "prefs") {
        setPrefsTab(readInitialPrefTab());
        setPrefsOpen(true);
      } else if (qDlg === "report") {
        setExportOpen(true);
      } else if (qDlg === "about") {
        setAboutOpen(true);
      }
      return;
    }

    (async () => {
      const [cached, qList, cfg, rInfo, savedRoot] = await Promise.all([
        load_checkup().catch(() => null),
        list_quarantine().catch(() => []),
        get_byok_config().catch(() => DEFAULT_BYOK),
        get_curated_rules_info().catch(() => null),
        get_app_config("scan_root").catch(() => null),
      ]);
      if (!active) return;
      setQuarantine(qList);
      setByokConfig(cfg);
      setRulesInfo(rInfo);
      void refreshBackupPreview();
      if (savedRoot && savedRoot.trim() !== "") {
        setScanRoot(savedRoot);
      }
      if (cached && cached.locale === locale) {
        setReport(cached);
      } else {
        if (cached) {
          // Keep cached metrics visible briefly while refreshing in target locale
          setReport(cached);
        }
        setScanning(true);
        try {
          const fresh = await run_checkup(savedRoot?.trim() || undefined, locale);
          if (active) {
            setReport(fresh);
            setExportedBackup(null);
            void refreshBackupPreview();
            if (!cached) {
              showToast(
                locale === "zh"
                  ? `扫描完成（${fresh.duration_ms} ms）`
                  : `Scan complete (${fresh.duration_ms} ms)`,
              );
            }
          }
        } catch (err) {
          if (active) {
            setError(err instanceof Error ? err.message : String(err));
          }
        } finally {
          if (active) setScanning(false);
        }
      }
    })();

    return () => {
      active = false;
    };
  }, [locale, localeReady, refreshBackupPreview, showToast]);

  // Re-localize live report or preview fixture immediately when user switches language
  useEffect(() => {
    if (!initializedRef.current || prevLocaleRef.current === locale) return;
    prevLocaleRef.current = locale;
    setByokDiagnosis(null);

    if (!isTauriRuntime()) {
      if (isDevPreviewDemoMode()) {
        const demo = buildDevPreviewFixture(locale);
        setReport(demo.report);
      }
      return;
    }

    if (!scanning) {
      void handleRunCheckup({ silentToast: true, targetLocale: locale });
    }
  }, [handleRunCheckup, locale, scanning]);

  // Subscribe to native macOS menu & scan progress events
  useEffect(() => {
    const unlisteners: Array<() => void> = [];
    let disposed = false;

    (async () => {
      const subs = await Promise.all([
        subscribeTauriEvent("checkup:progress", (ev) => {
          setProgress(ev);
        }),
        subscribeTauriEvent("checkup:complete", (rep) => {
          setReport(rep);
          void refreshBackupPreview();
        }),
        subscribeTauriEvent("menu:run-checkup", () => {
          void handleRunCheckup();
        }),
        subscribeTauriEvent("menu:open-prefs", () => {
          setPrefsTab("byok");
          setPrefsOpen(true);
        }),
        subscribeTauriEvent("menu:open-about", () => {
          setAboutOpen(true);
        }),
        subscribeTauriEvent("menu:switch-view", (target) => {
          if (
            target === "report" ||
            target === "bills" ||
            target === "upgrades" ||
            target === "quarantine" ||
            target === "backup"
          ) {
            setNav(target);
            setBackupError(null);
            window.scrollTo(0, 0);
          }
        }),
      ]);
      if (disposed) {
        subs.forEach((fn) => fn());
      } else {
        unlisteners.push(...subs);
      }
    })();

    return () => {
      disposed = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [handleRunCheckup]);

  // Keyboard shortcuts (Cmd+, / Cmd+R / Cmd+1..5)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey)) return;
      const dialogOpen =
        prefsOpen ||
        exportOpen ||
        aboutOpen ||
        Boolean(document.querySelector("dialog[open]"));
      if (e.key === ",") {
        if (dialogOpen) return;
        e.preventDefault();
        setPrefsTab("byok");
        setPrefsOpen(true);
        return;
      }
      if (dialogOpen) return;
      if (e.key.toLowerCase() === "r" && !e.shiftKey) {
        e.preventDefault();
        if (!scanning) void handleRunCheckup();
      } else if (e.key === "1") {
        e.preventDefault();
        setNav("report");
        setBackupError(null);
      } else if (e.key === "2") {
        e.preventDefault();
        setNav("bills");
        setBackupError(null);
      } else if (e.key === "3") {
        e.preventDefault();
        setNav("upgrades");
        setBackupError(null);
      } else if (e.key === "4") {
        e.preventDefault();
        setNav("quarantine");
        setBackupError(null);
      } else if (e.key === "5") {
        e.preventDefault();
        setNav("backup");
        setBackupError(null);
        window.scrollTo(0, 0);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [aboutOpen, exportOpen, handleRunCheckup, prefsOpen, scanning]);

  const metrics = useMemo(
    () =>
      computeCheckupMetrics(
        report,
        quarantine,
        byokDiagnosis,
        byokConfig.enabled,
        backupPreview,
      ),
    [report, quarantine, byokDiagnosis, byokConfig.enabled, backupPreview],
  );

  const handleExportBackup = useCallback(async () => {
    if (exportingBackup || scanning) return;
    setExportingBackup(true);
    setBackupError(null);
    try {
      const result = await exportLocalBackup();
      setExportedBackup(result);
      showToast(
        isZh
          ? `安全备份包已导出：${result.archive_name}`
          : `Safe backup exported: ${result.archive_name}`,
      );
      void refreshBackupPreview();
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setBackupError(msg);
      showToast(isZh ? `导出失败：${msg}` : `Export failed: ${msg}`);
    } finally {
      setExportingBackup(false);
    }
  }, [exportingBackup, isZh, refreshBackupPreview, scanning, showToast]);

  const handleRevealBackupPath = useCallback(
    async (path: string) => {
      if (!isTauriRuntime()) {
        showToast(
          isZh
            ? `预览模式：将在 Finder 中定位 ${shortenHomePath(path)}`
            : `Preview: would reveal ${shortenHomePath(path)} in Finder`,
        );
        return;
      }
      try {
        await reveal_in_finder(path);
        showToast(isZh ? "已在 Finder 中显示" : "Revealed in Finder");
      } catch (err) {
        showToast(err instanceof Error ? err.message : String(err));
      }
    },
    [isZh, showToast],
  );

  const handlePrescriptionAction = useCallback(
    async (rx: PrescriptionItem, action: PrescriptionAction) => {
      if (action.action_type === "copy") {
        const text = action.copy_text ?? rx.tech_detail;
        await copyTextToClipboard(text);
        showToast(isZh ? "已复制到剪贴板" : "Copied to clipboard");
        return;
      }

      if (action.action_type === "reveal") {
        const target = action.target_paths[0] ?? rx.target_paths[0];
        if (!target) return;
        if (!isTauriRuntime()) {
          showToast(
            isZh
              ? `预览模式：将在 Finder 中定位 ${target}`
              : `Preview: would reveal ${target} in Finder`,
          );
          return;
        }
        try {
          await reveal_in_finder(target);
          showToast(isZh ? "已在 Finder 中显示" : "Revealed in Finder");
        } catch (err) {
          showToast(err instanceof Error ? err.message : String(err));
        }
        return;
      }

      if (action.action_type === "quarantine") {
        const paths =
          action.target_paths.length > 0 ? action.target_paths : rx.target_paths;
        if (paths.length === 0) {
          showToast(
            isZh
              ? "该条建议暂无可直接隔离的路径"
              : "No directly quarantinable path for this item",
          );
          return;
        }

        setBusyRxId(rx.id);
        try {
          if (!isTauriRuntime()) {
            const fakeRec: QuarantineRecord = {
              id: `q-demo-${Date.now()}`,
              prescription_id: rx.id,
              display_name: rx.title,
              agent_name: rx.agents.join(" + "),
              original_paths: paths,
              quarantined_paths: paths.map((p) => `~/.agentsense/quarantine/${p}`),
              skill_ids: rx.affected_skill_ids,
              saved_tokens: rx.token_save,
              quarantined_at: new Date().toISOString(),
            };
            setQuarantine((prev) => [fakeRec, ...prev]);
            void refreshBackupPreview();
            setExportedBackup(null);
            showToast(
              isZh
                ? `已移入隔离区${rx.token_save > 0 ? `，每轮省 ${formatTokens(rx.token_save)} Token` : ""}`
                : `Moved to Quarantine${rx.token_save > 0 ? ` · saves ${formatTokens(rx.token_save)} tok/turn` : ""}`,
              fakeRec.id,
            );
            return;
          }

          const record = await quarantine_item({
            prescription_id: rx.id,
            display_name: rx.title,
            agent_name: rx.agents.join(" + "),
            source_paths: paths,
            skill_ids: rx.affected_skill_ids,
            saved_tokens: rx.token_save,
          });
          setQuarantine((prev) => [record, ...prev]);
          void refreshBackupPreview();
          setExportedBackup(null);
          showToast(
            isZh
              ? `已移入隔离区${record.saved_tokens > 0 ? `，每轮省 ${formatTokens(record.saved_tokens)} Token` : ""}`
              : `Moved to Quarantine${record.saved_tokens > 0 ? ` · saves ${formatTokens(record.saved_tokens)} tok/turn` : ""}`,
            record.id,
          );
        } catch (err) {
          showToast(
            isZh
              ? `隔离失败：${err instanceof Error ? err.message : String(err)}`
              : `Quarantine failed: ${err instanceof Error ? err.message : String(err)}`,
          );
        } finally {
          setBusyRxId(null);
        }
      }
    },
    [isZh, refreshBackupPreview, showToast],
  );

  const handleQuarantineSingleSkill = useCallback(
    async (agentName: string, skill: SkillBillItem) => {
      setBusySkillId(skill.id);
      try {
        const displayName = isZh
          ? `${skill.name}（${agentName}）`
          : `${skill.name} (${agentName})`;
        if (!isTauriRuntime()) {
          const fakeRec: QuarantineRecord = {
            id: `q-demo-skill-${Date.now()}`,
            prescription_id: skill.prescription_id,
            display_name: displayName,
            agent_name: agentName,
            original_paths: [skill.path],
            quarantined_paths: [`~/.agentsense/quarantine/${skill.dir_name}`],
            skill_ids: [skill.id],
            saved_tokens: skill.meta_tokens,
            quarantined_at: new Date().toISOString(),
          };
          setQuarantine((prev) => [fakeRec, ...prev]);
          void refreshBackupPreview();
          setExportedBackup(null);
          showToast(
            isZh
              ? `已移入隔离区，每轮省 ${formatTokens(skill.meta_tokens)} Token`
              : `Moved to Quarantine · saves ${formatTokens(skill.meta_tokens)} tok/turn`,
            fakeRec.id,
          );
          return;
        }

        const record = await quarantine_item({
          prescription_id: skill.prescription_id,
          display_name: displayName,
          agent_name: agentName,
          source_paths: [skill.path],
          skill_ids: [skill.id],
          saved_tokens: skill.meta_tokens,
        });
        setQuarantine((prev) => [record, ...prev]);
        void refreshBackupPreview();
        setExportedBackup(null);
        showToast(
          isZh
            ? `已移入隔离区，每轮省 ${formatTokens(record.saved_tokens)} Token`
            : `Moved to Quarantine · saves ${formatTokens(record.saved_tokens)} tok/turn`,
          record.id,
        );
      } catch (err) {
        showToast(
          isZh
            ? `停用失败：${err instanceof Error ? err.message : String(err)}`
            : `Disable failed: ${err instanceof Error ? err.message : String(err)}`,
        );
      } finally {
        setBusySkillId(null);
      }
    },
    [isZh, refreshBackupPreview, showToast],
  );

  const handleRestoreQuarantine = useCallback(
    async (id: string) => {
      setBusyQuarantineId(id);
      try {
        if (!isTauriRuntime()) {
          const item = quarantine.find((q) => q.id === id);
          setQuarantine((prev) => prev.filter((q) => q.id !== id));
          void refreshBackupPreview();
          setExportedBackup(null);
          showToast(
            isZh
              ? `已还原「${item?.display_name ?? "技能"}」`
              : `Restored "${item?.display_name ?? "skill"}"`,
          );
          return;
        }

        const restored = await restore_quarantine_item(id);
        setQuarantine((prev) => prev.filter((q) => q.id !== id));
        void refreshBackupPreview();
        setExportedBackup(null);
        showToast(
          isZh
            ? `已还原「${restored.display_name}」`
            : `Restored "${restored.display_name}"`,
        );
      } catch (err) {
        showToast(
          isZh
            ? `还原失败：${err instanceof Error ? err.message : String(err)}`
            : `Restore failed: ${err instanceof Error ? err.message : String(err)}`,
        );
      } finally {
        setBusyQuarantineId(null);
      }
    },
    [isZh, quarantine, refreshBackupPreview, showToast],
  );

  const handlePurgeQuarantine = useCallback(
    async (id: string) => {
      setBusyQuarantineId(id);
      try {
        const item = quarantine.find((q) => q.id === id);
        if (isTauriRuntime()) {
          await purge_quarantine_item(id);
        }
        setQuarantine((prev) => prev.filter((q) => q.id !== id));
        void refreshBackupPreview();
        setExportedBackup(null);
        showToast(
          isZh
            ? `已彻底移除「${item?.display_name ?? "隔离项"}」`
            : `Permanently deleted "${item?.display_name ?? "item"}"`,
        );
      } catch (err) {
        showToast(
          isZh
            ? `移除失败：${err instanceof Error ? err.message : String(err)}`
            : `Delete failed: ${err instanceof Error ? err.message : String(err)}`,
        );
      } finally {
        setBusyQuarantineId(null);
      }
    },
    [isZh, quarantine, refreshBackupPreview, showToast],
  );

  const handleRunByokDiagnosis = useCallback(async () => {
    setByokRunning(true);
    try {
      if (!isTauriRuntime()) {
        showToast(
          isZh
            ? "预览模式下未发起真实模型请求"
            : "Preview mode does not send live model requests",
        );
        return;
      }
      const res = await run_byok_diagnosis(locale);
      setByokDiagnosis(res);
      showToast(
        res.prescriptions.length > 0
          ? isZh
            ? `模型复诊完成，新增 ${res.prescriptions.length} 条建议`
            : `AI review finished · ${res.prescriptions.length} new ${res.prescriptions.length === 1 ? "finding" : "findings"}`
          : isZh
            ? "模型复诊完成，未发现额外语义重叠"
            : "AI review finished · no additional semantic overlap found",
      );
    } catch (err) {
      showToast(
        isZh
          ? `模型复诊失败：${err instanceof Error ? err.message : String(err)}`
          : `AI review failed: ${err instanceof Error ? err.message : String(err)}`,
      );
    } finally {
      setByokRunning(false);
    }
  }, [isZh, locale, showToast]);

  const handleSaveByok = useCallback(
    async (req: SaveByokConfigRequest) => {
      if (!isTauriRuntime()) {
        setByokConfig({
          enabled: req.enabled,
          provider: req.provider,
          model: req.model,
          endpoint: req.endpoint,
          has_api_key: Boolean(req.api_key) || byokConfig.has_api_key,
          api_key_hint: req.api_key ? `${req.api_key.slice(0, 4)}****` : byokConfig.api_key_hint,
        });
        showToast(
          req.enabled
            ? isZh
              ? `设置已保存 · 已启用 ${req.model}`
              : `Settings saved · ${req.model} enabled`
            : isZh
              ? "已停用模型复诊"
              : "AI review disabled",
        );
        return;
      }
      const saved = await save_byok_config(req);
      setByokConfig(saved);
      showToast(
        saved.enabled
          ? isZh
            ? `设置已保存 · 已启用 ${saved.model}`
            : `Settings saved · ${saved.model} enabled`
          : isZh
            ? "已停用模型复诊"
            : "AI review disabled",
      );
    },
    [byokConfig.api_key_hint, byokConfig.has_api_key, isZh, showToast],
  );

  const handleDeleteKey = useCallback(
    async (provider: string) => {
      if (isTauriRuntime()) {
        const updated = await delete_byok_key(provider);
        setByokConfig(updated);
      } else {
        setByokConfig((prev) => ({ ...prev, has_api_key: false, api_key_hint: undefined }));
      }
      showToast(
        isZh
          ? "已从 macOS 钥匙串清除该密钥"
          : "API key removed from macOS Keychain",
      );
    },
    [isZh, showToast],
  );

  const handleTestByok = useCallback(
    async (req: SaveByokConfigRequest): Promise<ByokTestResult> => {
      if (!isTauriRuntime()) {
        return {
          ok: true,
          provider: req.provider,
          model: req.model,
          latency_ms: 142,
          message: isZh
            ? `预览模式：${req.model} 接口配置格式正确`
            : `Preview: ${req.model} endpoint configuration looks valid`,
        };
      }
      return test_byok_connection(req, locale);
    },
    [isZh, locale],
  );

  const handleLoadPayloadPreview = useCallback(async (): Promise<ByokPayloadPreview> => {
    if (!isTauriRuntime()) {
      const redacted = JSON.stringify(
        {
          privacy_notice: isZh
            ? "仅发送脱敏后的技能名称、简短描述与体积摘要，绝不含本地路径、源码、环境变量或密钥"
            : "Only redacted skill names, capped descriptions, and size metadata are sent—never local file paths, source code, env vars, or API keys.",
          agents: metrics.agents.map((a) => ({
            agent: a.bill.display_name,
            skills: a.liveSkills.map((s, idx) => ({
              ref_id: `S${idx + 1}`,
              name: s.name,
              tier: s.source_tier,
              meta_tokens: s.meta_tokens,
            })),
          })),
        },
        null,
        2,
      );
      return {
        provider: byokConfig.provider,
        model: byokConfig.model,
        local_only: byokConfig.provider === "ollama",
        estimated_prompt_tokens: Math.ceil(redacted.length / 4),
        redacted_json: redacted,
      };
    }
    return preview_byok_payload(locale);
  }, [byokConfig.model, byokConfig.provider, isZh, locale, metrics.agents]);

  const handleSaveScanRoot = useCallback(
    async (nextRoot: string) => {
      const normalized = nextRoot || "~";
      setScanRoot(normalized);
      if (isTauriRuntime()) {
        await set_app_config("scan_root", normalized);
      }
      showToast(
        isZh
          ? `已更新扫描根目录：${normalized}`
          : `Scan root updated: ${normalized}`,
      );
    },
    [isZh, showToast],
  );

  const handleRefreshRules = useCallback(async () => {
    if (!isTauriRuntime()) {
      showToast(
        isZh
          ? `开源规则表已是最新 (v${rulesInfo?.version ?? "2026.12.06"})`
          : `Curated registry is up to date (v${rulesInfo?.version ?? "2026.12.06"})`,
      );
      return;
    }
    const updated = await refresh_curated_rules();
    setRulesInfo(updated);
    showToast(
      isZh
        ? `规则库已更新至 v${updated.version}（${updated.mapping_count} 组官方映射）`
        : `Registry updated to v${updated.version} (${updated.mapping_count} official mappings)`,
    );
  }, [isZh, rulesInfo?.version, showToast]);

  return (
    <div className="app">
      <SidebarRail
        nav={nav}
        onSelectNav={(next) => {
          setNav(next);
          setBackupError(null);
          window.scrollTo(0, 0);
        }}
        onJumpAgentBill={(agentId) => {
          setFocusedAgentId(agentId);
          setNav("bills");
          setBackupError(null);
          window.scrollTo(0, 0);
        }}
        metrics={metrics}
        quarantineCount={quarantine.length}
        scanning={scanning}
        byokConfig={byokConfig}
        onOpenPrefs={() => {
          setPrefsTab("byok");
          setPrefsOpen(true);
        }}
        onOpenExport={() => setExportOpen(true)}
      />

      <div className="sheet-wrap">
        <div className="sheet-drag-bar" data-tauri-drag-region />
        <main className="sheet">
          {nav === "report" && (
            <ReportView
              report={report}
              metrics={metrics}
              filter={filter}
              onFilterChange={setFilter}
              scanning={scanning}
              progress={progress}
              error={error}
              busyRxId={busyRxId}
              byokConfig={byokConfig}
              byokDiagnosis={byokDiagnosis}
              byokRunning={byokRunning}
              onRescan={() => void handleRunCheckup()}
              onCancelScan={() => {
                if (isTauriRuntime()) void cancel_checkup();
                setScanning(false);
              }}
              onRunByok={() => void handleRunByokDiagnosis()}
              onOpenPrefs={() => {
                setPrefsTab("byok");
                setPrefsOpen(true);
              }}
              onGotoBills={() => {
                setNav("bills");
                setBackupError(null);
                window.scrollTo(0, 0);
              }}
              onGotoBackup={() => {
                setNav("backup");
                setBackupError(null);
                window.scrollTo(0, 0);
              }}
              onAction={handlePrescriptionAction}
            />
          )}

          {nav === "bills" && (
            <BillsView
              metrics={metrics}
              focusedAgentId={focusedAgentId}
              busySkillId={busySkillId}
              onJumpReport={() => {
                setNav("report");
                setFilter("all");
                setBackupError(null);
                window.scrollTo(0, 0);
              }}
              onQuarantineSingleSkill={handleQuarantineSingleSkill}
              onRevealPath={(path) => {
                if (isTauriRuntime()) {
                  reveal_in_finder(path)
                    .then(() =>
                      showToast(
                        isZh ? "已在 Finder 中定位该技能目录" : "Revealed skill folder in Finder",
                      ),
                    )
                    .catch((err) =>
                      showToast(err instanceof Error ? err.message : String(err)),
                    );
                } else {
                  showToast(
                    isZh ? `预览模式：定位 ${path}` : `Preview: reveal ${path}`,
                  );
                }
              }}
            />
          )}

          {nav === "upgrades" && (
            <UpgradesView
              metrics={metrics}
              rulesInfo={rulesInfo}
              busyRxId={busyRxId}
              onAction={handlePrescriptionAction}
              onOpenPrefsRules={() => {
                setPrefsTab("rules");
                setPrefsOpen(true);
              }}
            />
          )}

          {nav === "quarantine" && (
            <QuarantineView
              records={quarantine}
              allSavedTokens={metrics.allQuarantineSaved}
              busyId={busyQuarantineId}
              onRestore={handleRestoreQuarantine}
              onPurge={handlePurgeQuarantine}
            />
          )}

          {nav === "backup" && (
            <BackupView
              hasReport={report !== null}
              scanning={scanning}
              scanProgress={progress}
              scanError={error}
              metrics={metrics}
              backupPreview={backupPreview}
              exported={exportedBackup}
              exporting={exportingBackup}
              backupError={backupError}
              onRunCheckup={() => void handleRunCheckup()}
              onExport={() => void handleExportBackup()}
              onReveal={(path) => void handleRevealBackupPath(path)}
              onCopied={(msg) => showToast(msg)}
            />
          )}
        </main>
      </div>

      <PreferencesDialog
        open={prefsOpen}
        initialTab={prefsTab}
        byokConfig={byokConfig}
        rulesInfo={rulesInfo}
        scanRoot={scanRoot}
        onClose={() => setPrefsOpen(false)}
        onSaveByok={handleSaveByok}
        onDeleteKey={handleDeleteKey}
        onTestByok={handleTestByok}
        onLoadPayloadPreview={handleLoadPayloadPreview}
        onSaveScanRoot={handleSaveScanRoot}
        onRefreshRules={handleRefreshRules}
      />

      <ExportReportDialog
        open={exportOpen}
        report={report}
        metrics={metrics}
        quarantine={quarantine}
        onClose={() => setExportOpen(false)}
        onCopied={() =>
          showToast(isZh ? "已复制 Markdown 报告" : "Markdown report copied")
        }
      />

      <AboutDialog
        open={aboutOpen}
        rulesVersion={rulesInfo?.version ?? report?.curated_rules_version ?? "2026.12.06"}
        onClose={() => setAboutOpen(false)}
      />

      <Toast
        message={toastMsg}
        canUndo={undoQuarantineId !== null}
        onPause={() => {
          if (toastTimerRef.current !== null) {
            window.clearTimeout(toastTimerRef.current);
            toastTimerRef.current = null;
          }
        }}
        onResume={() => {
          if (toastMsg) {
            scheduleToastDismiss(undoQuarantineId ? 4000 : 2500);
          }
        }}
        onUndo={() => {
          if (undoQuarantineId) {
            const id = undoQuarantineId;
            setToastMsg(null);
            setUndoQuarantineId(null);
            void handleRestoreQuarantine(id);
          }
        }}
      />
    </div>
  );
}

export default function App() {
  return (
    <LocaleProvider>
      <ThemeProvider>
        <AgentSenseApp />
      </ThemeProvider>
    </LocaleProvider>
  );
}
