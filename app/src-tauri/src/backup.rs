// AgentSense v0.3: read-only backup planner + redacted offline ZIP export.
// All discovery is restricted to the declarative agent registry layouts and
// paths inside the user's home / scan root allowlist. Original files are
// never modified; secrets are redacted only inside staged backup copies.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, Utc};
use serde::{Deserialize, Serialize};

use crate::collectors::registry::{
    self, AgentSpec, McpConfigSpec, PathPattern, ResolveContext, SkillSourceSpec, SkillSourceTier,
};
use crate::contract_generated::{
    BackupAssetItem, BackupExcludedItem, BackupExportResult, BackupPreview,
};
use crate::scanner::parsers::{
    estimate_tokens, redact_secrets_in_text, sha256_hex, REDACTED_SECRET_PLACEHOLDER,
};

const MANIFEST_SCHEMA_VERSION: &str = "0.3-backup-1";
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 30 * 1024 * 1024;
const MAX_WALK_DEPTH: usize = 12;
const SKIP_DIR_NAMES: &[&str] = &[".git", "node_modules", "__pycache__"];
const INSTRUCTION_EXTENSIONS: &[&str] = &["md", "mdc", "txt", "rules"];
const MAX_PROJECTS: usize = 100;
const SKIP_PROJECT_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "dist",
    "build",
    "__pycache__",
    "Applications",
    "Desktop",
    "Documents",
    "Downloads",
    "Library",
    "Movies",
    "Music",
    "Pictures",
    "Public",
];

static PROBE_SEQ: AtomicU64 = AtomicU64::new(1);
static STAGE_SEQ: AtomicU64 = AtomicU64::new(1);
static EXPORT_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone)]
pub(crate) struct BackupRoots {
    pub home: PathBuf,
    pub scan_root: PathBuf,
    pub data_dir: PathBuf,
    pub target_dir: PathBuf,
}

#[derive(Debug, Clone)]
struct StagedInfo {
    bytes_len: i64,
    estimated_tokens: i64,
    redacted: bool,
}

#[derive(Debug, Clone)]
struct PlannedFile {
    archive_path: String,
    agent_id: String,
    kind: String,
    bytes: Vec<u8>,
    sha256: String,
    redacted: bool,
}

#[derive(Debug, Clone)]
struct BackupPlan {
    preview: BackupPreview,
    files: Vec<PlannedFile>,
    stamp: String,
    target_dir: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ManifestFile {
    archive_path: String,
    agent_id: String,
    kind: String,
    bytes: i64,
    sha256: String,
    redacted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BackupManifest {
    schema_version: String,
    created_at: String,
    app_version: String,
    agent_count: i64,
    asset_count: i64,
    file_count: i64,
    redacted_secret_count: i64,
    files: Vec<ManifestFile>,
    redacted_paths: Vec<String>,
    excluded: Vec<BackupExcludedItem>,
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn expand_tilde_with_home(raw: &str, home: &Path) -> PathBuf {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("~/") {
        home.join(rest)
    } else if trimmed == "~" {
        home.to_path_buf()
    } else {
        PathBuf::from(trimmed)
    }
}

fn sanitize_component(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." || cleaned.chars().all(|c| c == '.') {
        "item".to_string()
    } else {
        cleaned
    }
}

fn archive_name_for_stamp(stamp: &str, suffix: u32) -> String {
    if suffix <= 1 {
        format!("AgentSense-Backup-{}.zip", stamp)
    } else {
        format!("AgentSense-Backup-{}-{}.zip", stamp, suffix)
    }
}

fn next_archive_name_in_dir(target_dir: &Path, stamp: &str) -> String {
    let mut suffix = 1u32;
    loop {
        let candidate = archive_name_for_stamp(stamp, suffix);
        if !target_dir.join(&candidate).exists() {
            return candidate;
        }
        suffix = suffix.saturating_add(1);
    }
}

fn split_archive_ext(path: &str) -> (&str, &str) {
    if let Some(last_slash) = path.rfind('/') {
        let file = &path[last_slash + 1..];
        if let Some(dot) = file.rfind('.') {
            if dot > 0 {
                return (&path[..last_slash + 1 + dot], &path[last_slash + 1 + dot..]);
            }
        }
    } else if let Some(dot) = path.rfind('.') {
        if dot > 0 {
            return (&path[..dot], &path[dot..]);
        }
    }
    (path, "")
}

fn asset_id(kind: &str, agent_id: &str, archive_path: &str) -> String {
    let digest = sha256_hex(archive_path.as_bytes());
    format!("{}-{}-{}", kind, agent_id, &digest[..10])
}

fn dir_is_writable(dir: &Path) -> bool {
    if !dir.is_dir() {
        return false;
    }
    let seq = PROBE_SEQ.fetch_add(1, Ordering::Relaxed);
    let probe = dir.join(format!(
        ".agentsense-write-probe-{}-{}",
        std::process::id(),
        seq
    ));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub(crate) fn resolve_target_dir(home: &Path, data_dir: &Path) -> PathBuf {
    let downloads = home.join("Downloads");
    if dir_is_writable(&downloads) {
        downloads
    } else {
        data_dir.join("backups")
    }
}

pub(crate) fn resolve_scan_root_for_backup(data_dir: &Path, home: &Path) -> PathBuf {
    let report_path = data_dir.join("checkup_report.json");
    if let Ok(raw) = fs::read_to_string(&report_path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(root) = value
                .get("scan_root")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty() && *s != "/")
            {
                return expand_tilde_with_home(root, home);
            }
        }
    }
    if let Ok(Some(stored)) = crate::db::get_config(data_dir, "scan_root") {
        let trimmed = stored.trim();
        if !trimmed.is_empty() && trimmed != "/" {
            return expand_tilde_with_home(trimmed, home);
        }
    }
    home.to_path_buf()
}

struct Planner<'a> {
    ctx: &'a ResolveContext,
    roots: &'a BackupRoots,
    allow_roots: Vec<PathBuf>,
    forbidden_roots: Vec<PathBuf>,
    assets: Vec<BackupAssetItem>,
    files: Vec<PlannedFile>,
    excluded: Vec<BackupExcludedItem>,
    seen_excluded: HashSet<(String, String, String)>,
    seen_source_files: HashSet<PathBuf>,
    seen_skill_dirs: HashSet<PathBuf>,
    used_archive_paths: HashSet<String>,
    agent_ids: HashSet<String>,
    cumulative_bytes: u64,
    total_redacted: i64,
}

impl<'a> Planner<'a> {
    fn new(ctx: &'a ResolveContext, roots: &'a BackupRoots) -> Self {
        let home_norm = lexical_normalize(&roots.home);
        let scan_norm = lexical_normalize(&roots.scan_root);
        let data_norm = lexical_normalize(&roots.data_dir);
        let home_canon = fs::canonicalize(&roots.home).unwrap_or_else(|_| home_norm.clone());
        let scan_canon = fs::canonicalize(&roots.scan_root).unwrap_or_else(|_| scan_norm.clone());
        let data_canon = fs::canonicalize(&roots.data_dir).unwrap_or_else(|_| data_norm.clone());
        let agentsense_norm = lexical_normalize(&roots.home.join(".agentsense"));
        let agentsense_canon = fs::canonicalize(&agentsense_norm)
            .unwrap_or_else(|_| agentsense_norm.clone());
        let keychain_norm = lexical_normalize(&roots.home.join("Library/Keychains"));

        let mut allow_roots = vec![home_canon];
        if !allow_roots.contains(&scan_canon) {
            allow_roots.push(scan_canon);
        }

        let mut forbidden_roots = vec![
            agentsense_norm.clone(),
            agentsense_canon,
            data_norm,
            data_canon,
            keychain_norm,
        ];
        forbidden_roots.sort();
        forbidden_roots.dedup();

        Self {
            ctx,
            roots,
            allow_roots,
            forbidden_roots,
            assets: Vec::new(),
            files: Vec::new(),
            excluded: Vec::new(),
            seen_excluded: HashSet::new(),
            seen_source_files: HashSet::new(),
            seen_skill_dirs: HashSet::new(),
            used_archive_paths: HashSet::new(),
            agent_ids: HashSet::new(),
            cumulative_bytes: 0,
            total_redacted: 0,
        }
    }

