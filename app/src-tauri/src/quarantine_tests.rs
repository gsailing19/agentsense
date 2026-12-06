//! Isolated unit tests for the reversible quarantine vault.
//!
//! Every test gets its own unique sandbox under `std::env::temp_dir()` and the
//! RAII guard removes it on drop. The real `$HOME` / `~/.agentsense` is never
//! read or written: callers pass explicit `home` and `quarantine_root` paths.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use super::*;

static SANDBOX_SEQ: AtomicU64 = AtomicU64::new(0);

/// Unique temporary sandbox with deterministic cleanup.
struct TestSandbox {
    root: PathBuf,
}

impl TestSandbox {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SANDBOX_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "agentsense-quarantine-test-{}-{}-{}-{}",
            std::process::id(),
            seq,
            nanos,
            label
        ));
        fs::create_dir_all(root.join("home")).expect("create sandbox home");
        Self { root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn quarantine_root(&self) -> PathBuf {
        self.root.join("quarantine")
    }
}

impl Drop for TestSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write_file(path: &Path, content: &str) -> PathBuf {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create fixture parent dir");
    }
    fs::write(path, content).expect("write fixture file");
    path.to_path_buf()
}

fn assert_file_content(path: &Path, expected: &str) {
    let actual = fs::read_to_string(path).unwrap_or_else(|e| {
        panic!("expected readable file {}: {}", path.display(), e);
    });
    assert_eq!(actual, expected, "unexpected content at {}", path.display());
}

fn quarantine_request(paths: &[PathBuf]) -> QuarantineRequest {
    QuarantineRequest {
        prescription_id: Some("rx-test".to_string()),
        display_name: "测试隔离项".to_string(),
        agent_name: "测试 Agent".to_string(),
        source_paths: paths
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
        skill_ids: vec!["skill-test".to_string()],
        saved_tokens: 321,
    }
}

fn assert_rejected(
    sandbox: &TestSandbox,
    path: &str,
    context: &str,
) {
    let result = quarantine_item_in(
        &sandbox.quarantine_root(),
        &sandbox.home(),
        QuarantineRequest {
            prescription_id: None,
            display_name: "非法路径".to_string(),
            agent_name: "测试".to_string(),
            source_paths: vec![path.to_string()],
            skill_ids: vec![],
            saved_tokens: 0,
        },
    );
    assert!(
        result.is_err(),
        "expected rejection for {} ({}) but got {:?}",
        path,
        context,
        result.map(|r| r.id)
    );
}

#[test]
fn list_empty_when_manifest_missing() {
    let sandbox = TestSandbox::new("empty-list");
    let listed = list_quarantine_in(&sandbox.quarantine_root()).expect("empty list must succeed");
    assert!(listed.is_empty(), "missing manifest must yield no records");
    assert!(
        !sandbox.quarantine_root().join("manifest.json").exists(),
        "listing must not create a manifest as a side effect"
    );
}

#[test]
fn quarantine_and_restore_single_file_roundtrip() {
    let sandbox = TestSandbox::new("single-file");
    let home = sandbox.home();
    let qroot = sandbox.quarantine_root();
    let original = write_file(
        &home.join(".claude/skills/secret-skill/SKILL.md"),
        "single-file-payload",
    );

    let record = quarantine_item_in(&qroot, &home, quarantine_request(&[original.clone()]))
        .expect("quarantine single file");
    assert_eq!(
        record.original_paths,
        vec![original.to_string_lossy().to_string()]
    );
    assert_eq!(record.quarantined_paths.len(), 1);
    let quarantined = PathBuf::from(&record.quarantined_paths[0]);

    assert!(!original.exists(), "original file must be moved away");
    assert_file_content(&quarantined, "single-file-payload");

    let listed = list_quarantine_in(&qroot).expect("list after quarantine");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, record.id);

    let restored = restore_quarantine_item_in(&qroot, &record.id).expect("restore file");
    assert_eq!(restored.id, record.id);
    assert_file_content(&original, "single-file-payload");
    assert!(
        fs::symlink_metadata(&quarantined).is_err(),
        "quarantined copy must be gone after restore"
    );
    assert!(
        list_quarantine_in(&qroot)
            .expect("list after restore")
            .is_empty(),
        "manifest entry must be removed after restore"
    );
    assert!(
        !qroot.join(&record.id).exists(),
        "empty batch directory must be cleaned up"
    );
}

