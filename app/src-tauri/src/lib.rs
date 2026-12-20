use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder};
use tauri::{Emitter, Manager};

mod auditor;
mod backup;
mod byok;
mod collectors;
mod contract_generated;
mod db;
mod i18n;
mod keychain;
mod proxy;
mod quarantine;
mod scanner;
mod state;

use auditor::{parse_curated_catalog, CuratedCatalog};
use chrono::Utc;
use collectors::registry::ResolveContext;
use contract_generated::{
    BackupExportResult, BackupPreview, ByokConfig, ByokDiagnosisResult, ByokPayloadPreview,
    ByokTestResult, CheckupProgressEvent, CheckupReport, CuratedRulesInfo, ProxyState,
    QuarantineRecord, QuarantineRequest, SaveByokConfigRequest,
};
use i18n::Locale;
use state::{AppState, CancelToken, ScanStatus};

const BUILTIN_CURATED_UPGRADES_JSON: &str = include_str!("../../../data/curated-upgrades.json");
const DEFAULT_CURATED_RULES_URL: &str =
    "https://raw.githubusercontent.com/gsailing19/agentsense/main/data/curated-upgrades.json";
const STATIC_RULE_COUNT: i64 = 12;

fn resolve_home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn expand_tilde(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        resolve_home_dir().join(rest)
    } else if raw == "~" {
        resolve_home_dir()
    } else {
        PathBuf::from(raw)
    }
}

fn parse_curated_info(raw: &str, source: &str, last_updated_at: Option<String>) -> CuratedRulesInfo {
    let parsed: serde_json::Value = serde_json::from_str(raw).unwrap_or_default();
    let version = parsed
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("2026.12.06")
        .to_string();
    let mapping_count = parsed
        .get("upgrades")
        .and_then(|v| v.as_array())
        .map(|arr| arr.len() as i64)
        .unwrap_or(0);
    CuratedRulesInfo {
        version,
        mapping_count,
        static_rule_count: STATIC_RULE_COUNT,
        source: source.to_string(),
        last_updated_at,
    }
}

fn load_curated_info_for_dir(data_dir: &Path) -> CuratedRulesInfo {
    let cached = data_dir.join("curated-upgrades.json");
    let updated_at = db::get_config(data_dir, "curated_rules_updated_at")
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty());
    if updated_at.is_some() {
        if let Ok(raw) = fs::read_to_string(&cached) {
            return parse_curated_info(&raw, "cached_remote", updated_at);
        }
    }
    parse_curated_info(BUILTIN_CURATED_UPGRADES_JSON, "builtin", None)
}

fn load_curated_catalog_for_dir(data_dir: &Path) -> CuratedCatalog {
    let cached = data_dir.join("curated-upgrades.json");
    let updated_at = db::get_config(data_dir, "curated_rules_updated_at")
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty());
    if updated_at.is_some() {
        if let Ok(raw) = fs::read_to_string(&cached) {
            if let Ok(cat) = parse_curated_catalog(&raw) {
                return cat;
            }
        }
    }
    parse_curated_catalog(BUILTIN_CURATED_UPGRADES_JSON).unwrap_or(CuratedCatalog {
        version: "2026.12.06".to_string(),
        upgrades: Vec::new(),
    })
}

fn byok_has_key_slot(provider: &str) -> String {
    format!("byok_has_key:{}", provider)
}

fn byok_key_hint_slot(provider: &str) -> String {
    format!("byok_key_hint:{}", provider)
}