    fn exclude(&mut self, source_path: &Path, agent_id: &str, reason: &str) {
        let source = source_path.display().to_string();
        let key = (source.clone(), agent_id.to_string(), reason.to_string());
        if self.seen_excluded.insert(key) {
            self.excluded.push(BackupExcludedItem {
                source_path: source,
                agent_id: agent_id.to_string(),
                reason: reason.to_string(),
            });
        }
    }

    fn path_in_forbidden_roots(&self, path: &Path) -> bool {
        let norm = lexical_normalize(path);
        let canon = fs::canonicalize(path).unwrap_or_else(|_| norm.clone());
        self.forbidden_roots
            .iter()
            .any(|root| norm.starts_with(root) || canon.starts_with(root))
    }

    fn is_forbidden_path(&self, path: &Path) -> bool {
        if self.path_in_forbidden_roots(path) {
            return true;
        }
        let components: Vec<String> = path
            .components()
            .filter_map(|comp| match comp {
                Component::Normal(s) => Some(s.to_string_lossy().to_string()),
                _ => None,
            })
            .collect();
        for (idx, name) in components.iter().enumerate() {
            let lower = name.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                ".agentsense"
                    | ".ssh"
                    | ".aws"
                    | ".gnupg"
                    | ".kube"
                    | ".azure"
                    | "keychains"
            ) {
                return true;
            }
            if idx + 1 < components.len() {
                let next_lower = components[idx + 1].to_ascii_lowercase();
                if lower == ".config" && matches!(next_lower.as_str(), "gcloud" | "gh") {
                    return true;
                }
            }
            if lower == ".env" || lower.starts_with(".env.") {
                return true;
            }
            if matches!(
                lower.as_str(),
                ".netrc"
                    | ".npmrc"
                    | ".pypirc"
                    | ".credentials.json"
                    | "id_rsa"
                    | "id_ed25519"
                    | "id_ecdsa"
                    | "id_dsa"
                    | "credentials"
                    | "credentials.json"
            ) {
                return true;
            }
            if lower.ends_with(".pem")
                || lower.ends_with(".key")
                || lower.ends_with(".p12")
                || lower.ends_with(".pfx")
            {
                return true;
            }
        }
        false
    }

    fn is_within_allow_roots(&self, canonical: &Path) -> bool {
        self.allow_roots
            .iter()
            .any(|root| canonical.starts_with(root))
    }

    fn validate_existing_path(&mut self, logical: &Path, agent_id: &str) -> Option<PathBuf> {
        let meta = match fs::symlink_metadata(logical) {
            Ok(meta) => meta,
            Err(err) if err.kind() == ErrorKind::NotFound => return None,
            Err(_) => {
                self.exclude(logical, agent_id, "unreadable");
                return None;
            }
        };

        if meta.file_type().is_symlink() && fs::metadata(logical).is_err() {
            self.exclude(logical, agent_id, "broken_symlink");
            return None;
        }

        if self.is_forbidden_path(logical) {
            self.exclude(logical, agent_id, "secret_risk");
            return None;
        }

        let canonical = match fs::canonicalize(logical) {
            Ok(path) => path,
            Err(_) => {
                self.exclude(logical, agent_id, "unreadable");
                return None;
            }
        };

        if self.is_forbidden_path(&canonical) {
            self.exclude(logical, agent_id, "secret_risk");
            return None;
        }
        if !self.is_within_allow_roots(&canonical) {
            self.exclude(logical, agent_id, "outside_allowlist");
            return None;
        }
        Some(canonical)
    }

    fn allocate_archive_path(&mut self, desired: String) -> String {
        if self.used_archive_paths.insert(desired.clone()) {
            return desired;
        }
        let (prefix, ext) = split_archive_ext(&desired);
        let mut suffix = 2u32;
        loop {
            let candidate = format!("{}-{}{}", prefix, suffix, ext);
            if self.used_archive_paths.insert(candidate.clone()) {
                return candidate;
            }
            suffix = suffix.saturating_add(1);
        }
    }

    fn push_asset(&mut self, asset: BackupAssetItem) {
        self.agent_ids.insert(asset.agent_id.clone());
        self.assets.push(asset);
    }

    fn stage_file(
        &mut self,
        logical: &Path,
        canonical: &Path,
        archive_path: String,
        agent_id: &str,
        kind: &str,
    ) -> Option<StagedInfo> {
        if !self.seen_source_files.insert(canonical.to_path_buf()) {
            return None;
        }

        let meta = match fs::metadata(canonical) {
            Ok(meta) if meta.is_file() => meta,
            Ok(_) => return None,
            Err(_) => {
                self.exclude(logical, agent_id, "unreadable");
                return None;
            }
        };
        if meta.len() > MAX_FILE_BYTES
            || self.cumulative_bytes.saturating_add(meta.len()) > MAX_TOTAL_BYTES
        {
            self.exclude(logical, agent_id, "unreadable");
            return None;
        }

        let raw = match fs::read(canonical) {
            Ok(bytes) => bytes,
            Err(_) => {
                self.exclude(logical, agent_id, "unreadable");
                return None;
            }
        };
        if raw.len() as u64 > MAX_FILE_BYTES
            || self.cumulative_bytes.saturating_add(raw.len() as u64) > MAX_TOTAL_BYTES
        {
            self.exclude(logical, agent_id, "unreadable");
            return None;
        }

        let (staged_bytes, redacted, hits, estimated_tokens) = match String::from_utf8(raw) {
            Ok(text) => {
                let (redacted_text, hits) = redact_secrets_in_text(&text);
                let tokens = estimate_tokens(&redacted_text);
                (redacted_text.into_bytes(), hits > 0, hits, tokens)
            }
            Err(err) => {
                let bytes = err.into_bytes();
                let tokens = estimate_tokens(&String::from_utf8_lossy(&bytes));
                (bytes, false, 0usize, tokens)
            }
        };
        if self
            .cumulative_bytes
            .saturating_add(staged_bytes.len() as u64)
            > MAX_TOTAL_BYTES
        {
            self.exclude(logical, agent_id, "unreadable");
            return None;
        }

        self.cumulative_bytes = self
            .cumulative_bytes
            .saturating_add(staged_bytes.len() as u64);
        self.total_redacted += hits as i64;
        let sha256 = sha256_hex(&staged_bytes);
        let bytes_len = staged_bytes.len() as i64;
        self.files.push(PlannedFile {
            archive_path: archive_path.clone(),
            agent_id: agent_id.to_string(),
            kind: kind.to_string(),
            bytes: staged_bytes,
            sha256,
            redacted,
        });
        Some(StagedInfo {
            bytes_len,
            estimated_tokens,
            redacted,
        })
    }

    fn collect_spec_global(&mut self, spec: &'static AgentSpec) {
        self.collect_layout(
            spec,
            None,
            "",
            spec.global_instruction_paths,
            spec.global_skill_sources,
            spec.global_mcp_configs,
        );
    }

    fn collect_spec_project(
        &mut self,
        spec: &'static AgentSpec,
        project_name: &str,
        project_root: &Path,
    ) {
        let namespace = format!("projects/{}/", sanitize_component(project_name));
        self.collect_layout(
            spec,
            Some(project_root),
            &namespace,
            spec.project_instruction_paths,
            spec.project_skill_sources,
            spec.project_mcp_configs,
        );
    }

    fn collect_layout(
        &mut self,
        spec: &'static AgentSpec,
        project_root: Option<&Path>,
        namespace: &str,
        instruction_patterns: &[PathPattern],
        skill_sources: &[SkillSourceSpec],
        mcp_configs: &[McpConfigSpec],
    ) {
        for pattern in instruction_patterns {
            for path in registry::resolve_pattern(pattern, self.ctx, project_root) {
                self.collect_instruction_path(spec.id, spec.display_name, &path, namespace);
            }
        }
        for source in skill_sources {
            for path in registry::resolve_pattern(&source.pattern, self.ctx, project_root) {
                self.collect_skill_root(
                    spec.id,
                    spec.display_name,
                    source.tier,
                    &path,
                    namespace,
                );
            }
        }
        for config in mcp_configs {
            for path in registry::resolve_pattern(&config.pattern, self.ctx, project_root) {
                self.collect_mcp_config(spec.id, spec.display_name, &path, namespace);
            }
        }
    }

    fn collect_instruction_path(
        &mut self,
        agent_id: &str,
        display_name: &str,
        logical: &Path,
        namespace: &str,
    ) {
        let Some(canonical) = self.validate_existing_path(logical, agent_id) else {
            return;
        };
        let Ok(meta) = fs::metadata(&canonical) else {
            self.exclude(logical, agent_id, "unreadable");
            return;
        };
        if meta.is_file() {
            let file_name = logical
                .file_name()
                .map(|n| sanitize_component(&n.to_string_lossy()))
                .unwrap_or_else(|| "instructions.md".to_string());
            let archive = self.allocate_archive_path(format!(
                "agents/{}/instruction/{}{}",
                agent_id, namespace, file_name
            ));
            if let Some(info) =
                self.stage_file(logical, &canonical, archive.clone(), agent_id, "instruction")
            {
                self.push_asset(BackupAssetItem {
                    id: asset_id("instruction", agent_id, &archive),
                    kind: "instruction".to_string(),
                    agent_id: agent_id.to_string(),
                    display_name: display_name.to_string(),
                    source_path: logical.display().to_string(),
                    archive_path: archive,
                    bytes: info.bytes_len,
                    estimated_tokens: info.estimated_tokens,
                    redacted: info.redacted,
                });
            }
        } else if meta.is_dir() {
            let dir_name = logical
                .file_name()
                .map(|n| sanitize_component(&n.to_string_lossy()))
                .unwrap_or_else(|| "rules".to_string());
            self.walk_instruction_dir(
                agent_id,
                display_name,
                logical,
                &canonical,
                namespace,
                &dir_name,
                "",
                1,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_instruction_dir(
        &mut self,
        agent_id: &str,
        display_name: &str,
        logical_dir: &Path,
        canonical_dir: &Path,
        namespace: &str,
        dir_label: &str,
        rel_prefix: &str,
        depth: usize,
    ) {
        if depth > 2 {
            return;
        }
        let entries = match fs::read_dir(canonical_dir) {
            Ok(entries) => entries,
            Err(_) => {
                self.exclude(logical_dir, agent_id, "unreadable");
                return;
            }
        };
        let mut children: Vec<(String, PathBuf)> = entries
            .filter_map(|entry| {
                entry
                    .ok()
                    .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
            })
            .collect();
        children.sort_by(|a, b| a.0.cmp(&b.0));

        for (name, _canonical_child) in children {
            if name == ".DS_Store" || name.starts_with('.') || SKIP_DIR_NAMES.contains(&name.as_str())
            {
                continue;
            }
            let logical_child = logical_dir.join(&name);
            let Some(resolved) = self.validate_existing_path(&logical_child, agent_id) else {
                continue;
            };
            let Ok(child_meta) = fs::metadata(&resolved) else {
                continue;
            };
            if child_meta.is_dir() {
                if depth < 2 {
                    let next_rel = if rel_prefix.is_empty() {
                        sanitize_component(&name)
                    } else {
                        format!("{}/{}", rel_prefix, sanitize_component(&name))
                    };
                    self.walk_instruction_dir(
                        agent_id,
                        display_name,
                        &logical_child,
                        &resolved,
                        namespace,
                        dir_label,
                        &next_rel,
                        depth + 1,
                    );
                }
                continue;
            }
            if !child_meta.is_file() {
                continue;
            }
            let extension = logical_child
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !INSTRUCTION_EXTENSIONS.contains(&extension.as_str()) {
                continue;
            }
            let rel = if rel_prefix.is_empty() {
                sanitize_component(&name)
            } else {
                format!("{}/{}", rel_prefix, sanitize_component(&name))
            };
            let archive = self.allocate_archive_path(format!(
                "agents/{}/instruction/{}{}/{}",
                agent_id, namespace, dir_label, rel
            ));
            if let Some(info) =
                self.stage_file(&logical_child, &resolved, archive.clone(), agent_id, "instruction")
            {
                self.push_asset(BackupAssetItem {
                    id: asset_id("instruction", agent_id, &archive),
                    kind: "instruction".to_string(),
                    agent_id: agent_id.to_string(),
                    display_name: display_name.to_string(),
                    source_path: logical_child.display().to_string(),
                    archive_path: archive,
                    bytes: info.bytes_len,
                    estimated_tokens: info.estimated_tokens,
                    redacted: info.redacted,
                });
            }
        }
    }

    fn collect_mcp_config(
        &mut self,
        agent_id: &str,
        display_name: &str,
        logical: &Path,
        namespace: &str,
    ) {
        let Some(canonical) = self.validate_existing_path(logical, agent_id) else {
            return;
        };
        let Ok(meta) = fs::metadata(&canonical) else {
            self.exclude(logical, agent_id, "unreadable");
            return;
        };
        if !meta.is_file() {
            return;
        }
        let file_name = logical
            .file_name()
            .map(|n| sanitize_component(&n.to_string_lossy()))
            .unwrap_or_else(|| "mcp_config.json".to_string());
        let archive = self.allocate_archive_path(format!(
            "agents/{}/mcp_config/{}{}",
            agent_id, namespace, file_name
        ));
        if let Some(info) =
            self.stage_file(logical, &canonical, archive.clone(), agent_id, "mcp_config")
        {
            self.push_asset(BackupAssetItem {
                id: asset_id("mcp_config", agent_id, &archive),
                kind: "mcp_config".to_string(),
                agent_id: agent_id.to_string(),
                display_name: display_name.to_string(),
                source_path: logical.display().to_string(),
                archive_path: archive,
                bytes: info.bytes_len,
                estimated_tokens: info.estimated_tokens,
                redacted: info.redacted,
            });
        }
    }

    fn collect_skill_root(
        &mut self,
        agent_id: &str,
        display_name: &str,
        tier: SkillSourceTier,
        logical_root: &Path,
        namespace: &str,
    ) {
        let Some(canonical_root) = self.validate_existing_path(logical_root, agent_id) else {
            return;
        };
        let Ok(meta) = fs::metadata(&canonical_root) else {
            self.exclude(logical_root, agent_id, "unreadable");
            return;
        };
        if !meta.is_dir() {
            return;
        }
        let entries = match fs::read_dir(&canonical_root) {
            Ok(entries) => entries,
            Err(_) => {
                self.exclude(logical_root, agent_id, "unreadable");
                return;
            }
        };
        let mut children: Vec<String> = entries
            .filter_map(|entry| entry.ok().map(|e| e.file_name().to_string_lossy().to_string()))
            .collect();
        children.sort();

        for name in children {
            if name.starts_with('.') || SKIP_DIR_NAMES.contains(&name.as_str()) {
                continue;
            }
            let logical_child = logical_root.join(&name);
            self.collect_skill_child(
                agent_id,
                display_name,
                tier,
                &logical_child,
                &name,
                namespace,
            );
        }
    }

    fn collect_skill_child(
        &mut self,
        agent_id: &str,
        display_name: &str,
        tier: SkillSourceTier,
        logical_child: &Path,
        name: &str,
        namespace: &str,
    ) {
        let Some(canonical_child) = self.validate_existing_path(logical_child, agent_id) else {
            return;
        };
        let Ok(meta) = fs::metadata(&canonical_child) else {
            self.exclude(logical_child, agent_id, "unreadable");
            return;
        };
        if !meta.is_dir() {
            return;
        }

        let skill_md_meta = fs::symlink_metadata(canonical_child.join("SKILL.md"));
        if skill_md_meta.is_ok() {
            self.collect_skill_dir(
                agent_id,
                display_name,
                logical_child,
                &canonical_child,
                name,
                namespace,
            );
            return;
        }

        if tier == SkillSourceTier::Plugin {
            let nested_logical = logical_child.join("skills");
            let Some(nested_canonical) = self.validate_existing_path(&nested_logical, agent_id)
            else {
                return;
            };
            let Ok(nested_meta) = fs::metadata(&nested_canonical) else {
                return;
            };
            if !nested_meta.is_dir() {
                return;
            }
            let Ok(entries) = fs::read_dir(&nested_canonical) else {
                self.exclude(&nested_logical, agent_id, "unreadable");
                return;
            };
            let mut nested_children: Vec<String> = entries
                .filter_map(|entry| entry.ok().map(|e| e.file_name().to_string_lossy().to_string()))
                .collect();
            nested_children.sort();
            for child_name in nested_children {
                if child_name.starts_with('.') || SKIP_DIR_NAMES.contains(&child_name.as_str()) {
                    continue;
                }
                let child_logical = nested_logical.join(&child_name);
                let Some(child_canonical) =
                    self.validate_existing_path(&child_logical, agent_id)
                else {
                    continue;
                };
                let Ok(child_meta) = fs::metadata(&child_canonical) else {
                    continue;
                };
                if child_meta.is_dir()
                    && fs::symlink_metadata(child_canonical.join("SKILL.md")).is_ok()
                {
                    self.collect_skill_dir(
                        agent_id,
                        display_name,
                        &child_logical,
                        &child_canonical,
                        &child_name,
                        namespace,
                    );
                }
            }
        }
    }

    fn collect_skill_dir(
        &mut self,
        agent_id: &str,
        display_name: &str,
        logical_dir: &Path,
        canonical_dir: &Path,
        skill_name: &str,
        namespace: &str,
    ) {
        if !self.seen_skill_dirs.insert(canonical_dir.to_path_buf()) {
            return;
        }
        let archive_base = self.allocate_archive_path(format!(
            "agents/{}/skill/{}{}",
            agent_id,
            namespace,
            sanitize_component(skill_name)
        ));
        let mut collected: Vec<StagedInfo> = Vec::new();
        let mut visited_dirs: HashSet<PathBuf> = HashSet::new();
        visited_dirs.insert(canonical_dir.to_path_buf());
        self.walk_skill_files(
            agent_id,
            logical_dir,
            canonical_dir,
            &archive_base,
            "",
            0,
            &mut collected,
            &mut visited_dirs,
        );
        if collected.is_empty() {
            return;
        }
        let bytes: i64 = collected.iter().map(|c| c.bytes_len).sum();
        let estimated_tokens: i64 = collected.iter().map(|c| c.estimated_tokens).sum();
        let redacted = collected.iter().any(|c| c.redacted);
        self.push_asset(BackupAssetItem {
            id: asset_id("skill", agent_id, &archive_base),
            kind: "skill".to_string(),
            agent_id: agent_id.to_string(),
            display_name: display_name.to_string(),
            source_path: logical_dir.display().to_string(),
            archive_path: archive_base,
            bytes,
            estimated_tokens,
            redacted,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_skill_files(
        &mut self,
        agent_id: &str,
        logical_dir: &Path,
        canonical_dir: &Path,
        archive_base: &str,
        rel_prefix: &str,
        depth: usize,
        out: &mut Vec<StagedInfo>,
        visited_dirs: &mut HashSet<PathBuf>,
    ) {
        if depth > MAX_WALK_DEPTH {
            return;
        }
        let entries = match fs::read_dir(canonical_dir) {
            Ok(entries) => entries,
            Err(_) => {
                self.exclude(logical_dir, agent_id, "unreadable");
                return;
            }
        };
        let mut children: Vec<String> = entries
            .filter_map(|entry| entry.ok().map(|e| e.file_name().to_string_lossy().to_string()))
            .collect();
        children.sort();

        for name in children {
            if name == ".DS_Store" || SKIP_DIR_NAMES.contains(&name.as_str()) {
                continue;
            }
            let logical_child = logical_dir.join(&name);
            let Some(resolved) = self.validate_existing_path(&logical_child, agent_id) else {
                continue;
            };
            let Ok(meta) = fs::metadata(&resolved) else {
                self.exclude(&logical_child, agent_id, "unreadable");
                continue;
            };
            let rel = if rel_prefix.is_empty() {
                sanitize_component(&name)
            } else {
                format!("{}/{}", rel_prefix, sanitize_component(&name))
            };
            if meta.is_dir() {
                if !visited_dirs.insert(resolved.clone()) {
                    continue;
                }
                self.walk_skill_files(
                    agent_id,
                    &logical_child,
                    &resolved,
                    archive_base,
                    &rel,
                    depth + 1,
                    out,
                    visited_dirs,
                );
            } else if meta.is_file() {
                let archive = self.allocate_archive_path(format!("{}/{}", archive_base, rel));
                if let Some(info) =
                    self.stage_file(&logical_child, &resolved, archive, agent_id, "skill")
                {
                    out.push(info);
                }
            }
        }
    }

    fn finish(mut self, stamp: &str, generated_at: &str) -> BackupPlan {
        self.assets.sort_by(|a, b| a.archive_path.cmp(&b.archive_path));
        self.excluded.sort_by(|a, b| {
            a.source_path
                .cmp(&b.source_path)
                .then_with(|| a.agent_id.cmp(&b.agent_id))
                .then_with(|| a.reason.cmp(&b.reason))
        });
        self.files.sort_by(|a, b| a.archive_path.cmp(&b.archive_path));

        let target_dir = self.roots.target_dir.clone();
        let archive_name = next_archive_name_in_dir(&target_dir, stamp);
        let suggested_path = target_dir.join(&archive_name).display().to_string();
        let total_bytes: i64 = self.files.iter().map(|f| f.bytes.len() as i64).sum();
        let preview = BackupPreview {
            generated_at: generated_at.to_string(),
            archive_name,
            target_dir: target_dir.display().to_string(),
            suggested_path,
            agent_count: self.agent_ids.len() as i64,
            asset_count: self.assets.len() as i64,
            file_count: self.files.len() as i64,
            total_bytes,
            redacted_secret_count: self.total_redacted,
            assets: self.assets,
            excluded: self.excluded,
        };
        BackupPlan {
            preview,
            files: self.files,
            stamp: stamp.to_string(),
            target_dir,
        }
    }
}

fn looks_like_project_dir(dir: &Path) -> bool {
    const MARKERS: &[&str] = &[
        ".git",
        "AGENTS.md",
        "CLAUDE.md",
        "GEMINI.md",
        "GROK.md",
        ".mcp.json",
        ".claude",
        ".codex",
        ".grok",
        ".cursor",
        ".windsurf",
        ".agents",
        "package.json",
        "Cargo.toml",
        "pyproject.toml",
    ];
    MARKERS.iter().any(|marker| dir.join(marker).exists())
}

fn discover_project_dirs(scan_root: &Path, home: &Path) -> Vec<(String, PathBuf)> {
    if !scan_root.is_dir() {
        return Vec::new();
    }
    let root_canon = fs::canonicalize(scan_root).unwrap_or_else(|_| scan_root.to_path_buf());
    let home_canon = fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    if root_canon == home_canon {
        return Vec::new();
    }

    let mut projects = Vec::new();
    if looks_like_project_dir(scan_root) {
        let name = scan_root
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "project".to_string());
        projects.push((name, scan_root.to_path_buf()));
    }

    let Ok(entries) = fs::read_dir(scan_root) else {
        return projects;
    };
    let mut children: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_dir())
        .collect();
    children.sort();

    for child in children {
        if projects.len() >= MAX_PROJECTS {
            break;
        }
        let Some(name_os) = child.file_name() else {
            continue;
        };
        let name = name_os.to_string_lossy().to_string();
        if name.starts_with('.') || SKIP_PROJECT_DIRS.contains(&name.as_str()) {
            continue;
        }
        projects.push((name, child));
    }
    projects
}

fn build_plan_with_stamp(
    ctx: &ResolveContext,
    roots: &BackupRoots,
    stamp: &str,
    generated_at: &str,
) -> Result<BackupPlan, String> {
    let mut planner = Planner::new(ctx, roots);

    let detected_specs: Vec<&'static AgentSpec> = registry::all_agent_specs()
        .iter()
        .filter(|spec| registry::is_agent_detected(spec, ctx))
        .collect();

    for spec in &detected_specs {
        planner.collect_spec_global(spec);
    }

    let scan_norm = lexical_normalize(&roots.scan_root);
    let home_norm = lexical_normalize(&roots.home);
    if scan_norm != home_norm {
        let projects = discover_project_dirs(&roots.scan_root, &roots.home);
        for (project_name, project_dir) in projects {
            for spec in &detected_specs {
                planner.collect_spec_project(spec, &project_name, &project_dir);
            }
        }
    }

    Ok(planner.finish(stamp, generated_at))
}

struct CleanupDir(PathBuf);

impl Drop for CleanupDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn create_secure_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    for _ in 0..100 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!(
            "{}-{}-{}-{}",
            prefix,
            std::process::id(),
            nanos,
            seq
        ));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            match builder.create(&dir) {
                Ok(()) => return Ok(dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(format!("无法创建安全临时目录: {}", err)),
            }
        }
        #[cfg(not(unix))]
        {
            match fs::create_dir(&dir) {
                Ok(()) => return Ok(dir),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(format!("无法创建安全临时目录: {}", err)),
            }
        }
    }
    Err("无法创建唯一安全临时目录".to_string())
}