#[test]
fn quarantine_and_restore_nested_directory_roundtrip() {
    let sandbox = TestSandbox::new("nested-dir");
    let home = sandbox.home();
    let qroot = sandbox.quarantine_root();
    let root_dir = home.join(".claude/skills/nested-skill");
    let files = [
        ("SKILL.md", "nested skill root"),
        ("scripts/run.sh", "#!/bin/sh\necho run"),
        ("scripts/lib/util.js", "export const x = 1;"),
        ("references/deep/notes.txt", "deep note"),
    ];
    for (rel, content) in files {
        write_file(&root_dir.join(rel), content);
    }

    let record = quarantine_item_in(&qroot, &home, quarantine_request(&[root_dir.clone()]))
        .expect("quarantine nested directory");
    let quarantined = PathBuf::from(&record.quarantined_paths[0]);
    assert!(!root_dir.exists(), "original nested directory must be moved");
    assert!(quarantined.is_dir(), "quarantined entry must be a directory");
    for (rel, content) in files {
        assert_file_content(&quarantined.join(rel), content);
    }

    restore_quarantine_item_in(&qroot, &record.id).expect("restore nested directory");
    assert!(root_dir.is_dir(), "nested directory must be restored");
    for (rel, content) in files {
        assert_file_content(&root_dir.join(rel), content);
    }
    assert!(
        fs::symlink_metadata(&quarantined).is_err(),
        "quarantined nested directory must be gone"
    );
    assert!(list_quarantine_in(&qroot).expect("manifest").is_empty());
    assert!(!qroot.join(&record.id).exists());
}

#[test]
fn quarantine_same_basename_multiple_paths_no_collision() {
    let sandbox = TestSandbox::new("same-basename");
    let home = sandbox.home();
    let qroot = sandbox.quarantine_root();
    let claude_dir = home.join(".claude/skills/cloudflare");
    let codex_dir = home.join(".codex/skills/cloudflare");
    write_file(&claude_dir.join("claude.txt"), "claude payload");
    write_file(&codex_dir.join("codex.txt"), "codex payload");

    let record = quarantine_item_in(
        &qroot,
        &home,
        quarantine_request(&[claude_dir.clone(), codex_dir.clone()]),
    )
    .expect("quarantine duplicate basenames");
    assert_eq!(record.quarantined_paths.len(), 2);

    let names: Vec<String> = record
        .quarantined_paths
        .iter()
        .map(|p| {
            Path::new(p)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        })
        .collect();
    assert_eq!(names, vec!["00-cloudflare", "01-cloudflare"]);

    assert!(!claude_dir.exists());
    assert!(!codex_dir.exists());

    restore_quarantine_item_in(&qroot, &record.id).expect("restore duplicate basenames");
    assert_file_content(&claude_dir.join("claude.txt"), "claude payload");
    assert_file_content(&codex_dir.join("codex.txt"), "codex payload");
    assert!(list_quarantine_in(&qroot).expect("manifest").is_empty());
}