fn load_byok_config_from_db(data_dir: &Path) -> ByokConfig {
    let enabled = db::get_config(data_dir, "byok_enabled")
        .ok()
        .flatten()
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    let provider = db::get_config(data_dir, "byok_provider")
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "xai".to_string());
    let (default_model, default_endpoint) = byok::default_provider_meta(&provider);
    let model = db::get_config(data_dir, "byok_model")
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default_model.to_string());
    let endpoint = db::get_config(data_dir, "byok_endpoint")
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| default_endpoint.to_string());

    let norm_provider = keychain::normalize_provider_account(&provider).unwrap_or_else(|_| provider.clone());
    let has_api_key = db::get_config(data_dir, &byok_has_key_slot(&norm_provider))
        .ok()
        .flatten()
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);
    let api_key_hint = if has_api_key {
        db::get_config(data_dir, &byok_key_hint_slot(&norm_provider))
            .ok()
            .flatten()
            .filter(|v| !v.trim().is_empty())
    } else {
        None
    };

    ByokConfig {
        enabled,
        provider,
        model,
        endpoint,
        has_api_key,
        api_key_hint,
    }
}

#[tauri::command]
async fn run_checkup(
    app: tauri::AppHandle,
    scan_root: Option<String>,
    locale: Option<String>,
) -> Result<CheckupReport, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let resolved_locale = Locale::resolve(&data_dir, locale.as_deref());
    let zh = resolved_locale.is_zh();
    let cancel_token = CancelToken::new();

    {
        let state = app.state::<AppState>();
        if let Ok(mut status) = state.scan_status.write() {
            *status = ScanStatus::Scanning;
        }
        if let Ok(mut ct) = state.cancel_token.write() {
            *ct = Some(cancel_token.clone());
        };
    }

    let resolved_root = scan_root
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            db::get_config(&data_dir, "scan_root")
                .ok()
                .flatten()
                .filter(|v| !v.trim().is_empty() && v.trim() != "/")
        })
        .map(|s| expand_tilde(s.trim()))
        .unwrap_or_else(resolve_home_dir);

    let catalog = load_curated_catalog_for_dir(&data_dir);
    let app_for_scan = app.clone();
    let root_for_scan = resolved_root.clone();
    let token_for_scan = cancel_token.clone();

    let scan_result = tokio::task::spawn_blocking(move || {
        let ctx = ResolveContext::from_env();
        scanner::run_checkup_with_context_locale(
            &ctx,
            &root_for_scan,
            &catalog,
            resolved_locale,
            &token_for_scan,
            |ev| {
                let _ = app_for_scan.emit("checkup:progress", &ev);
            },
        )
    })
    .await
    .map_err(|e| {
        if zh {
            format!("体检任务异常中断: {}", e)
        } else {
            format!("Checkup task interrupted: {}", e)
        }
    })?;

    let report = match scan_result {
        Ok(report) => report,
        Err(err) => {
            if let Some(state) = app.try_state::<AppState>() {
                if let Ok(mut s) = state.scan_status.write() {
                    *s = if err.contains("取消") || err.to_ascii_lowercase().contains("cancel") {
                        ScanStatus::Idle
                    } else {
                        ScanStatus::Error(err.clone())
                    };
                }
            }
            let _ = app.emit(
                "checkup:progress",
                CheckupProgressEvent {
                    phase: "error".to_string(),
                    agent_id: None,
                    detail: err.clone(),
                    completed: 0,
                    total: 0,
                },
            );
            return Err(err);
        }
    };

    // Atomic persist to app data directory
    let _ = fs::create_dir_all(&data_dir);
    let report_path = data_dir.join("checkup_report.json");
    let tmp_path = data_dir.join("checkup_report.json.tmp");
    let serialized = serde_json::to_string_pretty(&report).map_err(|e| {
        if zh {
            format!("序列化体检报告失败: {}", e)
        } else {
            format!("Failed to serialize checkup report: {}", e)
        }
    })?;
    fs::write(&tmp_path, serialized).map_err(|e| {
        if zh {
            format!("写入临时体检报告失败: {}", e)
        } else {
            format!("Failed to write temporary checkup report: {}", e)
        }
    })?;
    fs::rename(&tmp_path, &report_path).map_err(|e| {
        if zh {
            format!("落盘体检报告失败: {}", e)
        } else {
            format!("Failed to persist checkup report: {}", e)
        }
    })?;

    if let Some(state) = app.try_state::<AppState>() {
        if let Ok(mut s) = state.scan_status.write() {
            *s = ScanStatus::DataReady;
        }
    }

    let total = report.agents.len() as i64;
    let _ = app.emit(
        "checkup:progress",
        CheckupProgressEvent {
            phase: "done".to_string(),
            agent_id: None,
            detail: if zh {
                format!("本地体检完成（耗时 {} ms）", report.duration_ms)
            } else {
                format!("Local checkup complete ({} ms)", report.duration_ms)
            },
            completed: total,
            total,
        },
    );
    let _ = app.emit("checkup:complete", &report);

    Ok(report)
}