fn unique_temp_zip_path(target_dir: &Path, stamp: &str) -> PathBuf {
    loop {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = STAGE_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = target_dir.join(format!(
            ".agentsense-backup-{}-{}-{}-{}.zip.tmp",
            stamp,
            std::process::id(),
            nanos,
            seq
        ));
        if !candidate.exists() {
            return candidate;
        }
    }
}

fn build_readme_bilingual(plan: &BackupPlan) -> String {
    let p = &plan.preview;
    format!(
        "# AgentSense Backup / 本地安全备份包\n\n\
         - Created / 生成时间: {}\n\
         - Schema: {}\n\
         - App version: {}\n\
         - AI Agents covered: {}\n\
         - Assets: {} · Files: {}\n\
         - Redacted secrets: {}\n\
         - Excluded items: {}\n\n\
         ## 中文\n\
         - 本压缩包由 AgentSense 在本机离线生成，包含规则文件、技能与 MCP 配置副本。\n\
         - 所有命中的明文密钥已替换为 {}，原始文件未被修改。\n\
         - 解压后请将 agents/<agent_id>/... 内容按需复制回对应 AI Agent 的配置目录；manifest.json 记录了每个文件的 SHA-256 校验值与排除清单。\n\
         - 钥匙串密钥、.env、SSH/云凭据与隔离区不会进入备份包。\n\n\
         ## English\n\
         - Generated locally and offline by AgentSense with copies of instruction files, skills, and MCP configs.\n\
         - Any detected plaintext secret was replaced with {}; originals were never modified.\n\
         - Extract and copy agents/<agent_id>/... back into each AI Agent's config directory as needed. manifest.json lists SHA-256 checksums and excluded items.\n\
         - macOS Keychain keys, .env files, SSH/cloud credentials, and Quarantine are never included.\n",
        p.generated_at,
        MANIFEST_SCHEMA_VERSION,
        env!("CARGO_PKG_VERSION"),
        p.agent_count,
        p.asset_count,
        p.file_count,
        p.redacted_secret_count,
        p.excluded.len(),
        REDACTED_SECRET_PLACEHOLDER,
        REDACTED_SECRET_PLACEHOLDER,
    )
}