#[cfg(unix)]
#[test]
fn quarantine_and_restore_preserves_valid_and_broken_symlinks() {
    let sandbox = TestSandbox::new("symlinks");
    let home = sandbox.home();
    let qroot = sandbox.quarantine_root();
    let external_target = write_file(&sandbox.root.join("external-target.txt"), "external data");
    let broken_target = sandbox.root.join("missing-target.txt");
    assert!(!broken_target.exists());

    let valid_link = home.join(".claude/skills/valid-link");
    let broken_link = home.join(".claude/skills/broken-link");
    fs::create_dir_all(valid_link.parent().expect("link parent")).expect("create link parent");
    symlink(&external_target, &valid_link).expect("create valid symlink");
    symlink(&broken_target, &broken_link).expect("create broken symlink");

    let record = quarantine_item_in(
        &qroot,
        &home,
        quarantine_request(&[valid_link.clone(), broken_link.clone()]),
    )
    .expect("quarantine symlinks");

    let q_valid = PathBuf::from(&record.quarantined_paths[0]);
    let q_broken = PathBuf::from(&record.quarantined_paths[1]);
    for (qpath, expected_target) in [(&q_valid, &external_target), (&q_broken, &broken_target)] {
        let meta = fs::symlink_metadata(qpath).expect("quarantined symlink metadata");
        assert!(meta.file_type().is_symlink(), "must remain a symlink");
        assert_eq!(
            fs::read_link(qpath).expect("read quarantined link"),
            *expected_target
        );
    }
    assert!(!valid_link.exists());
    assert!(!broken_link.exists());
    assert_file_content(&external_target, "external data");

    restore_quarantine_item_in(&qroot, &record.id).expect("restore symlinks");
    let valid_meta = fs::symlink_metadata(&valid_link).expect("restored valid link");
    assert!(valid_meta.file_type().is_symlink());
    assert_eq!(
        fs::read_link(&valid_link).expect("read restored valid link"),
        external_target
    );
    let broken_meta = fs::symlink_metadata(&broken_link).expect("restored broken link");
    assert!(broken_meta.file_type().is_symlink());
    assert_eq!(
        fs::read_link(&broken_link).expect("read restored broken link"),
        broken_target
    );
    assert_file_content(&external_target, "external data");
    assert!(list_quarantine_in(&qroot).expect("manifest").is_empty());
}

#[test]
fn restore_refuses_to_overwrite_occupied_original_path() {
    let sandbox = TestSandbox::new("restore-occupied");
    let home = sandbox.home();
    let qroot = sandbox.quarantine_root();
    let original = write_file(&home.join(".claude/skills/kept-skill/SKILL.md"), "old payload");

    let record = quarantine_item_in(&qroot, &home, quarantine_request(&[original.clone()]))
        .expect("quarantine before restore conflict");
    write_file(&original, "new payload");

    let restored = restore_quarantine_item_in(&qroot, &record.id);
    assert!(
        restored.is_err(),
        "restore must refuse to overwrite an occupied original path"
    );
    assert_file_content(&original, "new payload");
    let listed = list_quarantine_in(&qroot).expect("manifest after refused restore");
    assert_eq!(listed.len(), 1, "record must remain after a refused restore");
    assert_eq!(listed[0].id, record.id);
    assert!(
        fs::symlink_metadata(PathBuf::from(&record.quarantined_paths[0])).is_ok(),
        "quarantined copy must remain intact after refusal"
    );
}

#[test]
fn quarantine_rejects_unsafe_and_invalid_paths() {
    let sandbox = TestSandbox::new("reject-paths");
    let home = sandbox.home();

    let empty = quarantine_item_in(
        &sandbox.quarantine_root(),
        &home,
        QuarantineRequest {
            prescription_id: None,
            display_name: "空".to_string(),
            agent_name: "测试".to_string(),
            source_paths: vec![],
            skill_ids: vec![],
            saved_tokens: 0,
        },
    );
    assert!(empty.is_err(), "empty source_paths must be rejected");

    assert_rejected(&sandbox, "relative/path/to/skill", "relative path");
    assert_rejected(
        &sandbox,
        &home.join("..").join("escaped-skill").to_string_lossy(),
        "parent dir traversal",
    );
    assert_rejected(&sandbox, "/", "filesystem root");
    assert_rejected(&sandbox, "/System", "system root");
    assert_rejected(&sandbox, &home.to_string_lossy(), "home itself");
    assert_rejected(
        &sandbox,
        &home.join(".claude").to_string_lossy(),
        "top-level agent config dir",
    );
    assert_rejected(
        &sandbox,
        &sandbox
            .quarantine_root()
            .join("q-existing")
            .join("payload")
            .to_string_lossy(),
        "path already inside quarantine root",
    );
}

