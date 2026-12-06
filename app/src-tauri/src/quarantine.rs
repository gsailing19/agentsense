// Phase 3 Step 3.3: reversible quarantine vault (~/.agentsense/quarantine/)
// with symlink-safe moves, atomic manifest persistence, and strict containment guards.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use serde::{Deserialize, Serialize};

use crate::contract_generated::{QuarantineRecord, QuarantineRequest};
use crate::scanner::parsers::sha256_short_hex;

const MANIFEST_FILENAME: &str = "manifest.json";
const MANIFEST_SCHEMA_VERSION: &str = "2.0";
static BATCH_SEQ: AtomicU64 = AtomicU64::new(1);

const FORBIDDEN_SYSTEM_ROOTS: &[&str] = &[
    "/",
    "/System",
    "/Library",
    "/Applications",
    "/Users",
    "/usr",
    "/bin",
    "/sbin",
    "/etc",
    "/var",
    "/opt",
    "/Volumes",
    "/private",
    "/tmp",
];

const FORBIDDEN_HOME_CHILDREN: &[&str] = &[
    ".agentsense",
    ".claude",
    ".codex",
    ".gemini",
    ".grok",
    ".cursor",
    ".agents",
    ".dsh",
    ".codeium",
    ".config",
    "Desktop",
    "Documents",
    "Downloads",
    "Library",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
struct QuarantineManifest {
    schema_version: String,
    records: Vec<QuarantineRecord>,
}

impl Default for QuarantineManifest {
    fn default() -> Self {
        Self {
            schema_version: MANIFEST_SCHEMA_VERSION.to_string(),
            records: Vec::new(),
        }
    }
}

pub fn resolve_home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn default_quarantine_root() -> PathBuf {
    resolve_home_dir().join(".agentsense").join("quarantine")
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

fn normalize_lexical(path: &Path) -> Result<PathBuf, String> {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::ParentDir => {
                return Err(format!("安全拦截：路径不允许包含上跳目录 '..'：{}", path.display()));
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    Ok(out)
}

fn sanitize_basename(path: &Path, fallback_idx: usize) -> String {
    let raw = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("item-{}", fallback_idx));
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        format!("item-{}", fallback_idx)
    } else {
        trimmed.to_string()
    }
}

fn validate_source_path(
    raw: &str,
    quarantine_root: &Path,
    home: &Path,
) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("隔离路径不能为空".to_string());
    }

    let expanded = expand_tilde_with_home(trimmed, home);
    if !expanded.is_absolute() {
        return Err(format!("安全拦截：仅允许绝对路径：{}", trimmed));
    }

    let normalized = normalize_lexical(&expanded)?;
    let norm_str = normalized.to_string_lossy();

    for forbidden in FORBIDDEN_SYSTEM_ROOTS {
        if norm_str == *forbidden {
            return Err(format!("安全拦截：禁止隔离系统关键目录 {}", norm_str));
        }
    }

    let norm_home = normalize_lexical(home)?;
    if normalized == norm_home {
        return Err("安全拦截：禁止隔离用户主目录".to_string());
    }

    // Reject direct children of /Users (other user home directories)
    if normalized.parent() == Some(Path::new("/Users")) {
        return Err(format!("安全拦截：禁止隔离用户主目录 {}", norm_str));
    }

    // Reject top-level Agent home dirs directly (allow entries inside them)
    for child in FORBIDDEN_HOME_CHILDREN {
        if normalized == norm_home.join(child) {
            return Err(format!(
                "安全拦截：禁止直接隔离顶层配置目录 {}，请仅隔离其中的具体技能或文件",
                norm_str
            ));
        }
    }

    let norm_qroot = normalize_lexical(quarantine_root)?;
    if normalized == norm_qroot || normalized.starts_with(&norm_qroot) {
        return Err("目标路径已在安全隔离区内，无需重复隔离".to_string());
    }

    // Use symlink_metadata so broken symlinks are still recognized and safely movable
    fs::symlink_metadata(&normalized)
        .map_err(|_| format!("找不到要隔离的目标路径：{}", normalized.display()))?;

    Ok(normalized)
}

fn ensure_strictly_inside_quarantine(target: &Path, quarantine_root: &Path) -> Result<(), String> {
    let norm_target = normalize_lexical(target)?;
    let canon_root = fs::canonicalize(quarantine_root)
        .map_err(|e| format!("无法解析隔离区根目录: {}", e))?;

    let parent = norm_target
        .parent()
        .ok_or_else(|| "非法隔离区路径：缺少父目录".to_string())?;
    let canon_parent =
        fs::canonicalize(parent).map_err(|e| format!("无法解析隔离区父目录: {}", e))?;

    if !canon_parent.starts_with(&canon_root) || canon_parent == canon_root {
        return Err(format!(
            "安全拦截：路径不在隔离区批次目录内，拒绝操作：{}",
            target.display()
        ));
    }

    if norm_target.file_name().is_none() {
        return Err("非法隔离区目标文件名".to_string());
    }

    Ok(())
}

