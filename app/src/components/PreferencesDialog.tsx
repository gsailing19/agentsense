import { useEffect, useRef, useState } from "react";
import { useLocale, type LocaleChoice } from "../contexts/LocaleContext";
import { useTheme, type ThemeChoice } from "../contexts/ThemeContext";
import type { ByokConfig, ByokPayloadPreview, ByokTestResult, CuratedRulesInfo, SaveByokConfigRequest } from "../lib/contract.generated";
import { formatTimeShort, formatTokens } from "../lib/metrics";
import {
  PROVIDER_PRESETS,
  getProviderName,
  getProviderPreset,
  getProviderProtocolHint,
  getProviderShortLabel,
  type ByokProviderKey,
} from "../lib/providers";

export type PrefTab = "byok" | "appearance" | "rules";

interface PreferencesDialogProps {
  open: boolean;
  initialTab: PrefTab;
  byokConfig: ByokConfig;
  rulesInfo: CuratedRulesInfo | null;
  scanRoot: string;
  onClose: () => void;
  onSaveByok: (req: SaveByokConfigRequest) => Promise<void>;
  onDeleteKey: (provider: string) => Promise<void>;
  onTestByok: (req: SaveByokConfigRequest) => Promise<ByokTestResult>;
  onLoadPayloadPreview: () => Promise<ByokPayloadPreview>;
  onSaveScanRoot: (root: string) => Promise<void>;
  onRefreshRules: () => Promise<void>;
}