#[test]
fn quarantine_rolls_back_atomically_if_any_path_missing() {
    let sandbox = TestSandbox::new("rollback-missing");
    let home = sandbox.home();
    let qroot = sandbox.quarantine_root();
    let existing = write_file(&home.join(".claude/skills/existing/SKILL.md"), "still here");
    let missing = home.join(".claude/skills/missing/SKILL.md");
    assert!(!missing.exists());

    let result = quarantine_item_in(
        &qroot,
        &home,
        quarantine_request(&[existing.clone(), missing]),
    );
    assert!(result.is_err(), "batch with a missing path must fail");
    assert_file_content(&existing, "still here");
    assert!(
        list_quarantine_in(&qroot)
            .expect("manifest after rollback")
            .is_empty(),
        "no manifest record may survive a failed batch"
    );
    assert!(
        !qroot.exists() || fs::read_dir(&qroot).expect("qroot").next().is_none(),
        "failed pre-validation must not leave quarantine artifacts"
    );
}

#[cfg(unix)]
#[test]
fn purge_deletes_quarantined_data_without_following_symlinks() {
    let sandbox = TestSandbox::new("purge-symlink");
    let home = sandbox.home();
    let qroot = sandbox.quarantine_root();
    let external_target = write_file(&sandbox.root.join("external-real.txt"), "do not delete me");
    let link = home.join(".claude/skills/external-link");
    fs::create_dir_all(link.parent().expect("link parent")).expect("create link parent");
    symlink(&external_target, &link).expect("create purged symlink");

    let record = quarantine_item_in(&qroot, &home, quarantine_request(&[link.clone()]))
        .expect("quarantine symlink for purge");
    let qpath = PathBuf::from(&record.quarantined_paths[0]);
    assert!(fs::symlink_metadata(&qpath).is_ok());

    purge_quarantine_item_in(&qroot, &record.id).expect("purge symlink record");
    assert!(
        fs::symlink_metadata(&qpath).is_err(),
        "quarantined symlink must be removed"
    );
    assert!(
        !qroot.join(&record.id).exists(),
        "batch directory must be removed on purge"
    );
    assert!(
        list_quarantine_in(&qroot).expect("manifest").is_empty(),
        "manifest entry must be removed on purge"
    );
    assert_file_content(&external_target, "do not delete me");
    let meta = fs::symlink_metadata(&external_target).expect("external target metadata");
    assert!(
        !meta.file_type().is_symlink(),
        "external target must remain a regular file"
    );
}

#[test]
fn purge_blocks_tampered_manifest_path_outside_quarantine_root() {
    let sandbox = TestSandbox::new("purge-tampered");
    let qroot = sandbox.quarantine_root();
    fs::create_dir_all(&qroot).expect("create quarantine root");
    let external = write_file(&sandbox.root.join("outside/keep-me.txt"), "tampered target");
    let external_str = external.to_string_lossy().to_string();

    let manifest = serde_json::json!({
        "schema_version": "2.0",
        "records": [{
            "id": "q-tampered",
            "display_name": "被篡改记录",
            "agent_name": "测试",
            "original_paths": [external_str],
            "quarantined_paths": [external_str],
            "skill_ids": [],
            "saved_tokens": 0,
            "quarantined_at": "2026-01-01T00:00:00Z"
        }]
    });
    fs::write(
        qroot.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("write tampered manifest");

    let result = purge_quarantine_item_in(&qroot, "q-tampered");
    assert!(
        result.is_err(),
        "purge must reject quarantined_paths outside quarantine_root"
    );
    assert_file_content(&external, "tampered target");
    let listed = list_quarantine_in(&qroot).expect("manifest after blocked purge");
    assert_eq!(listed.len(), 1, "blocked purge must keep the manifest record");
    assert_eq!(listed[0].id, "q-tampered");
}