fn copy_entry_preserve_symlinks(src: &Path, dst: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        let link_target = fs::read_link(src)?;
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&link_target, dst)?;
        }
        #[cfg(not(unix))]
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "symlink copy unsupported on non-unix",
            ));
        }
        Ok(())
    } else if ft.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let child_src = entry.path();
            let child_dst = dst.join(entry.file_name());
            copy_entry_preserve_symlinks(&child_src, &child_dst)?;
        }
        Ok(())
    } else {
        fs::copy(src, dst)?;
        Ok(())
    }
}

fn remove_entry_preserve_symlinks(path: &Path) -> std::io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn is_cross_device_err(err: &std::io::Error) -> bool {
    matches!(err.raw_os_error(), Some(18))
}

fn move_path_preserve_symlink(src: &Path, dst: &Path) -> Result<(), String> {
    if fs::symlink_metadata(dst).is_ok() {
        return Err(format!("目标路径已存在，拒绝覆盖：{}", dst.display()));
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("创建目标父目录 {} 失败: {}", parent.display(), e))?;
    }

    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(err) if is_cross_device_err(&err) => {
            copy_entry_preserve_symlinks(src, dst)
                .map_err(|e| format!("跨卷复制 {} 到 {} 失败: {}", src.display(), dst.display(), e))?;
            if let Err(e) = remove_entry_preserve_symlinks(src) {
                let _ = remove_entry_preserve_symlinks(dst);
                return Err(format!("清理跨卷源路径 {} 失败: {}", src.display(), e));
            }
            Ok(())
        }
        Err(err) => Err(format!(
            "移动 {} 到 {} 失败: {}",
            src.display(),
            dst.display(),
            err
        )),
    }
}

fn load_manifest(quarantine_root: &Path) -> Result<QuarantineManifest, String> {
    let manifest_path = quarantine_root.join(MANIFEST_FILENAME);
    if !manifest_path.exists() {
        return Ok(QuarantineManifest::default());
    }
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("读取隔离区清单失败: {}", e))?;
    serde_json::from_str(&raw).map_err(|e| format!("解析隔离区清单失败: {}", e))
}

fn save_manifest_atomic(
    quarantine_root: &Path,
    manifest: &QuarantineManifest,
) -> Result<(), String> {
    fs::create_dir_all(quarantine_root)
        .map_err(|e| format!("创建隔离区目录失败: {}", e))?;
    let manifest_path = quarantine_root.join(MANIFEST_FILENAME);
    let tmp_path = quarantine_root.join(format!("{}.tmp", MANIFEST_FILENAME));
    let serialized = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("序列化隔离区清单失败: {}", e))?;
    fs::write(&tmp_path, serialized).map_err(|e| format!("写入隔离区临时清单失败: {}", e))?;
    fs::rename(&tmp_path, &manifest_path).map_err(|e| format!("落盘隔离区清单失败: {}", e))?;
    Ok(())
}

pub fn list_quarantine_in(quarantine_root: &Path) -> Result<Vec<QuarantineRecord>, String> {
    let mut manifest = load_manifest(quarantine_root)?;
    manifest
        .records
        .sort_by(|a, b| b.quarantined_at.cmp(&a.quarantined_at).then_with(|| b.id.cmp(&a.id)));
    Ok(manifest.records)
}

pub fn quarantine_item_in(
    quarantine_root: &Path,
    home: &Path,
    req: QuarantineRequest,
) -> Result<QuarantineRecord, String> {
    if req.source_paths.is_empty() {
        return Err("请至少提供 1 个需要隔离的目标路径".to_string());
    }

    // Deduplicate and pre-validate every path before touching filesystem
    let mut seen = HashSet::new();
    let mut validated: Vec<PathBuf> = Vec::new();
    for raw in &req.source_paths {
        let p = validate_source_path(raw, quarantine_root, home)?;
        if seen.insert(p.clone()) {
            validated.push(p);
        }
    }

    fs::create_dir_all(quarantine_root)
        .map_err(|e| format!("创建安全隔离区根目录失败: {}", e))?;

    let now = Utc::now();
    let seq = BATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut hash_seed = format!(
        "{}:{}:{}",
        now.timestamp_nanos_opt().unwrap_or(0),
        seq,
        req.display_name
    );
    for p in &validated {
        hash_seed.push('|');
        hash_seed.push_str(&p.to_string_lossy());
    }
    let id = format!(
        "q-{}-{}",
        now.format("%Y%m%d%H%M%S"),
        sha256_short_hex(hash_seed.as_bytes())
    );
    let batch_dir = quarantine_root.join(&id);
    fs::create_dir_all(&batch_dir).map_err(|e| format!("创建隔离批次目录失败: {}", e))?;

    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (idx, src) in validated.iter().enumerate() {
        let base = sanitize_basename(src, idx);
        let dst = batch_dir.join(format!("{:02}-{}", idx, base));
        if let Err(err) = move_path_preserve_symlink(src, &dst) {
            // Roll back all already-moved items in reverse order
            for (orig, qdst) in moved.iter().rev() {
                let _ = move_path_preserve_symlink(qdst, orig);
            }
            let _ = fs::remove_dir_all(&batch_dir);
            return Err(err);
        }
        moved.push((src.clone(), dst));
    }

    let record = QuarantineRecord {
        id,
        prescription_id: req.prescription_id,
        display_name: if req.display_name.trim().is_empty() {
            "已隔离项".to_string()
        } else {
            req.display_name.trim().to_string()
        },
        agent_name: if req.agent_name.trim().is_empty() {
            "本机环境".to_string()
        } else {
            req.agent_name.trim().to_string()
        },
        original_paths: moved
            .iter()
            .map(|(o, _)| o.display().to_string())
            .collect(),
        quarantined_paths: moved
            .iter()
            .map(|(_, q)| q.display().to_string())
            .collect(),
        skill_ids: req.skill_ids,
        saved_tokens: req.saved_tokens.max(0),
        quarantined_at: now.to_rfc3339(),
    };

    let mut manifest = load_manifest(quarantine_root)?;
    manifest.records.insert(0, record.clone());
    if let Err(err) = save_manifest_atomic(quarantine_root, &manifest) {
        for (orig, qdst) in moved.iter().rev() {
            let _ = move_path_preserve_symlink(qdst, orig);
        }
        let _ = fs::remove_dir_all(&batch_dir);
        return Err(err);
    }

    Ok(record)
}