export function PreferencesDialog({
  open,
  initialTab,
  byokConfig,
  rulesInfo,
  scanRoot,
  onClose,
  onSaveByok,
  onDeleteKey,
  onTestByok,
  onLoadPayloadPreview,
  onSaveScanRoot,
  onRefreshRules,
}: PreferencesDialogProps) {
  const dlgRef = useRef<HTMLDialogElement | null>(null);
  const titleRef = useRef<HTMLHeadingElement | null>(null);
  const { theme, setTheme } = useTheme();
  const { choice: localeChoice, locale, isZh, setLocale } = useLocale();

  const [tab, setTab] = useState<PrefTab>(initialTab);
  const [provider, setProvider] = useState<ByokProviderKey>(byokConfig.provider);
  const [model, setModel] = useState(byokConfig.model);
  const [endpoint, setEndpoint] = useState(byokConfig.endpoint);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [scanRootInput, setScanRootInput] = useState(scanRoot);

  const [saving, setSaving] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<ByokTestResult | null>(null);
  const [preview, setPreview] = useState<ByokPayloadPreview | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [refreshingRules, setRefreshingRules] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  useEffect(() => {
    setPreview(null);
  }, [locale]);

  useEffect(() => {
    if (open) {
      setTab(initialTab);
      setProvider(byokConfig.provider);
      setModel(byokConfig.model);
      setEndpoint(byokConfig.endpoint);
      setApiKeyInput("");
      setScanRootInput(scanRoot);
      setTestResult(null);
      setLocalError(null);
    }
  }, [open, initialTab, byokConfig, scanRoot]);

  useEffect(() => {
    const dlg = dlgRef.current;
    if (!dlg) return;

    if (open) {
      if (!dlg.open) {
        dlg.removeAttribute("data-closing");
        dlg.showModal();
        titleRef.current?.focus({ preventScroll: true });
      }
    } else if (dlg.open) {
      dlg.close();
    }
  }, [open]);

  const handleCloseAnimated = async () => {
    const dlg = dlgRef.current;
    if (dlg && dlg.open && !window.CSS?.supports?.("overlay", "auto")) {
      dlg.setAttribute("data-closing", "");
      const anims = dlg.getAnimations({ subtree: true });
      if (anims.length > 0) {
        await Promise.race([
          Promise.allSettled(anims.map((a) => a.finished)),
          new Promise((r) => window.setTimeout(r, 220)),
        ]);
      }
      dlg.removeAttribute("data-closing");
    }
    onClose();
  };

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
    if (!inside) {
      void handleCloseAnimated();
    }
  };

  const preset = getProviderPreset(provider);
  const keyAlreadySavedForSelected =
    byokConfig.provider === provider && byokConfig.has_api_key;

  const handleSelectProvider = (nextId: Exclude<ByokProviderKey, "custom">) => {
    const p = getProviderPreset(nextId);
    setProvider(nextId);
    setModel(p.defaultModel);
    setEndpoint(p.defaultEndpoint);
    setApiKeyInput("");
    setTestResult(null);
    setLocalError(null);
  };

  const buildRequest = (enabled: boolean): SaveByokConfigRequest => ({
    enabled,
    provider,
    model: model.trim() || preset.defaultModel,
    endpoint: endpoint.trim() || preset.defaultEndpoint,
    api_key: apiKeyInput.trim() !== "" ? apiKeyInput.trim() : undefined,
  });

  const handleTest = async () => {
    setTesting(true);
    setLocalError(null);
    setTestResult(null);
    try {
      const res = await onTestByok(buildRequest(true));
      setTestResult(res);
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    } finally {
      setTesting(false);
    }
  };

  const handleSave = async () => {
    setSaving(true);
    setLocalError(null);
    try {
      if (tab === "appearance") {
        await onSaveScanRoot(scanRootInput.trim());
      } else {
        await onSaveByok(buildRequest(true));
        if (scanRootInput.trim() !== scanRoot) {
          await onSaveScanRoot(scanRootInput.trim());
        }
      }
      await handleCloseAnimated();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleSwitchOffline = async () => {
    setSaving(true);
    setLocalError(null);
    try {
      await onSaveByok(buildRequest(false));
      await handleCloseAnimated();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleTogglePreview = async (
    e: React.SyntheticEvent<HTMLDetailsElement>,
  ) => {
    if (e.currentTarget.open && !preview && !previewLoading) {
      setPreviewLoading(true);
      try {
        const res = await onLoadPayloadPreview();
        setPreview(res);
      } catch (err) {
        setLocalError(err instanceof Error ? err.message : String(err));
      } finally {
        setPreviewLoading(false);
      }
    }
  };

  return (
    <dialog
      ref={dlgRef}
      {...({ closedby: "any" } as Record<string, string>)}
      aria-labelledby="prefs-dialog-title"
      onCancel={(e) => {
        e.preventDefault();
        void handleCloseAnimated();
      }}
      onClose={() => {
        if (open) onClose();
      }}
      onClick={handleBackdropClick}
    >
      <div className="dialog-shell">
        <div className="dialog-head">
          <h2 id="prefs-dialog-title" ref={titleRef} tabIndex={-1}>
            {isZh ? "设置" : "Settings"}
          </h2>
          <button
            type="button"
            className="btn-icon-close"
            aria-label={isZh ? "关闭设置" : "Close Settings"}
            onClick={() => void handleCloseAnimated()}
          >
            ✕
          </button>
        </div>

        <div className="dialog-body">
          <div
            className="pref-tabs"
            role="tablist"
            aria-label={isZh ? "设置分组" : "Settings sections"}
          >
            {(
              [
                ["byok", isZh ? "模型（可选）" : "Model (Optional)"],
                ["appearance", isZh ? "通用" : "General"],
                ["rules", isZh ? "规则表" : "Registry"],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                type="button"
                className="pref-tab-btn"
                role="tab"
                aria-selected={tab === k}
                onClick={() => setTab(k)}
              >
                {label}
              </button>
            ))}
          </div>

          {localError && (
            <div className="error-banner" style={{ marginTop: 0, marginBottom: "14px" }}>
              <span>{localError}</span>
            </div>
          )}

          {tab === "byok" && (
            <form onSubmit={(e) => e.preventDefault()}>
              <div
                className="callout-warm"
                style={{ marginTop: 0, marginBottom: "14px" }}
              >
                {isZh
                  ? "本地扫描默认离线运行。配置自有模型后，可额外识别名称不同但功能重叠的技能。"
                  : "Local checkups run 100% offline. Connecting your own model adds semantic overlap detection across differently named skills."}
              </div>

              <div className="field-label">
                <span>{isZh ? "服务商" : "Provider"}</span>
              </div>
              <div
                className="provider-grid"
                role="radiogroup"
                aria-label={isZh ? "服务商" : "Provider"}
              >
                {PROVIDER_PRESETS.map((p) => {
                  const selected = provider === p.id;
                  return (
                    <button
                      key={p.id}
                      type="button"
                      className="provider-opt"
                      role="radio"
                      aria-checked={selected}
                      onClick={() => handleSelectProvider(p.id)}
                    >
                      <span className="provider-opt-top">
                        <span className="provider-opt-name">
                          {getProviderName(p, locale)}
                        </span>
                        {selected && (
                          <span className="provider-check" aria-hidden="true">
                            ✓
                          </span>
                        )}
                      </span>
                      <span className="provider-opt-model">
                        {getProviderShortLabel(p, locale)}
                      </span>
                    </button>
                  );
                })}
              </div>

              <div className="field-row-2">
                <div className="field-group">
                  <label className="field-label" htmlFor="input-byok-model">
                    <span>{isZh ? "模型" : "Model"}</span>
                  </label>
                  <input
                    id="input-byok-model"
                    className="text-input"
                    type="text"
                    value={model}
                    onChange={(e) => setModel(e.target.value)}
                    placeholder={preset.defaultModel}
                  />
                </div>

                <div className="field-group">
                  <label className="field-label" htmlFor="input-byok-endpoint">
                    <span>{isZh ? "接口地址" : "Endpoint"}</span>
                    <span className="field-hint">
                      {getProviderProtocolHint(preset, locale)}
                    </span>
                  </label>
                  <input
                    id="input-byok-endpoint"
                    className="text-input"
                    type="text"
                    value={endpoint}
                    onChange={(e) => setEndpoint(e.target.value)}
                    placeholder={preset.defaultEndpoint}
                  />
                </div>
              </div>

              <div className="field-group">
                <label className="field-label" htmlFor="input-byok-apikey">
                  <span>API Key</span>
                  <span className="field-hint">
                    {!preset.needKey
                      ? isZh
                        ? "本地运行无需密钥"
                        : "No key needed locally"
                      : keyAlreadySavedForSelected
                        ? isZh
                          ? `已存钥匙串（${byokConfig.api_key_hint ?? "****"}）`
                          : `Saved in Keychain (${byokConfig.api_key_hint ?? "****"})`
                        : isZh
                          ? "存至 macOS 钥匙串"
                          : "Stored in macOS Keychain"}
                  </span>
                </label>
                <div className="key-input-row">
                  <input
                    id="input-byok-apikey"
                    className="text-input"
                    type="password"
                    disabled={!preset.needKey}
                    value={apiKeyInput}
                    onChange={(e) => setApiKeyInput(e.target.value)}
                    placeholder={
                      !preset.needKey
                        ? isZh
                          ? "无需填写"
                          : "Not required"
                        : keyAlreadySavedForSelected
                          ? isZh
                            ? "留空保留现有密钥，输入新值可覆盖"
                            : "Leave blank to keep saved key, or paste a new one"
                          : isZh
                            ? "输入 API Key"
                            : "Enter API key"
                    }
                    autoComplete="off"
                  />
                  <button
                    type="button"
                    className="btn-editorial-ghost"
                    disabled={testing}
                    onClick={() => void handleTest()}
                  >
                    {testing
                      ? isZh
                        ? "测试中…"
                        : "Testing…"
                      : isZh
                        ? "测试连接"
                        : "Test"}
                  </button>
                  {keyAlreadySavedForSelected && preset.needKey && (
                    <button
                      type="button"
                      className="btn-text btn-text-danger"
                      onClick={() => void onDeleteKey(provider)}
                    >
                      {isZh ? "清除" : "Clear"}
                    </button>
                  )}
                </div>

                {testResult && (
                  <div
                    className={`test-result-box ${testResult.ok ? "ok" : "err"}`}
                    role="status"
                  >
                    {testResult.message}
                  </div>
                )}
              </div>

              <details className="tech-details" onToggle={handleTogglePreview}>
                <summary>
                  {isZh
                    ? "查看发送内容（仅元数据）"
                    : "Preview redacted payload (metadata only)"}
                  {preview
                    ? isZh
                      ? ` · 约 ${formatTokens(preview.estimated_prompt_tokens)} tok`
                      : ` · ~${formatTokens(preview.estimated_prompt_tokens)} tok`
                    : ""}
                </summary>
                <div className="tech-body">
                  {previewLoading
                    ? isZh
                      ? "正在生成预览…"
                      : "Generating preview…"
                    : preview
                      ? preview.redacted_json
                      : isZh
                        ? "仅包含技能名称、简短描述与体积，不含路径、源码或密钥。"
                        : "Includes only skill names, capped descriptions, and sizes—never paths, source code, or secrets."}
                </div>
              </details>
            </form>
          )}

          {tab === "appearance" && (
            <div>
              <div className="field-group">
                <div className="field-label">
                  <span>{isZh ? "语言" : "Language"}</span>
                  <span className="field-hint">
                    {isZh ? "即时生效" : "Applies immediately"}
                  </span>
                </div>
                <div
                  className="pref-tabs"
                  role="radiogroup"
                  aria-label={isZh ? "语言" : "Language"}
                >
                  {(
                    [
                      ["system", isZh ? "跟随系统" : "System"],
                      ["en", "English"],
                      ["zh", "中文"],
                    ] as const satisfies readonly (readonly [LocaleChoice, string])[]
                  ).map(([choice, label]) => (
                    <button
                      key={choice}
                      type="button"
                      className="pref-tab-btn"
                      role="radio"
                      aria-checked={localeChoice === choice}
                      onClick={() => setLocale(choice)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="field-group">
                <div className="field-label">
                  <span>{isZh ? "外观" : "Appearance"}</span>
                </div>
                <div
                  className="pref-tabs"
                  role="radiogroup"
                  aria-label={isZh ? "外观" : "Appearance"}
                >
                  {(
                    [
                      ["system", isZh ? "自动" : "System"],
                      ["light", isZh ? "浅色" : "Light"],
                      ["dark", isZh ? "深色" : "Dark"],
                    ] as const satisfies readonly (readonly [ThemeChoice, string])[]
                  ).map(([choice, label]) => (
                    <button
                      key={choice}
                      type="button"
                      className="pref-tab-btn"
                      role="radio"
                      aria-checked={theme === choice}
                      onClick={() => setTheme(choice)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="field-group">
                <label className="field-label" htmlFor="input-scan-root">
                  <span>{isZh ? "扫描目录" : "Scan Root"}</span>
                  <span className="field-hint">
                    {isZh ? "~ 仅扫全局目录" : "~ scans global configs only"}
                  </span>
                </label>
                <input
                  id="input-scan-root"
                  className="text-input"
                  type="text"
                  value={scanRootInput}
                  onChange={(e) => setScanRootInput(e.target.value)}
                  placeholder="~/Projects"
                />
              </div>

              <p style={{ fontSize: "12.5px", color: "var(--ink-3)", margin: 0 }}>
                {isZh ? (
                  <>
                    支持 Antigravity、Claude Code、Codex、Grok、Cursor、Windsurf、OpenCode、Gemini CLI、DeepSeek Harness 与{" "}
                    <code>.agents/skills</code>，未安装项自动隐藏。
                  </>
                ) : (
                  <>
                    Supports Antigravity, Claude Code, Codex, Grok Build, Cursor, Windsurf, OpenCode, Gemini CLI, DeepSeek Harness, and{" "}
                    <code>.agents/skills</code>. Uninstalled agents stay hidden.
                  </>
                )}
              </p>
            </div>
          )}

          {tab === "rules" && (
            <div>
              <div className="q-card" style={{ marginTop: 0 }}>
                <div className="q-card-main">
                  <div className="q-card-title">curated-upgrades.json</div>
                  <div className="q-card-path">
                    {rulesInfo
                      ? isZh
                        ? `v${rulesInfo.version} · ${rulesInfo.mapping_count} 组官方映射 · ${rulesInfo.static_rule_count} 条静态规则 · ${rulesInfo.source === "cached_remote" ? "已更新" : "内置"}`
                        : `v${rulesInfo.version} · ${rulesInfo.mapping_count} official mappings · ${rulesInfo.static_rule_count} static rules · ${rulesInfo.source === "cached_remote" ? "Updated" : "Built-in"}`
                      : isZh
                        ? "读取中…"
                        : "Loading…"}
                  </div>
                  {rulesInfo?.last_updated_at && (
                    <div className="q-card-meta">
                      {isZh ? "最近同步：" : "Last synced: "}
                      {formatTimeShort(rulesInfo.last_updated_at, locale)}
                    </div>
                  )}
                </div>
                <button
                  type="button"
                  className="btn-editorial-ghost"
                  disabled={refreshingRules}
                  onClick={async () => {
                    setRefreshingRules(true);
                    setLocalError(null);
                    try {
                      await onRefreshRules();
                    } catch (err) {
                      setLocalError(err instanceof Error ? err.message : String(err));
                    } finally {
                      setRefreshingRules(false);
                    }
                  }}
                >
                  {refreshingRules
                    ? isZh
                      ? "检查中…"
                      : "Checking…"
                    : isZh
                      ? "检查更新"
                      : "Check Updates"}
                </button>
              </div>
              <p
                style={{
                  fontSize: "12px",
                  color: "var(--ink-3)",
                  marginTop: "12px",
                  marginBottom: 0,
                }}
              >
                {isZh
                  ? "规则表托管于开源仓库，更新前执行格式校验，离线时自动使用内置版本。"
                  : "Hosted in the open-source repository and validated before applying. Falls back to the built-in copy when offline."}
              </p>
            </div>
          )}
        </div>

        <div className="dialog-foot">
          <div>
            {tab === "byok" && byokConfig.enabled && (
              <button
                type="button"
                className="btn-text"
                disabled={saving}
                onClick={() => void handleSwitchOffline()}
              >
                {isZh ? "停用模型" : "Disable Model"}
              </button>
            )}
          </div>
          <div className="dialog-foot-right">
            <button
              type="button"
              className="btn-text"
              onClick={() => void handleCloseAnimated()}
            >
              {isZh ? "取消" : "Cancel"}
            </button>
            <button
              type="button"
              className="btn-editorial"
              disabled={saving}
              onClick={() => void handleSave()}
            >
              {saving
                ? isZh
                  ? "保存中…"
                  : "Saving…"
                : isZh
                  ? "保存"
                  : "Save"}
            </button>
          </div>
        </div>
      </div>
    </dialog>
  );
}
