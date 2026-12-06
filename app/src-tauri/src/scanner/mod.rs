use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::auditor::{audit_checkup_with_locale, CuratedCatalog, McpConfigError, ScannedAgentInput};
use crate::collectors::registry::{
    self, AgentKind, ResolveContext, ResolvedMcpConfig, ResolvedSkillSource,
};
use crate::contract_generated::{CheckupProgressEvent, CheckupReport, InstructionFileItem};
use crate::i18n::Locale;
use crate::scanner::parsers::{
    parse_mcp_config, scan_instruction_path, scan_skill_dir_v2, ParsedMcpServer, ScannedSkill,
    SkillDirAnomaly,
};
use crate::state::CancelToken;

pub mod parsers;

const MAX_PROJECTS_TO_SCAN: usize = 100;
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

fn agent_kind_str(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Mainstream => "mainstream",
        AgentKind::Harness => "harness",
        AgentKind::SharedStandard => "shared_standard",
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
    MARKERS.iter().any(|m| dir.join(m).exists())
}

/// Discover project directories under `scan_root`.
/// When `scan_root` equals the user's home directory, we skip project-tree traversal
/// to avoid triggering macOS TCC privacy prompts on Desktop/Documents/Downloads.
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
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    children.sort();

    for child in children {
        if projects.len() >= MAX_PROJECTS_TO_SCAN {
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

fn localized_agent_display_name(id: &str, default_name: &str, locale: Locale) -> String {
    if id == "shared_agents" && !locale.is_zh() {
        return "Shared (.agents)".to_string();
    }
    default_name.to_string()
}

/// Pure, Tauri-independent v2 checkup pipeline:
/// declarative registry -> parsers (tokens/SHA-256/redaction) -> 12-rule static auditor.
#[allow(dead_code)]
pub fn run_checkup_with_context<F>(
    ctx: &ResolveContext,
    scan_root: &Path,
    catalog: &CuratedCatalog,
    cancel_token: &CancelToken,
    on_progress: F,
) -> Result<CheckupReport, String>
where
    F: FnMut(CheckupProgressEvent),
{
    run_checkup_with_context_locale(ctx, scan_root, catalog, Locale::Zh, cancel_token, on_progress)
}

pub fn run_checkup_with_context_locale<F>(
    ctx: &ResolveContext,
    scan_root: &Path,
    catalog: &CuratedCatalog,
    locale: Locale,
    cancel_token: &CancelToken,
    mut on_progress: F,
) -> Result<CheckupReport, String>
where
    F: FnMut(CheckupProgressEvent),
{
    let zh = locale.is_zh();
    let cancel_msg = || {
        if zh {
            "体检已取消".to_string()
        } else {
            "Checkup cancelled".to_string()
        }
    };
    let started = Instant::now();
    let detected = registry::detect_installed_agents(ctx);
    let total = detected.len() as i64;

    on_progress(CheckupProgressEvent {
        phase: "detecting".to_string(),
        agent_id: None,
        detail: if zh {
            format!("检测到 {} 个本机 Agent 环境", total)
        } else {
            format!(
                "Detected {} local {}",
                total,
                if total == 1 { "agent" } else { "agents" }
            )
        },
        completed: 0,
        total,
    });

    if cancel_token.is_cancelled() {
        return Err(cancel_msg());
    }

    let project_dirs = discover_project_dirs(scan_root, &ctx.home);
    let mut scanned_inputs: Vec<ScannedAgentInput> = Vec::with_capacity(detected.len());

    for (idx, ag) in detected.into_iter().enumerate() {
        if cancel_token.is_cancelled() {
            return Err(cancel_msg());
        }

        let display_name = localized_agent_display_name(ag.id, ag.display_name, locale);

        on_progress(CheckupProgressEvent {
            phase: "scanning".to_string(),
            agent_id: Some(ag.id.to_string()),
            detail: if zh {
                format!("正在扫描 {} ({})", display_name, ag.display_root)
            } else {
                format!("Scanning {} ({})", display_name, ag.display_root)
            },
            completed: (idx + 1) as i64,
            total,
        });

        let mut skills: Vec<ScannedSkill> = Vec::new();
        let mut anomalies: Vec<SkillDirAnomaly> = Vec::new();
        let mut mcp_servers: Vec<ParsedMcpServer> = Vec::new();
        let mut mcp_errors: Vec<McpConfigError> = Vec::new();
        let mut instruction_files: Vec<InstructionFileItem> = Vec::new();

        let mut seen_skill_dirs: HashSet<PathBuf> = HashSet::new();
        let mut seen_mcp_files: HashSet<PathBuf> = HashSet::new();
        let mut seen_instr_files: HashSet<String> = HashSet::new();

        let mut scan_skill_source = |src: &ResolvedSkillSource,
                                     scope: &str,
                                     project_name: Option<&str>| {
            if !seen_skill_dirs.insert(src.path.clone()) {
                return;
            }
            let res = scan_skill_dir_v2(&src.path, ag.id, src.tier, scope, project_name);
            skills.extend(res.skills);
            anomalies.extend(res.anomalies);
        };

        let mut scan_mcp_source = |cfg: &ResolvedMcpConfig| {
            if !seen_mcp_files.insert(cfg.path.clone()) {
                return;
            }
            let res = parse_mcp_config(&cfg.path, cfg.format, ag.id);
            mcp_servers.extend(res.servers);
            if let Some(err) = res.parse_error {
                mcp_errors.push(McpConfigError {
                    path: cfg.path.clone(),
                    error: err,
                });
            }
        };

        let mut scan_instr_source = |path: &Path, scope: &str| {
            for item in scan_instruction_path(path, ag.id, scope) {
                if seen_instr_files.insert(item.path.clone()) {
                    instruction_files.push(item);
                }
            }
        };

        // 1. Global sources
        for src in &ag.global_skill_dirs {
            scan_skill_source(src, "global", None);
        }
        for cfg in &ag.global_mcp_configs {
            scan_mcp_source(cfg);
        }
        for instr in &ag.global_instruction_paths {
            scan_instr_source(instr, "global");
        }

        // 2. Project-level sources
        if let Some(spec) = registry::find_agent_spec(ag.id) {
            for (proj_name, proj_dir) in &project_dirs {
                if cancel_token.is_cancelled() {
                    return Err(cancel_msg());
                }
                let proj_paths = registry::resolve_project_paths(spec, ctx, proj_dir);
                for src in &proj_paths.skill_dirs {
                    scan_skill_source(src, "project", Some(proj_name.as_str()));
                }
                for cfg in &proj_paths.mcp_configs {
                    scan_mcp_source(cfg);
                }
                for instr in &proj_paths.instruction_paths {
                    scan_instr_source(instr, "project");
                }
            }
        }

        scanned_inputs.push(ScannedAgentInput {
            id: ag.id.to_string(),
            display_name,
            display_root: ag.display_root.to_string(),
            kind: agent_kind_str(ag.kind).to_string(),
            instruction_files,
            skills,
            anomalies,
            mcp_servers,
            mcp_errors,
        });
    }

    if cancel_token.is_cancelled() {
        return Err(cancel_msg());
    }

    on_progress(CheckupProgressEvent {
        phase: "auditing".to_string(),
        agent_id: None,
        detail: if zh {
            "正在运行 12 条本地静态体检规则与 Token 核算".to_string()
        } else {
            "Running 12 offline checkup rules and token accounting".to_string()
        },
        completed: total,
        total,
    });

    let audit = audit_checkup_with_locale(&scanned_inputs, catalog, locale);

    Ok(CheckupReport {
        schema_version: "2.0".to_string(),
        scanned_at: chrono::Utc::now().to_rfc3339(),
        duration_ms: started.elapsed().as_millis() as i64,
        scan_root: scan_root.display().to_string(),
        base_score: audit.base_score,
        agents: audit.agents,
        prescriptions: audit.prescriptions,
        scan_errors: audit.scan_errors,
        curated_rules_version: catalog.version.clone(),
        locale: Some(locale.as_str().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auditor::parse_curated_catalog;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "agentsense_e2e_{}_{}_{}",
                std::process::id(),
                n,
                label
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp e2e dir");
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

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        fs::write(path, content).expect("write fixture");
    }

    #[test]
    fn e2e_multi_agent_checkup_runs_all_stages_redacts_secrets_and_holds_ssot() {
        let guard = TempDirGuard::new("full_pipeline");
        let home = guard.path().join("home");
        let projects = guard.path().join("projects");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&projects).unwrap();

        // 1. Antigravity with official Cloudflare plugin + same-agent loose wrangler copy (UPG-02) + GEMINI.md
        write_file(
            &home.join(".gemini/antigravity/marker"),
            "ok",
        );
        write_file(
            &home.join(".gemini/GEMINI.md"),
            "# Global Gemini Rules\n保持简洁中文回复。\n",
        );
        write_file(
            &home.join(".gemini/config/plugins/cloudflare/skills/cloudflare/SKILL.md"),
            "---\nname: cloudflare\ndescription: Official Cloudflare Workers plugin\n---\nOfficial docs.",
        );
        write_file(
            &home.join(".gemini/config/skills/wrangler/SKILL.md"),
            "---\nname: wrangler\ndescription: Old standalone wrangler copy in Antigravity\n---\nOld wrangler docs.",
        );

        // 2. Claude Code with:
        //    - loose cloudflare copy without a Claude plugin (UPG-01, NOT cross-agent UPG-02)
        //    - plaintext secret + unpinned npx MCP (SEC-01 & SEC-03)
        //    - oversized 14 KB skill (TOK-02)
        //    - empty shell skill dir (HLT-02)
        write_file(
            &home.join(".claude/CLAUDE.md"),
            "# Global Claude Rules\nAlways verify with tests.\n",
        );
        write_file(
            &home.join(".claude/skills/cloudflare/SKILL.md"),
            "---\nname: cloudflare\ndescription: Old standalone cloudflare copy\n---\nOld docs.",
        );
        let secret_body = concat!("sk-proj", "-RealLookingSynthetic998877665544");
        write_file(
            &home.join(".claude.json"),
            &format!(
                r#"{{
  "mcpServers": {{
    "legacy-openai": {{
      "command": "npx",
      "args": ["-y", "@acme/mcp-helper"],
      "env": {{
        "OPENAI_API_KEY": "{}"
      }}
    }}
  }}
}}"#,
                secret_body
            ),
        );
        let big_body = "x".repeat(14_000);
        write_file(
            &home.join(".claude/skills/fat-audit/SKILL.md"),
            &format!(
                "---\nname: fat-audit\ndescription: Large security checklist skill\n---\n{}",
                big_body
            ),
        );
        fs::create_dir_all(home.join(".claude/skills/empty-shell")).unwrap();

        // 3. Codex with:
        //    - drifted copy of dup-tool (RED-01 against shared_agents)
        //    - mismatched dir vs frontmatter name (HLT-01)
        //    - corrupted config.toml (HLT-02)
        write_file(
            &home.join(".codex/skills/dup-tool/SKILL.md"),
            "---\nname: dup-tool\ndescription: Older codex copy\n---\nv1 old content",
        );
        write_file(
            &home.join(".codex/skills/taste-skill/SKILL.md"),
            "---\nname: design-taste-frontend\ndescription: Frontend styling guide\n---\nGuidelines.",
        );
        write_file(
            &home.join(".codex/config.toml"),
            "[mcp_servers.broken\ncommand = \"npx\"",
        );

        // 4. Shared ~/.agents/skills with newer dup-tool (canonical keeper)
        write_file(
            &home.join(".agents/skills/dup-tool/SKILL.md"),
            "---\nname: dup-tool\ndescription: Shared canonical copy with updates\n---\nv2 updated longer content here",
        );

        // 5. Project directory with project-level Claude skill & .mcp.json
        write_file(
            &projects.join("demo-app/.claude/skills/proj-helper/SKILL.md"),
            "---\nname: proj-helper\ndescription: Project specific skill\n---\nUse pnpm.",
        );
        write_file(
            &projects.join("demo-app/CLAUDE.md"),
            "# Demo App\nRun pnpm test.\n",
        );

        let ctx = ResolveContext::new(&home);
        let catalog =
            parse_curated_catalog(include_str!("../../../../data/curated-upgrades.json")).unwrap();
        let cancel = CancelToken::new();
        let mut phases = Vec::new();

        let report =
            run_checkup_with_context(&ctx, &projects, &catalog, &cancel, |ev| phases.push(ev.phase))
                .expect("e2e checkup succeeds");

        assert_eq!(report.schema_version, "2.0");
        assert!(phases.contains(&"detecting".to_string()));
        assert!(phases.contains(&"scanning".to_string()));
        assert!(phases.contains(&"auditing".to_string()));

        // Detected exactly 4 environments: antigravity, claude, codex, shared_agents
        let agent_ids: HashSet<&str> = report.agents.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(agent_ids.len(), 4);
        assert!(agent_ids.contains("antigravity"));
        assert!(agent_ids.contains("claude"));
        assert!(agent_ids.contains("codex"));
        assert!(agent_ids.contains("shared_agents"));

        // Verify project-level skill was collected into Claude Code
        let claude = report.agents.iter().find(|a| a.id == "claude").unwrap();
        assert!(claude
            .skills
            .iter()
            .any(|s| s.name == "proj-helper" && s.scope == "project"));

        // Verify all expected rules fired
        let rules: HashSet<&str> = report
            .prescriptions
            .iter()
            .map(|p| p.rule_id.as_str())
            .collect();
        for expected in ["SEC-01", "SEC-03", "UPG-01", "UPG-02", "RED-01", "TOK-02", "HLT-01", "HLT-02"] {
            assert!(rules.contains(expected), "missing expected rule {expected}; got {rules:?}");
        }

        // Strict privacy check: raw secret MUST NEVER appear anywhere in serialized report!
        let serialized = serde_json::to_string(&report).unwrap();
        assert!(
            !serialized.contains("RealLookingSynthetic998877665544"),
            "raw secret leaked into CheckupReport JSON!"
        );
        assert!(serialized.contains("sk-p***"));

        // Strict SSOT invariant check
        let trimmable_sum: i64 = report
            .agents
            .iter()
            .flat_map(|a| a.skills.iter())
            .filter(|s| s.trimmable)
            .map(|s| s.meta_tokens)
            .sum();
        let rx_save_sum: i64 = report.prescriptions.iter().map(|p| p.token_save).sum();
        assert_eq!(trimmable_sum, rx_save_sum);
        assert!(report.base_score < 100);
        assert_eq!(report.scan_errors.len(), 1);
    }

    #[test]
    fn e2e_cancel_token_aborts_checkup() {
        let guard = TempDirGuard::new("cancel_test");
        let ctx = ResolveContext::new(guard.path());
        let catalog =
            parse_curated_catalog(include_str!("../../../../data/curated-upgrades.json")).unwrap();
        let cancel = CancelToken::new();
        cancel.cancel();

        let err = run_checkup_with_context(&ctx, guard.path(), &catalog, &cancel, |_| {})
            .expect_err("cancelled checkup must return Err");
        assert!(err.contains("取消"));

        let err_en = run_checkup_with_context_locale(
            &ctx,
            guard.path(),
            &catalog,
            Locale::En,
            &cancel,
            |_| {},
        )
        .expect_err("cancelled EN checkup must return Err");
        assert_eq!(err_en, "Checkup cancelled");
    }

    #[test]
    fn e2e_english_locale_localizes_shared_agent_progress_and_report() {
        let guard = TempDirGuard::new("en_pipeline");
        let home = guard.path().join("home");
        fs::create_dir_all(&home).unwrap();
        write_file(
            &home.join(".agents/skills/shared-tool/SKILL.md"),
            "---\nname: shared-tool\ndescription: Shared helper\n---\nBody.",
        );
        write_file(
            &home.join(".claude/skills/pdf/SKILL.md"),
            "---\nname: pdf\ndescription: Standalone pdf helper\n---\nOld pdf docs.",
        );

        let ctx = ResolveContext::new(&home);
        let catalog =
            parse_curated_catalog(include_str!("../../../../data/curated-upgrades.json")).unwrap();
        let cancel = CancelToken::new();
        let mut details = Vec::new();

        let report = run_checkup_with_context_locale(
            &ctx,
            &home,
            &catalog,
            Locale::En,
            &cancel,
            |ev| details.push(ev.detail),
        )
        .expect("EN checkup succeeds");

        assert_eq!(report.locale.as_deref(), Some("en"));
        let shared = report
            .agents
            .iter()
            .find(|a| a.id == "shared_agents")
            .expect("shared_agents detected");
        assert_eq!(shared.display_name, "Shared (.agents)");

        let has_cjk = |s: &str| s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
        for d in &details {
            assert!(!has_cjk(d), "EN progress detail leaked CJK: {d}");
        }
        assert!(report.prescriptions.iter().any(|p| p.rule_id == "UPG-01"));
        for rx in &report.prescriptions {
            assert!(!has_cjk(&rx.title), "EN title leaked CJK: {}", rx.title);
            assert!(!has_cjk(&rx.eli5), "EN eli5 leaked CJK: {}", rx.eli5);
        }
    }

    /// Manual read-only benchmark against the local machine's real Agent configs.
    /// Run explicitly via: `cargo test real_host_readonly_smoke -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn real_host_readonly_smoke() {
        let ctx = ResolveContext::from_env();
        let catalog =
            parse_curated_catalog(include_str!("../../../../data/curated-upgrades.json")).unwrap();
        let cancel = CancelToken::new();
        let report =
            run_checkup_with_context(&ctx, &ctx.home, &catalog, &cancel, |_| {}).expect("scan ok");

        let trimmable_sum: i64 = report
            .agents
            .iter()
            .flat_map(|a| a.skills.iter())
            .filter(|s| s.trimmable)
            .map(|s| s.meta_tokens)
            .sum();
        let rx_save_sum: i64 = report.prescriptions.iter().map(|p| p.token_save).sum();
        assert_eq!(trimmable_sum, rx_save_sum, "SSOT invariant must hold on real host");

        let mut rule_counts: std::collections::BTreeMap<&str, usize> =
            std::collections::BTreeMap::new();
        for rx in &report.prescriptions {
            *rule_counts.entry(rx.rule_id.as_str()).or_insert(0) += 1;
        }
        println!(
            "REAL_HOST_SMOKE: duration={}ms score={} agents={} prescriptions={} trimmable_tok={}",
            report.duration_ms,
            report.base_score,
            report.agents.len(),
            report.prescriptions.len(),
            trimmable_sum
        );
        for ag in &report.agents {
            let total = ag.instruction_tokens + ag.skill_meta_tokens + ag.mcp_tokens;
            println!(
                "  agent={:<14} total={:>5} tok (instr={} skill={} mcp={}) skills={} mcp={}",
                ag.id,
                total,
                ag.instruction_tokens,
                ag.skill_meta_tokens,
                ag.mcp_tokens,
                ag.skill_count,
                ag.mcp_count
            );
        }
        println!("  rules={:?}", rule_counts);
    }
}