#[tauri::command]
async fn load_checkup(app: tauri::AppHandle) -> Result<Option<CheckupReport>, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let report_path = data_dir.join("checkup_report.json");
    if !report_path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&report_path).map_err(|e| e.to_string())?;
    let report: CheckupReport =
        serde_json::from_str(&raw).map_err(|e| format!("读取本地体检报告失败: {}", e))?;
    Ok(Some(report))
}

#[tauri::command]
async fn cancel_checkup(state: tauri::State<'_, AppState>) -> Result<(), String> {
    if let Ok(guard) = state.cancel_token.read() {
        if let Some(ref token) = *guard {
            token.cancel();
        }
    }
    Ok(())
}

#[tauri::command]
async fn list_quarantine() -> Result<Vec<QuarantineRecord>, String> {
    let qroot = quarantine::default_quarantine_root();
    tokio::task::spawn_blocking(move || quarantine::list_quarantine_in(&qroot))
        .await
        .map_err(|e| format!("读取隔离区任务异常: {}", e))?
}

#[tauri::command]
async fn quarantine_item(req: QuarantineRequest) -> Result<QuarantineRecord, String> {
    let qroot = quarantine::default_quarantine_root();
    let home = quarantine::resolve_home_dir();
    tokio::task::spawn_blocking(move || quarantine::quarantine_item_in(&qroot, &home, req))
        .await
        .map_err(|e| format!("隔离迁移任务异常: {}", e))?
}

#[tauri::command]
async fn restore_quarantine_item(quarantine_id: String) -> Result<QuarantineRecord, String> {
    let qroot = quarantine::default_quarantine_root();
    tokio::task::spawn_blocking(move || quarantine::restore_quarantine_item_in(&qroot, &quarantine_id))
        .await
        .map_err(|e| format!("隔离还原任务异常: {}", e))?
}

#[tauri::command]
async fn purge_quarantine_item(quarantine_id: String) -> Result<(), String> {
    let qroot = quarantine::default_quarantine_root();
    tokio::task::spawn_blocking(move || quarantine::purge_quarantine_item_in(&qroot, &quarantine_id))
        .await
        .map_err(|e| format!("隔离清理任务异常: {}", e))?
}

#[tauri::command]
async fn reveal_in_finder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    let zh = app
        .path()
        .app_data_dir()
        .ok()
        .map(|d| Locale::resolve(&d, None).is_zh())
        .unwrap_or(false);
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(if zh {
            "路径不能为空".to_string()
        } else {
            "Path cannot be empty".to_string()
        });
    }
    let expanded = expand_tilde(trimmed);
    let canonical = fs::canonicalize(&expanded).map_err(|_| {
        if zh {
            format!("找不到路径：{}", expanded.display())
        } else {
            format!("Path not found: {}", expanded.display())
        }
    })?;

    #[cfg(target_os = "macos")]
    {
        let status = Command::new("open")
            .arg("-R")
            .arg(&canonical)
            .status()
            .map_err(|e| {
                if zh {
                    format!("无法打开 Finder: {}", e)
                } else {
                    format!("Unable to open Finder: {}", e)
                }
            })?;
        if !status.success() {
            return Err(if zh {
                "Finder 打开路径失败".to_string()
            } else {
                "Finder failed to reveal path".to_string()
            });
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = canonical;
    }

    Ok(())
}