pub fn restore_quarantine_item_in(
    quarantine_root: &Path,
    quarantine_id: &str,
) -> Result<QuarantineRecord, String> {
    let mut manifest = load_manifest(quarantine_root)?;
    let idx = manifest
        .records
        .iter()
        .position(|r| r.id == quarantine_id)
        .ok_or_else(|| format!("隔离区中找不到记录：{}", quarantine_id))?;
    let record = manifest.records[idx].clone();

    if record.original_paths.is_empty()
        || record.original_paths.len() != record.quarantined_paths.len()
    {
        return Err("隔离记录路径映射不完整，已拒绝自动还原".to_string());
    }

    let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(record.original_paths.len());
    for (orig_s, q_s) in record
        .original_paths
        .iter()
        .zip(record.quarantined_paths.iter())
    {
        let qpath = PathBuf::from(q_s);
        let orig = normalize_lexical(Path::new(orig_s))?;
        ensure_strictly_inside_quarantine(&qpath, quarantine_root)?;
        fs::symlink_metadata(&qpath)
            .map_err(|_| format!("隔离文件已丢失，无法还原：{}", qpath.display()))?;
        if fs::symlink_metadata(&orig).is_ok() {
            return Err(format!(
                "原位置已存在同名文件或目录，为防覆盖已取消还原：{}",
                orig.display()
            ));
        }
        pairs.push((qpath, orig));
    }

    let mut restored: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (qpath, orig) in &pairs {
        if let Err(err) = move_path_preserve_symlink(qpath, orig) {
            for (q_back, orig_back) in restored.iter().rev() {
                let _ = move_path_preserve_symlink(orig_back, q_back);
            }
            return Err(err);
        }
        restored.push((qpath.clone(), orig.clone()));
    }

    // Best-effort cleanup of the now-empty batch directory
    let batch_dir = quarantine_root.join(&record.id);
    if batch_dir.is_dir() {
        let _ = fs::remove_dir(&batch_dir);
    }

    manifest.records.remove(idx);
    save_manifest_atomic(quarantine_root, &manifest)?;
    Ok(record)
}

pub fn purge_quarantine_item_in(
    quarantine_root: &Path,
    quarantine_id: &str,
) -> Result<(), String> {
    let mut manifest = load_manifest(quarantine_root)?;
    let idx = manifest
        .records
        .iter()
        .position(|r| r.id == quarantine_id)
        .ok_or_else(|| format!("隔离区中找不到记录：{}", quarantine_id))?;
    let record = manifest.records[idx].clone();

    // Validate all quarantined paths are strictly inside quarantine_root BEFORE deleting anything
    let mut validated_qpaths: Vec<PathBuf> = Vec::new();
    for q_s in &record.quarantined_paths {
        let qpath = PathBuf::from(q_s);
        ensure_strictly_inside_quarantine(&qpath, quarantine_root)?;
        validated_qpaths.push(qpath);
    }

    for qpath in &validated_qpaths {
        if fs::symlink_metadata(qpath).is_ok() {
            remove_entry_preserve_symlinks(qpath)
                .map_err(|e| format!("清理隔离文件 {} 失败: {}", qpath.display(), e))?;
        }
    }

    // Clean up batch dir strictly inside quarantine_root
    let batch_dir = quarantine_root.join(&record.id);
    if batch_dir.is_dir() {
        if let (Ok(canon_root), Ok(canon_batch)) = (
            fs::canonicalize(quarantine_root),
            fs::canonicalize(&batch_dir),
        ) {
            if canon_batch.starts_with(&canon_root) && canon_batch != canon_root {
                let _ = fs::remove_dir_all(&canon_batch);
            }
        }
    }

    manifest.records.remove(idx);
    save_manifest_atomic(quarantine_root, &manifest)?;
    Ok(())
}

#[cfg(test)]
#[path = "quarantine_tests.rs"]
mod quarantine_tests;