fn export_plan(plan: &BackupPlan) -> Result<BackupExportResult, String> {
    let _lock = EXPORT_LOCK
        .lock()
        .map_err(|_| "导出备份锁异常".to_string())?;
    let target_dir = plan.target_dir.clone();
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("无法创建备份目录 {}: {}", target_dir.display(), e))?;
    if !target_dir.is_dir() {
        return Err(format!("备份目标不是目录: {}", target_dir.display()));
    }

    let staging = create_secure_temp_dir("agentsense-backup-stage")?;
    let _cleanup = CleanupDir(staging.clone());

    for file in &plan.files {
        if file.archive_path.contains("..") || file.archive_path.starts_with('/') {
            return Err(format!("非法归档路径: {}", file.archive_path));
        }
        let out_path = staging.join(&file.archive_path);
        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("创建归档子目录失败: {}", e))?;
        }
        fs::write(&out_path, &file.bytes).map_err(|e| format!("写入归档文件失败: {}", e))?;
    }

    let manifest = BackupManifest {
        schema_version: MANIFEST_SCHEMA_VERSION.to_string(),
        created_at: plan.preview.generated_at.clone(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        agent_count: plan.preview.agent_count,
        asset_count: plan.preview.asset_count,
        file_count: plan.preview.file_count,
        redacted_secret_count: plan.preview.redacted_secret_count,
        files: plan
            .files
            .iter()
            .map(|f| ManifestFile {
                archive_path: f.archive_path.clone(),
                agent_id: f.agent_id.clone(),
                kind: f.kind.clone(),
                bytes: f.bytes.len() as i64,
                sha256: f.sha256.clone(),
                redacted: f.redacted,
            })
            .collect(),
        redacted_paths: plan
            .files
            .iter()
            .filter(|f| f.redacted)
            .map(|f| f.archive_path.clone())
            .collect(),
        excluded: plan.preview.excluded.clone(),
    };
    let manifest_json = serde_json::to_string_pretty(&manifest)
        .map_err(|e| format!("序列化备份清单失败: {}", e))?;
    fs::write(staging.join("manifest.json"), format!("{}\n", manifest_json))
        .map_err(|e| format!("写入备份清单失败: {}", e))?;
    fs::write(staging.join("README-BACKUP.md"), build_readme_bilingual(plan))
        .map_err(|e| format!("写入备份说明失败: {}", e))?;

    let temp_zip = unique_temp_zip_path(&target_dir, &plan.stamp);
    let output = Command::new("/usr/bin/ditto")
        .arg("-c")
        .arg("-k")
        .arg("--sequesterRsrc")
        .arg(&staging)
        .arg(&temp_zip)
        .output()
        .map_err(|e| format!("调用系统 ditto 打包失败: {}", e))?;
    if !output.status.success() {
        let _ = fs::remove_file(&temp_zip);
        return Err(format!(
            "系统 ditto 打包失败: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let zip_bytes = match fs::read(&temp_zip) {
        Ok(bytes) => bytes,
        Err(err) => {
            let _ = fs::remove_file(&temp_zip);
            return Err(format!("读取生成的备份包失败: {}", err));
        }
    };
    let final_name = next_archive_name_in_dir(&target_dir, &plan.stamp);
    let final_path = target_dir.join(&final_name);
    if let Err(err) = fs::rename(&temp_zip, &final_path) {
        let _ = fs::remove_file(&temp_zip);
        return Err(format!("原子落盘备份包失败: {}", err));
    }
    let _ = fs::remove_dir_all(&staging);

    Ok(BackupExportResult {
        archive_name: final_name,
        archive_path: final_path.display().to_string(),
        asset_count: plan.preview.asset_count,
        file_count: plan.preview.file_count,
        bytes: zip_bytes.len() as i64,
        sha256: sha256_hex(&zip_bytes),
        redacted_secret_count: plan.preview.redacted_secret_count,
        exported_at: Utc::now().to_rfc3339(),
    })
}

pub(crate) fn preview_backup_from_roots(
    ctx: &ResolveContext,
    roots: &BackupRoots,
) -> Result<BackupPreview, String> {
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let generated_at = Utc::now().to_rfc3339();
    let plan = build_plan_with_stamp(ctx, roots, &stamp, &generated_at)?;
    Ok(plan.preview)
}

pub(crate) fn export_backup_from_roots(
    ctx: &ResolveContext,
    roots: &BackupRoots,
) -> Result<BackupExportResult, String> {
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let generated_at = Utc::now().to_rfc3339();
    let plan = build_plan_with_stamp(ctx, roots, &stamp, &generated_at)?;
    export_plan(&plan)
}

pub fn preview_for_app_data(data_dir: &Path) -> Result<BackupPreview, String> {
    let ctx = ResolveContext::from_env();
    let home = ctx.home.clone();
    let scan_root = resolve_scan_root_for_backup(data_dir, &home);
    let target_dir = resolve_target_dir(&home, data_dir);
    let roots = BackupRoots {
        home,
        scan_root,
        data_dir: data_dir.to_path_buf(),
        target_dir,
    };
    preview_backup_from_roots(&ctx, &roots)
}

pub fn export_for_app_data(data_dir: &Path) -> Result<BackupExportResult, String> {
    let ctx = ResolveContext::from_env();
    let home = ctx.home.clone();
    let scan_root = resolve_scan_root_for_backup(data_dir, &home);
    let target_dir = resolve_target_dir(&home, data_dir);
    let roots = BackupRoots {
        home,
        scan_root,
        data_dir: data_dir.to_path_buf(),
        target_dir,
    };
    export_backup_from_roots(&ctx, &roots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let n = COUNTER.fetch_add(1, AtomicOrdering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "agentsense-backup-test-{}-{}-{}",
                std::process::id(),
                n,
                label
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp backup dir");
            Self { path }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn write_file(path: &Path, content: impl AsRef<[u8]>) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(path, content).expect("write fixture");
    }

    fn synth_secret(prefix_parts: &[&str], body_char: &str, body_len: usize) -> String {
        format!("{}{}", prefix_parts.concat(), body_char.repeat(body_len))
    }

    fn make_roots(base: &Path) -> (ResolveContext, BackupRoots) {
        let home = base.join("home");
        let data = base.join("data");
        let target = base.join("target");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&target).unwrap();
        let ctx = ResolveContext::new(home.clone());
        let roots = BackupRoots {
            home: home.clone(),
            scan_root: home,
            data_dir: data,
            target_dir: target,
        };
        (ctx, roots)
    }

    fn extract_zip(zip_path: &Path, dest: &Path) {
        fs::create_dir_all(dest).unwrap();
        let status = Command::new("/usr/bin/ditto")
            .arg("-x")
            .arg("-k")
            .arg(zip_path)
            .arg(dest)
            .status()
            .expect("run ditto extract");
        assert!(status.success(), "ditto extract failed");
    }

    fn collect_relative_files(root: &Path) -> Vec<(String, PathBuf)> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    let rel = path
                        .strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push((rel, path));
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    fn read_tree_texts(root: &Path) -> Vec<(String, String)> {
        collect_relative_files(root)
            .into_iter()
            .map(|(rel, path)| {
                let bytes = fs::read(&path).unwrap_or_default();
                (rel, String::from_utf8_lossy(&bytes).to_string())
            })
            .collect()
    }

    #[test]
    fn export_redacts_secrets_without_touching_original_files() {
        let guard = TempDirGuard::new("redaction_e2e");
        let (ctx, roots) = make_roots(guard.path());
        let home = &roots.home;

        let tok_openai = synth_secret(&["s", "k-"], "Q", 36);
        let tok_github = synth_secret(&["g", "hp_"], "R", 24);
        let tok_google = synth_secret(&["AI", "za"], "S", 30);

        let claude_md = home.join(".claude/CLAUDE.md");
        write_file(&claude_md, "# Claude Rules\nKeep answers short.\n");
        let skill_md = home.join(".claude/skills/demo-skill/SKILL.md");
        write_file(
            &skill_md,
            "---\nname: demo-skill\ndescription: Demo backup skill\n---\nBody.\n",
        );
        let skill_script = home.join(".claude/skills/demo-skill/scripts/env.sh");
        write_file(
            &skill_script,
            format!("#!/bin/sh\nexport GOOGLE_API_KEY={}\n", tok_google),
        );
        let run_script = home.join(".claude/skills/demo-skill/scripts/run.sh");
        write_file(&run_script, "#!/bin/sh\necho ready\n");
        write_file(&home.join(".claude/skills/demo-skill/.DS_Store"), "junk");
        write_file(&home.join(".claude/skills/demo-skill/.git/config"), "git");
        write_file(&home.join(".claude/skills/demo-skill/node_modules/x.js"), "mod");

        let mcp_json = home.join(".claude.json");
        let mcp_body = serde_json::json!({
            "mcpServers": {
                "legacy-helper": {
                    "command": "node",
                    "args": ["server.js"],
                    "env": {
                        "OPENAI_API_KEY": tok_openai,
                        "GITHUB_TOKEN": tok_github
                    }
                }
            }
        });
        write_file(&mcp_json, serde_json::to_string_pretty(&mcp_body).unwrap());

        let original_files = [&claude_md, &skill_md, &skill_script, &run_script, &mcp_json];
        let mut originals: HashMap<PathBuf, Vec<u8>> = HashMap::new();
        for path in original_files {
            originals.insert(path.clone(), fs::read(path).unwrap());
        }

        let preview = preview_backup_from_roots(&ctx, &roots).expect("preview succeeds");
        assert_eq!(preview.agent_count, 1);
        assert_eq!(preview.asset_count, 3);
        assert_eq!(preview.file_count, 5);
        assert_eq!(preview.redacted_secret_count, 3);
        assert!(preview.total_bytes > 0);
        assert!(preview.suggested_path.starts_with(&roots.target_dir.display().to_string()));
        assert!(preview.excluded.is_empty(), "excluded: {:?}", preview.excluded);
        assert!(preview.assets.iter().any(|a| a.kind == "instruction"));
        assert!(preview.assets.iter().any(|a| a.kind == "skill" && a.redacted));
        assert!(preview.assets.iter().any(|a| a.kind == "mcp_config" && a.redacted));
        let preview_json = serde_json::to_string(&preview).unwrap();
        for token in [&tok_openai, &tok_github, &tok_google] {
            assert!(!preview_json.contains(token));
        }

        let result = export_backup_from_roots(&ctx, &roots).expect("export succeeds");
        let archive_path = PathBuf::from(&result.archive_path);
        assert!(archive_path.is_file());
        assert!(result.archive_name.starts_with("AgentSense-Backup-"));
        assert!(result.archive_name.ends_with(".zip"));
        assert_eq!(result.asset_count, 3);
        assert_eq!(result.file_count, 5);
        assert_eq!(result.redacted_secret_count, 3);
        let zip_bytes = fs::read(&archive_path).unwrap();
        assert_eq!(result.bytes, zip_bytes.len() as i64);
        assert_eq!(result.sha256, sha256_hex(&zip_bytes));

        let extract_dir = guard.path().join("extracted");
        extract_zip(&archive_path, &extract_dir);
        let extracted = read_tree_texts(&extract_dir);
        assert!(extracted.iter().any(|(rel, _)| rel == "manifest.json"));
        assert!(extracted.iter().any(|(rel, _)| rel == "README-BACKUP.md"));
        for (_, text) in &extracted {
            for token in [&tok_openai, &tok_github, &tok_google] {
                assert!(!text.contains(token), "raw synthetic token leaked in ZIP");
            }
            assert!(
                crate::scanner::parsers::scan_text_for_secrets(text, "extracted").is_empty(),
                "extracted file still contains detectable secret"
            );
        }
        let extracted_mcp = extracted
            .iter()
            .find(|(rel, _)| rel.ends_with("mcp_config/.claude.json"))
            .expect("mcp config packed")
            .1
            .clone();
        assert_eq!(
            extracted_mcp.matches(REDACTED_SECRET_PLACEHOLDER).count(),
            2
        );
        let extracted_env = extracted
            .iter()
            .find(|(rel, _)| rel.ends_with("skill/demo-skill/scripts/env.sh"))
            .expect("skill script packed")
            .1
            .clone();
        assert_eq!(
            extracted_env.matches(REDACTED_SECRET_PLACEHOLDER).count(),
            1
        );
        assert!(extracted
            .iter()
            .all(|(rel, _)| !rel.contains(".DS_Store")
                && !rel.contains(".git/")
                && !rel.contains("node_modules/")));

        let manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(extract_dir.join("manifest.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(manifest["schema_version"], "0.3-backup-1");
        assert_eq!(manifest["agent_count"], 1);
        assert_eq!(manifest["asset_count"], 3);
        assert_eq!(manifest["file_count"], 5);
        assert_eq!(manifest["redacted_secret_count"], 3);
        let files = manifest["files"].as_array().unwrap();
        assert_eq!(files.len(), 5);
        let mut manifest_bytes = 0i64;
        for item in files {
            let archive_rel = item["archive_path"].as_str().unwrap();
            let file_path = extract_dir.join(archive_rel);
            let bytes = fs::read(&file_path).expect("manifest file exists");
            assert_eq!(item["bytes"], bytes.len() as i64);
            assert_eq!(item["sha256"], sha256_hex(&bytes));
            manifest_bytes += bytes.len() as i64;
        }
        assert_eq!(manifest_bytes, preview.total_bytes);

        for (path, expected) in originals {
            assert_eq!(
                fs::read(&path).unwrap(),
                expected,
                "original source file must remain untouched: {}",
                path.display()
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn broken_and_outside_allowlist_symlinks_are_excluded() {
        use std::os::unix::fs::symlink;

        let guard = TempDirGuard::new("symlinks");
        let (ctx, roots) = make_roots(guard.path());
        let home = &roots.home;
        let outside = guard.path().join("outside");
        write_file(&outside.join("leak.txt"), "outside-marker-content");
        write_file(&outside.join("SKILL.md"), "outside skill body");

        write_file(
            &home.join(".claude/skills/demo/SKILL.md"),
            "---\nname: demo\n---\nDemo.\n",
        );
        let demo = home.join(".claude/skills/demo");
        symlink(outside.join("leak.txt"), demo.join("outside-file.txt")).unwrap();
        symlink(&outside, demo.join("outside-dir")).unwrap();
        symlink(guard.path().join("missing-target"), demo.join("broken-file.md")).unwrap();
        symlink(
            guard.path().join("missing-skill-target"),
            home.join(".claude/skills/broken-skill"),
        )
        .unwrap();
        symlink(&outside, home.join(".claude/skills/escape-skill")).unwrap();

        let preview = preview_backup_from_roots(&ctx, &roots).expect("preview succeeds");
        let has_excluded = |path: &Path, reason: &str| {
            let path_str = path.display().to_string();
            preview
                .excluded
                .iter()
                .any(|e| e.source_path == path_str && e.reason == reason)
        };
        assert!(has_excluded(&demo.join("broken-file.md"), "broken_symlink"));
        assert!(has_excluded(
            &home.join(".claude/skills/broken-skill"),
            "broken_symlink"
        ));
        assert!(has_excluded(&demo.join("outside-file.txt"), "outside_allowlist"));
        assert!(has_excluded(&demo.join("outside-dir"), "outside_allowlist"));
        assert!(has_excluded(
            &home.join(".claude/skills/escape-skill"),
            "outside_allowlist"
        ));

        let result = export_backup_from_roots(&ctx, &roots).expect("export succeeds");
        let extract_dir = guard.path().join("extracted");
        extract_zip(Path::new(&result.archive_path), &extract_dir);
        let texts = read_tree_texts(&extract_dir);
        assert!(texts
            .iter()
            .all(|(_, text)| !text.contains("outside-marker-content")));
        assert!(texts
            .iter()
            .all(|(rel, _)| !rel.contains("outside-file") && !rel.contains("escape-skill")));
    }

    #[cfg(unix)]
    #[test]
    fn dotenv_and_agentsense_are_never_packed() {
        use std::os::unix::fs::symlink;

        let guard = TempDirGuard::new("forbidden");
        let (ctx, roots) = make_roots(guard.path());
        let home = &roots.home;
        let tok = synth_secret(&["s", "k-"], "V", 32);

        let skill = home.join(".claude/skills/demo");
        write_file(
            &skill.join("SKILL.md"),
            "---\nname: demo\n---\nSafe body.\n",
        );
        write_file(
            &skill.join(".env"),
            format!("OPENAI_API_KEY={}\n", tok),
        );
        write_file(
            &skill.join(".env.local"),
            format!("OPENAI_API_KEY={}\n", tok),
        );
        let internal = home.join(".agentsense/quarantine/q1/internal.txt");
        write_file(&internal, "agentsense-internal-marker");
        symlink(home.join(".agentsense/quarantine"), skill.join("agentsense-link")).unwrap();

        let preview = preview_backup_from_roots(&ctx, &roots).expect("preview succeeds");
        assert!(preview.excluded.iter().any(|e| {
            e.source_path == skill.join(".env").display().to_string()
                && e.reason == "secret_risk"
        }));
        assert!(preview.excluded.iter().any(|e| {
            e.source_path == skill.join(".env.local").display().to_string()
                && e.reason == "secret_risk"
        }));
        assert!(preview.excluded.iter().any(|e| {
            e.source_path == skill.join("agentsense-link").display().to_string()
                && e.reason == "secret_risk"
        }));
        assert_eq!(preview.file_count, 1);
        assert!(preview
            .assets
            .iter()
            .all(|a| !a.archive_path.contains(".env") && !a.archive_path.contains("agentsense")));

        let result = export_backup_from_roots(&ctx, &roots).expect("export succeeds");
        let extract_dir = guard.path().join("extracted");
        extract_zip(Path::new(&result.archive_path), &extract_dir);
        let texts = read_tree_texts(&extract_dir);
        for (_, text) in &texts {
            assert!(!text.contains(&tok));
            assert!(!text.contains("agentsense-internal-marker"));
        }
        let manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(extract_dir.join("manifest.json")).unwrap(),
        )
        .unwrap();
        for item in manifest["files"].as_array().unwrap() {
            let archive_rel = item["archive_path"].as_str().unwrap();
            assert!(!archive_rel.contains(".env"));
            assert!(!archive_rel.contains("agentsense"));
        }
    }

    #[test]
    fn manifest_layout_and_physical_file_dedup_hold() {
        let guard = TempDirGuard::new("manifest_dedup");
        let (ctx, roots) = make_roots(guard.path());
        let home = &roots.home;

        write_file(&home.join(".gemini/antigravity/marker"), "ok");
        write_file(&home.join(".gemini/settings.json"), "{\"mcpServers\":{}}");
        write_file(&home.join(".gemini/GEMINI.md"), "# Shared Gemini Rules\n");
        write_file(
            &home.join(".gemini/config/skills/anti-skill/SKILL.md"),
            "---\nname: anti-skill\n---\nAnti.\n",
        );
        write_file(
            &home.join(".gemini/skills/gem-skill/SKILL.md"),
            "---\nname: gem-skill\n---\nGem.\n",
        );

        let preview = preview_backup_from_roots(&ctx, &roots).expect("preview succeeds");
        assert!(
            preview.agent_count >= 2,
            "antigravity and gemini_cli both detected"
        );
        let gemini_instructions: Vec<_> = preview
            .assets
            .iter()
            .filter(|a| a.source_path.ends_with(".gemini/GEMINI.md"))
            .collect();
        assert_eq!(
            gemini_instructions.len(),
            1,
            "same physical instruction file must not pack twice"
        );
        let gemini_settings: Vec<_> = preview
            .assets
            .iter()
            .filter(|a| a.source_path.ends_with(".gemini/settings.json"))
            .collect();
        assert_eq!(gemini_settings.len(), 1);

        let result = export_backup_from_roots(&ctx, &roots).expect("export succeeds");
        assert_eq!(result.asset_count, preview.asset_count);
        assert_eq!(result.file_count, preview.file_count);
        assert_eq!(result.redacted_secret_count, 0);

        let extract_dir = guard.path().join("extracted");
        extract_zip(Path::new(&result.archive_path), &extract_dir);
        let files = collect_relative_files(&extract_dir);
        let mut archive_paths: HashSet<String> = HashSet::new();
        for (rel, _) in &files {
            assert!(archive_paths.insert(rel.clone()), "duplicate zip path: {}", rel);
            if rel != "manifest.json" && rel != "README-BACKUP.md" {
                assert!(
                    rel.starts_with("agents/"),
                    "asset must live under agents/: {}",
                    rel
                );
                let parts: Vec<&str> = rel.split('/').collect();
                assert!(parts.len() >= 4, "expected agents/<id>/<kind>/..., got {}", rel);
                assert!(
                    matches!(parts[2], "instruction" | "skill" | "mcp_config"),
                    "unexpected kind in {}",
                    rel
                );
            }
        }

        let manifest_raw = fs::read_to_string(extract_dir.join("manifest.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&manifest_raw).unwrap();
        assert_eq!(manifest["schema_version"], "0.3-backup-1");
        assert!(manifest["created_at"].as_str().is_some());
        assert!(manifest["app_version"].as_str().is_some());
        assert_eq!(manifest["asset_count"], preview.asset_count);
        assert_eq!(manifest["file_count"], preview.file_count);
        assert_eq!(manifest["redacted_secret_count"], 0);
        assert!(manifest["excluded"].is_array());
        let manifest_files = manifest["files"].as_array().unwrap();
        assert_eq!(manifest_files.len() as i64, preview.file_count);
        let mut total_bytes = 0i64;
        let mut seen_manifest_paths = HashSet::new();
        for item in manifest_files {
            let archive_rel = item["archive_path"].as_str().unwrap();
            assert!(seen_manifest_paths.insert(archive_rel.to_string()));
            assert!(item["agent_id"].is_string());
            assert!(item["kind"].is_string());
            assert!(item["redacted"].is_boolean());
            let bytes = fs::read(extract_dir.join(archive_rel)).unwrap();
            assert_eq!(item["bytes"], bytes.len() as i64);
            assert_eq!(item["sha256"], sha256_hex(&bytes));
            total_bytes += bytes.len() as i64;
        }
        assert_eq!(total_bytes, preview.total_bytes);
        let readme = fs::read_to_string(extract_dir.join("README-BACKUP.md")).unwrap();
        assert!(readme.contains("AI Agent"));
        assert!(readme.contains("manifest.json"));
    }

    #[test]
    fn collision_safe_zip_naming_appends_numeric_suffix() {
        let guard = TempDirGuard::new("collision");
        let dir = guard.path().join("downloads");
        fs::create_dir_all(&dir).unwrap();
        let stamp = "20261220-120000";

        assert_eq!(
            next_archive_name_in_dir(&dir, stamp),
            "AgentSense-Backup-20261220-120000.zip"
        );
        write_file(&dir.join("AgentSense-Backup-20261220-120000.zip"), "existing");
        assert_eq!(
            next_archive_name_in_dir(&dir, stamp),
            "AgentSense-Backup-20261220-120000-2.zip"
        );
        write_file(
            &dir.join("AgentSense-Backup-20261220-120000-2.zip"),
            "existing",
        );
        assert_eq!(
            next_archive_name_in_dir(&dir, stamp),
            "AgentSense-Backup-20261220-120000-3.zip"
        );

        let (ctx, roots) = make_roots(guard.path());
        write_file(&roots.home.join(".claude/CLAUDE.md"), "# Rules\n");
        let plan1 =
            build_plan_with_stamp(&ctx, &roots, stamp, "2026-12-20T12:00:00+08:00").unwrap();
        let r1 = export_plan(&plan1).expect("first export");
        assert_eq!(r1.archive_name, "AgentSense-Backup-20261220-120000.zip");
        let plan2 =
            build_plan_with_stamp(&ctx, &roots, stamp, "2026-12-20T12:00:00+08:00").unwrap();
        let r2 = export_plan(&plan2).expect("second export");
        assert_eq!(r2.archive_name, "AgentSense-Backup-20261220-120000-2.zip");
        assert_ne!(r1.archive_path, r2.archive_path);
        assert!(Path::new(&r1.archive_path).is_file());
        assert!(Path::new(&r2.archive_path).is_file());
    }

    #[test]
    fn oversized_and_unreadable_files_are_excluded() {
        let guard = TempDirGuard::new("limits");
        let (ctx, roots) = make_roots(guard.path());
        let home = &roots.home;
        let skill = home.join(".claude/skills/demo");
        write_file(
            &skill.join("SKILL.md"),
            "---\nname: demo\n---\nSmall body.\n",
        );
        let big = skill.join("big.bin");
        write_file(&big, vec![b'x'; (MAX_FILE_BYTES as usize) + 1]);
        let unreadable = skill.join("unreadable.txt");
        write_file(&unreadable, "temporarily unreadable");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).unwrap();
        }

        let preview = preview_backup_from_roots(&ctx, &roots).expect("preview succeeds");
        assert!(preview.excluded.iter().any(|e| {
            e.source_path == big.display().to_string() && e.reason == "unreadable"
        }));
        #[cfg(unix)]
        if fs::read(&unreadable).is_err() {
            assert!(preview.excluded.iter().any(|e| {
                e.source_path == unreadable.display().to_string() && e.reason == "unreadable"
            }));
            assert_eq!(preview.file_count, 1);
        }
        assert_eq!(preview.asset_count, 1);
        assert!(preview.total_bytes < MAX_FILE_BYTES as i64);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644));
        }
    }

    #[test]
    fn project_scan_root_assets_and_allowlisted_symlink_are_handled() {
        let guard = TempDirGuard::new("project_root");
        let home = guard.path().join("home");
        let projects = guard.path().join("projects");
        let data = guard.path().join("data");
        let target = guard.path().join("target");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&target).unwrap();
        let project = projects.join("demo-app");
        write_file(&home.join(".claude/CLAUDE.md"), "# Global Rules\n");
        write_file(&project.join("CLAUDE.md"), "# Project Rules\n");
        write_file(
            &project.join(".claude/skills/proj-helper/SKILL.md"),
            "---\nname: proj-helper\n---\nProject skill.\n",
        );
        let scan_note = project.join("notes/snippet.md");
        write_file(&scan_note, "# Shared note inside scan root\n");

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let home_skill = home.join(".claude/skills/scan-link");
            write_file(
                &home_skill.join("SKILL.md"),
                "---\nname: scan-link\n---\nLinks allowed file.\n",
            );
            symlink(&scan_note, home_skill.join("from-scan.md")).unwrap();
        }

        let ctx = ResolveContext::new(home.clone());
        let roots = BackupRoots {
            home,
            scan_root: projects,
            data_dir: data,
            target_dir: target,
        };
        let plan =
            build_plan_with_stamp(&ctx, &roots, "20261220-120000", "2026-12-20T12:00:00+08:00")
                .expect("plan succeeds");
        let preview = plan.preview.clone();
        assert!(preview
            .assets
            .iter()
            .any(|a| a.archive_path.contains("instruction/projects/demo-app/CLAUDE.md")));
        assert!(preview
            .assets
            .iter()
            .any(|a| a.archive_path.contains("skill/projects/demo-app/proj-helper")));
        #[cfg(unix)]
        {
            assert!(plan
                .files
                .iter()
                .any(|f| f.archive_path.ends_with("skill/scan-link/from-scan.md")));
            assert!(!preview
                .excluded
                .iter()
                .any(|e| e.source_path.ends_with("from-scan.md")));
        }
    }
}