#[tauri::command]
fn get_byok_config(app: tauri::AppHandle) -> Result<ByokConfig, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(load_byok_config_from_db(&data_dir))
}

#[tauri::command]
fn save_byok_config(
    app: tauri::AppHandle,
    req: SaveByokConfigRequest,
) -> Result<ByokConfig, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let provider = keychain::normalize_provider_account(&req.provider)?;
    let (default_model, default_endpoint) = byok::default_provider_meta(&provider);
    let model = if req.model.trim().is_empty() {
        default_model
    } else {
        req.model.trim()
    };
    let endpoint = if req.endpoint.trim().is_empty() {
        default_endpoint
    } else {
        req.endpoint.trim()
    };

    if !endpoint.is_empty() {
        let _ = byok::chat_url_for_provider(&provider, endpoint)?;
    }

    // Store raw API key ONLY in macOS Keychain; SQLite keeps only non-secret presence + 4-char redacted hint.
    if let Some(raw_key) = req.api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        let hint = keychain::save_secret(&provider, raw_key)?;
        db::set_config(&data_dir, &byok_has_key_slot(&provider), "1")
            .map_err(|e| e.to_string())?;
        db::set_config(&data_dir, &byok_key_hint_slot(&provider), &hint)
            .map_err(|e| e.to_string())?;
    }

    db::set_config(
        &data_dir,
        "byok_enabled",
        if req.enabled { "1" } else { "0" },
    )
    .map_err(|e| e.to_string())?;
    db::set_config(&data_dir, "byok_provider", &provider).map_err(|e| e.to_string())?;
    db::set_config(&data_dir, "byok_model", model).map_err(|e| e.to_string())?;
    db::set_config(&data_dir, "byok_endpoint", endpoint).map_err(|e| e.to_string())?;

    Ok(load_byok_config_from_db(&data_dir))
}

#[tauri::command]
fn delete_byok_key(app: tauri::AppHandle, provider: String) -> Result<ByokConfig, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let norm = keychain::normalize_provider_account(&provider)?;
    keychain::delete_secret(&norm)?;
    let _ = db::delete_config(&data_dir, &byok_has_key_slot(&norm));
    let _ = db::delete_config(&data_dir, &byok_key_hint_slot(&norm));
    Ok(load_byok_config_from_db(&data_dir))
}

#[tauri::command]
async fn test_byok_connection(
    app: tauri::AppHandle,
    req: SaveByokConfigRequest,
    locale: Option<String>,
) -> Result<ByokTestResult, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let resolved_locale = Locale::resolve(&data_dir, locale.as_deref());
    let norm_provider = keychain::normalize_provider_account(&req.provider)?;
    let inline_key = req
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(String::from);
    let resolved_key = match inline_key {
        Some(k) => Some(k),
        None => keychain::load_secret(&norm_provider)?,
    };

    byok::test_connection_with_locale(&req, resolved_key.as_deref(), &data_dir, resolved_locale)
        .await
}

#[tauri::command]
async fn preview_byok_payload(
    app: tauri::AppHandle,
    locale: Option<String>,
) -> Result<ByokPayloadPreview, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let resolved_locale = Locale::resolve(&data_dir, locale.as_deref());
    let cfg = load_byok_config_from_db(&data_dir);
    let report_path = data_dir.join("checkup_report.json");
    let report = fs::read_to_string(&report_path)
        .ok()
        .and_then(|raw| serde_json::from_str::<CheckupReport>(&raw).ok());
    let (preview, _refs) = byok::build_redacted_payload_and_refs_with_locale(
        report.as_ref(),
        &cfg.provider,
        &cfg.model,
        &cfg.endpoint,
        resolved_locale,
    );
    Ok(preview)
}

#[tauri::command]
async fn run_byok_diagnosis(
    app: tauri::AppHandle,
    locale: Option<String>,
) -> Result<ByokDiagnosisResult, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let resolved_locale = Locale::resolve(&data_dir, locale.as_deref());
    let zh = resolved_locale.is_zh();
    let cfg = load_byok_config_from_db(&data_dir);
    let report_path = data_dir.join("checkup_report.json");
    let raw_report = fs::read_to_string(&report_path).map_err(|_| {
        if zh {
            "请先完成一次本地体检，再启动 AI 深度复诊".to_string()
        } else {
            "Run a local checkup before starting an AI deep review.".to_string()
        }
    })?;
    let report: CheckupReport = serde_json::from_str(&raw_report).map_err(|e| {
        if zh {
            format!("读取本地体检报告失败，请重新体检: {}", e)
        } else {
            format!("Failed to read local checkup report. Please rescan: {}", e)
        }
    })?;

    let norm_provider = keychain::normalize_provider_account(&cfg.provider)?;
    let api_key = if norm_provider == "ollama" || byok::is_local_endpoint(&cfg.endpoint) {
        None
    } else {
        keychain::load_secret(&norm_provider)?
    };

    let result = byok::run_diagnosis_with_locale(
        &cfg,
        api_key.as_deref(),
        &report,
        &data_dir,
        resolved_locale,
    )
    .await?;

    // Best-effort atomic cache of last BYOK diagnosis
    let diag_path = data_dir.join("byok_diagnosis.json");
    let diag_tmp = data_dir.join("byok_diagnosis.json.tmp");
    if let Ok(serialized) = serde_json::to_string_pretty(&result) {
        if fs::write(&diag_tmp, serialized).is_ok() {
            let _ = fs::rename(&diag_tmp, &diag_path);
        }
    }

    Ok(result)
}

#[tauri::command]
fn get_curated_rules_info(app: tauri::AppHandle) -> Result<CuratedRulesInfo, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(load_curated_info_for_dir(&data_dir))
}

#[tauri::command]
async fn refresh_curated_rules(app: tauri::AppHandle) -> Result<CuratedRulesInfo, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let zh = Locale::resolve(&data_dir, None).is_zh();
    let current = load_curated_info_for_dir(&data_dir);

    let custom_url = db::get_config(&data_dir, "curated_rules_url")
        .ok()
        .flatten()
        .filter(|u| !u.trim().is_empty());
    let target_url = byok::validate_curated_refresh_url(
        custom_url.as_deref().unwrap_or(DEFAULT_CURATED_RULES_URL),
    )?;

    let proxy_state = crate::proxy::detect_proxy_with_config(&data_dir);
    let client = byok::build_http_client(&target_url, proxy_state.proxy_url.as_deref(), 10)?;

    let resp = client.get(&target_url).send().await.map_err(|e| {
        if zh {
            format!("暂时无法拉取远端规则库（已保留本地 v{}）：{}", current.version, e)
        } else {
            format!("Could not fetch remote rules (kept local v{}): {}", current.version, e)
        }
    })?;
    if !resp.status().is_success() {
        return Err(if zh {
            format!(
                "远端规则库返回 HTTP {}（已保留本地 v{}）",
                resp.status().as_u16(),
                current.version
            )
        } else {
            format!(
                "Remote rule registry returned HTTP {} (kept local v{})",
                resp.status().as_u16(),
                current.version
            )
        });
    }

    let raw = resp.text().await.map_err(|e| {
        if zh {
            format!("读取远端规则库内容失败: {}", e)
        } else {
            format!("Failed to read remote rule registry: {}", e)
        }
    })?;
    let catalog = parse_curated_catalog(&raw).map_err(|e| {
        if zh {
            format!("远端规则库校验未通过（已拒绝写入）：{}", e)
        } else {
            format!("Remote rule registry failed validation: {}", e)
        }
    })?;
    if catalog.version.trim().is_empty() || catalog.upgrades.is_empty() {
        return Err(if zh {
            "远端规则库缺少版本号或升级条目，已拒绝覆盖本地规则".to_string()
        } else {
            "Remote rule registry is missing version or entries; local rules preserved.".to_string()
        });
    }

    fs::create_dir_all(&data_dir).map_err(|e| {
        if zh {
            format!("创建数据目录失败: {}", e)
        } else {
            format!("Failed to create app data directory: {}", e)
        }
    })?;
    let target_path = data_dir.join("curated-upgrades.json");
    let tmp_path = data_dir.join("curated-upgrades.json.tmp");
    fs::write(&tmp_path, &raw).map_err(|e| {
        if zh {
            format!("写入临时规则库失败: {}", e)
        } else {
            format!("Failed to write temporary rule registry: {}", e)
        }
    })?;
    fs::rename(&tmp_path, &target_path).map_err(|e| {
        if zh {
            format!("更新本地规则库失败: {}", e)
        } else {
            format!("Failed to update local rule registry: {}", e)
        }
    })?;

    let updated_at = Utc::now().to_rfc3339();
    let _ = db::set_config(&data_dir, "curated_rules_updated_at", &updated_at);

    Ok(parse_curated_info(&raw, "cached_remote", Some(updated_at)))
}

#[tauri::command]
fn get_app_config(app: tauri::AppHandle, key: String) -> Result<Option<String>, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    db::get_config(&data_dir, &key).map_err(|e| e.to_string())
}

#[tauri::command]
fn set_app_config(app: tauri::AppHandle, key: String, value: String) -> Result<(), String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    db::set_config(&data_dir, &key, &value).map_err(|e| e.to_string())?;
    if key == "locale" {
        let resolved = Locale::resolve(&data_dir, Some(&value));
        let _ = apply_native_menus(&app, resolved);
    }
    Ok(())
}

#[tauri::command]
fn sync_native_menu(app: tauri::AppHandle, locale: String) -> Result<(), String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let resolved = Locale::resolve(&data_dir, Some(&locale));
    apply_native_menus(&app, resolved).map_err(|e| e.to_string())
}

fn build_app_menu(app: &tauri::AppHandle, locale: Locale) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let zh = locale.is_zh();
    let about = MenuItemBuilder::with_id(
        "about",
        if zh { "关于 AgentSense" } else { "About AgentSense" },
    )
    .build(app)?;
    let prefs = MenuItemBuilder::with_id("prefs", if zh { "设置…" } else { "Settings…" })
        .accelerator("Cmd+,")
        .build(app)?;
    let checkup_item = MenuItemBuilder::with_id(
        "run_checkup",
        if zh { "重新扫描" } else { "Rescan" },
    )
    .accelerator("Cmd+R")
    .build(app)?;
    let quit = PredefinedMenuItem::quit(
        app,
        Some(if zh { "退出 AgentSense" } else { "Quit AgentSense" }),
    )?;

    let app_menu = SubmenuBuilder::new(app, "AgentSense")
        .item(&about)
        .separator()
        .item(&prefs)
        .item(&checkup_item)
        .separator()
        .item(&quit)
        .build()?;

    let close_window = MenuItemBuilder::with_id(
        "close_window",
        if zh { "关闭窗口" } else { "Close Window" },
    )
    .accelerator("Cmd+W")
    .build(app)?;
    let file_menu = SubmenuBuilder::new(app, if zh { "文件" } else { "File" })
        .item(&close_window)
        .build()?;

    let undo = PredefinedMenuItem::undo(app, Some(if zh { "撤销" } else { "Undo" }))?;
    let redo = PredefinedMenuItem::redo(app, Some(if zh { "重做" } else { "Redo" }))?;
    let cut = PredefinedMenuItem::cut(app, Some(if zh { "剪切" } else { "Cut" }))?;
    let copy = PredefinedMenuItem::copy(app, Some(if zh { "复制" } else { "Copy" }))?;
    let paste = PredefinedMenuItem::paste(app, Some(if zh { "粘贴" } else { "Paste" }))?;
    let select_all =
        PredefinedMenuItem::select_all(app, Some(if zh { "全选" } else { "Select All" }))?;
    let edit_menu = SubmenuBuilder::new(app, if zh { "编辑" } else { "Edit" })
        .item(&undo)
        .item(&redo)
        .separator()
        .item(&cut)
        .item(&copy)
        .item(&paste)
        .separator()
        .item(&select_all)
        .build()?;

    let view_report = MenuItemBuilder::with_id(
        "view_report",
        if zh { "概览" } else { "Overview" },
    )
    .accelerator("Cmd+1")
    .build(app)?;
    let view_bills = MenuItemBuilder::with_id(
        "view_bills",
        if zh { "Token 账单" } else { "Token Bills" },
    )
    .accelerator("Cmd+2")
    .build(app)?;
    let view_upgrades = MenuItemBuilder::with_id(
        "view_upgrades",
        if zh { "官方升级" } else { "Upgrades" },
    )
    .accelerator("Cmd+3")
    .build(app)?;
    let view_quarantine = MenuItemBuilder::with_id(
        "view_quarantine",
        if zh { "隔离区" } else { "Quarantine" },
    )
    .accelerator("Cmd+4")
    .build(app)?;
    let view_backup = MenuItemBuilder::with_id(
        "view_backup",
        if zh { "备份与防绑死" } else { "Backup & Portability" },
    )
    .accelerator("Cmd+5")
    .build(app)?;
    let view_menu = SubmenuBuilder::new(app, if zh { "视图" } else { "View" })
        .item(&view_report)
        .item(&view_bills)
        .item(&view_upgrades)
        .item(&view_quarantine)
        .item(&view_backup)
        .separator()
        .item(&checkup_item)
        .build()?;

    let minimize =
        PredefinedMenuItem::minimize(app, Some(if zh { "最小化" } else { "Minimize" }))?;
    let zoom = PredefinedMenuItem::maximize(app, Some(if zh { "缩放" } else { "Zoom" }))?;
    let window_menu = SubmenuBuilder::new(app, if zh { "窗口" } else { "Window" })
        .item(&minimize)
        .item(&zoom)
        .build()?;

    let help_about = MenuItemBuilder::with_id(
        "about_help",
        if zh { "关于 AgentSense" } else { "About AgentSense" },
    )
    .build(app)?;
    let help_menu = SubmenuBuilder::new(app, if zh { "帮助" } else { "Help" })
        .item(&help_about)
        .build()?;

    MenuBuilder::new(app)
        .item(&app_menu)
        .item(&file_menu)
        .item(&edit_menu)
        .item(&view_menu)
        .item(&window_menu)
        .item(&help_menu)
        .build()
}

fn build_tray_menu(
    app: &tauri::AppHandle,
    locale: Locale,
) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let zh = locale.is_zh();
    let show = MenuItemBuilder::with_id(
        "tray_show",
        if zh { "显示 AgentSense" } else { "Show AgentSense" },
    )
    .build(app)?;
    let quit_tray = MenuItemBuilder::with_id(
        "tray_quit",
        if zh { "退出 AgentSense" } else { "Quit AgentSense" },
    )
    .build(app)?;
    MenuBuilder::new(app)
        .item(&show)
        .separator()
        .item(&quit_tray)
        .build()
}

fn apply_native_menus(app: &tauri::AppHandle, locale: Locale) -> tauri::Result<()> {
    let menu = build_app_menu(app, locale)?;
    app.set_menu(menu)?;
    if let Some(tray) = app.tray_by_id("main") {
        let tray_menu = build_tray_menu(app, locale)?;
        tray.set_menu(Some(tray_menu))?;
    }
    Ok(())
}

#[tauri::command]
async fn get_proxy_state() -> Result<ProxyState, String> {
    Ok(crate::proxy::detect_proxy())
}

#[tauri::command]
async fn preview_local_backup(app: tauri::AppHandle) -> Result<BackupPreview, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || backup::preview_for_app_data(&data_dir))
        .await
        .map_err(|e| format!("生成备份预览任务异常: {}", e))?
}

#[tauri::command]
async fn export_local_backup(app: tauri::AppHandle) -> Result<BackupExportResult, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || backup::export_for_app_data(&data_dir))
        .await
        .map_err(|e| format!("导出备份包任务异常: {}", e))?
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("Failed to resolve app data directory: {}", e))?;
            let _ = fs::create_dir_all(&data_dir);

            let app_state = AppState::new(data_dir.clone());
            app.manage(app_state);

            // Detect local proxy in background (does not block startup)
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                let proxy_state = crate::proxy::detect_proxy();
                let _ = app_handle.emit("proxy:state-changed", &proxy_state);
            });

            let initial_locale = Locale::resolve(&data_dir, None);

            // Tray icon menu & click handler
            if let Some(tray) = app.tray_by_id("main") {
                let tray_menu = build_tray_menu(app.handle(), initial_locale)?;
                tray.set_menu(Some(tray_menu))?;

                let main_window = app
                    .get_webview_window("main")
                    .ok_or_else(|| "Main window not found")?;
                tray.on_menu_event(move |app, event| match event.id().as_ref() {
                    "tray_show" => {
                        let _ = main_window.show();
                        let _ = main_window.set_focus();
                    }
                    "tray_quit" => {
                        app.exit(0);
                    }
                    _ => {}
                });

                let w = app
                    .get_webview_window("main")
                    .ok_or_else(|| "Main window not found")?;
                tray.on_tray_icon_event(move |_tray, event| {
                    if let tauri::tray::TrayIconEvent::Click { .. } = event {
                        let _ = w.show();
                        let _ = w.set_focus();
                    }
                });
            }

            // Native macOS menu matching v2 four-chapter IA
            let menu = build_app_menu(app.handle(), initial_locale)?;
            app.set_menu(menu)?;

            app.on_menu_event(move |app, event| {
                let id = event.id().as_ref();
                let win = app.get_webview_window("main");

                let emit_void = |ev: &str| {
                    if let Some(ref w) = win {
                        let _ = w.emit(ev, ());
                    } else {
                        let _ = app.emit(ev, ());
                    }
                };
                let emit_str = |ev: &str, payload: &str| {
                    if let Some(ref w) = win {
                        let _ = w.emit(ev, payload);
                    } else {
                        let _ = app.emit(ev, payload);
                    }
                };

                match id {
                    "run_checkup" => emit_void("menu:run-checkup"),
                    "prefs" => emit_void("menu:open-prefs"),
                    "about" | "about_help" => emit_void("menu:open-about"),
                    "close_window" => {
                        if let Some(ref w) = win {
                            let _ = w.hide();
                        }
                    }
                    "view_report" => emit_str("menu:switch-view", "report"),
                    "view_bills" => emit_str("menu:switch-view", "bills"),
                    "view_upgrades" => emit_str("menu:switch-view", "upgrades"),
                    "view_quarantine" => emit_str("menu:switch-view", "quarantine"),
                    "view_backup" => emit_str("menu:switch-view", "backup"),
                    _ => {}
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            run_checkup,
            load_checkup,
            cancel_checkup,
            list_quarantine,
            quarantine_item,
            restore_quarantine_item,
            purge_quarantine_item,
            reveal_in_finder,
            get_byok_config,
            save_byok_config,
            delete_byok_key,
            test_byok_connection,
            preview_byok_payload,
            run_byok_diagnosis,
            get_curated_rules_info,
            refresh_curated_rules,
            get_app_config,
            set_app_config,
            sync_native_menu,
            get_proxy_state,
            preview_local_backup,
            export_local_backup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_curated_upgrades_json_parses() {
        let info = parse_curated_info(BUILTIN_CURATED_UPGRADES_JSON, "builtin", None);
        assert_eq!(info.version, "2026.12.06");
        assert!(info.mapping_count >= 7);
        assert_eq!(info.static_rule_count, 12);
        assert_eq!(info.source, "builtin");
    }
}
