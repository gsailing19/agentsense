// Phase 3 Step 1 foundation: declarative agent registry; consumed by the v2 scanner in Step 2.
#![allow(dead_code)]

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentKind {
    Mainstream,
    Harness,
    SharedStandard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum McpConfigFormat {
    /// JSON with top-level `mcpServers` object
    JsonMcpServers,
    /// JSON with top-level `mcp` object (OpenCode)
    JsonOpenCodeMcp,
    /// TOML with `[mcp_servers.<name>]` (Codex, Grok)
    TomlMcpServers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathBase {
    Home,
    EnvOrHome {
        env_var: &'static str,
        fallback_rel: &'static str,
    },
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathPattern {
    Exact {
        base: PathBase,
        rel: &'static str,
    },
    /// Expands `<base>/<prefix>/*/<suffix>` (single-level wildcard over subdirectories/symlinks).
    GlobOneLevel {
        base: PathBase,
        prefix: &'static str,
        suffix: &'static str,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillSourceTier {
    User,
    Plugin,
    Builtin,
    Shared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillSourceSpec {
    pub pattern: PathPattern,
    pub tier: SkillSourceTier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McpConfigSpec {
    pub pattern: PathPattern,
    pub format: McpConfigFormat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub display_root: &'static str,
    pub kind: AgentKind,
    pub detect_paths: &'static [PathPattern],
    pub global_skill_sources: &'static [SkillSourceSpec],
    pub project_skill_sources: &'static [SkillSourceSpec],
    pub global_mcp_configs: &'static [McpConfigSpec],
    pub project_mcp_configs: &'static [McpConfigSpec],
    pub global_instruction_paths: &'static [PathPattern],
    pub project_instruction_paths: &'static [PathPattern],
}

#[derive(Debug, Clone)]
pub struct ResolveContext {
    pub home: PathBuf,
    pub env_overrides: HashMap<String, PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSkillSource {
    pub path: PathBuf,
    pub tier: SkillSourceTier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMcpConfig {
    pub path: PathBuf,
    pub format: McpConfigFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAgentPaths {
    pub id: &'static str,
    pub display_name: &'static str,
    pub display_root: &'static str,
    pub kind: AgentKind,
    pub detected: bool,
    pub global_skill_dirs: Vec<ResolvedSkillSource>,
    pub global_mcp_configs: Vec<ResolvedMcpConfig>,
    pub global_instruction_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedProjectPaths {
    pub skill_dirs: Vec<ResolvedSkillSource>,
    pub mcp_configs: Vec<ResolvedMcpConfig>,
    pub instruction_paths: Vec<PathBuf>,
}

fn apply_env_override(ctx: &mut ResolveContext, key: &str, raw_value: &str) {
    let value = raw_value.trim();
    if !value.is_empty() {
        ctx.env_overrides
            .insert(key.to_string(), PathBuf::from(value));
    }
}

impl ResolveContext {
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self {
            home: home.into(),
            env_overrides: HashMap::new(),
        }
    }

    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<PathBuf>) -> Self {
        self.env_overrides.insert(key.into(), value.into());
        self
    }

    pub fn from_env() -> Self {
        let home = std::env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        let mut ctx = Self::new(home);
        for key in ["GROK_HOME", "DSH_HOME"] {
            if let Ok(value) = std::env::var(key) {
                apply_env_override(&mut ctx, key, &value);
            }
        }
        ctx
    }
}

const fn exact(base: PathBase, rel: &'static str) -> PathPattern {
    PathPattern::Exact { base, rel }
}

const fn home_exact(rel: &'static str) -> PathPattern {
    exact(PathBase::Home, rel)
}

const fn project_exact(rel: &'static str) -> PathPattern {
    exact(PathBase::Project, rel)
}

const fn home_glob(prefix: &'static str, suffix: &'static str) -> PathPattern {
    PathPattern::GlobOneLevel {
        base: PathBase::Home,
        prefix,
        suffix,
    }
}

const fn skill_source(pattern: PathPattern, tier: SkillSourceTier) -> SkillSourceSpec {
    SkillSourceSpec { pattern, tier }
}

const fn mcp_config(pattern: PathPattern, format: McpConfigFormat) -> McpConfigSpec {
    McpConfigSpec { pattern, format }
}

const GROK_BASE: PathBase = PathBase::EnvOrHome {
    env_var: "GROK_HOME",
    fallback_rel: ".grok",
};

const DSH_BASE: PathBase = PathBase::EnvOrHome {
    env_var: "DSH_HOME",
    fallback_rel: ".dsh",
};

const ANTIGRAVITY_DETECT_PATHS: &[PathPattern] = &[
    home_exact(".gemini/antigravity"),
    home_exact(".gemini/config/mcp_config.json"),
    home_exact(".gemini/config/skills"),
    home_exact(".gemini/config/plugins"),
];

const ANTIGRAVITY_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[
    skill_source(home_exact(".gemini/config/skills"), SkillSourceTier::User),
    skill_source(
        home_glob(".gemini/config/plugins", "skills"),
        SkillSourceTier::Plugin,
    ),
    skill_source(
        home_exact(".gemini/antigravity/builtin/skills"),
        SkillSourceTier::Builtin,
    ),
];

const ANTIGRAVITY_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    home_exact(".gemini/config/mcp_config.json"),
    McpConfigFormat::JsonMcpServers,
)];

const ANTIGRAVITY_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] = &[home_exact(".gemini/GEMINI.md")];
const ANTIGRAVITY_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[project_exact("GEMINI.md")];

const CLAUDE_DETECT_PATHS: &[PathPattern] = &[home_exact(".claude"), home_exact(".claude.json")];

const CLAUDE_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[
    skill_source(home_exact(".claude/skills"), SkillSourceTier::User),
    skill_source(home_exact(".claude/plugins"), SkillSourceTier::Plugin),
];

const CLAUDE_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[
    skill_source(project_exact(".claude/skills"), SkillSourceTier::User),
    skill_source(project_exact(".claude/plugins"), SkillSourceTier::Plugin),
];

const CLAUDE_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[
    mcp_config(
        home_exact(".claude/settings.json"),
        McpConfigFormat::JsonMcpServers,
    ),
    mcp_config(home_exact(".claude.json"), McpConfigFormat::JsonMcpServers),
];

const CLAUDE_PROJECT_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    project_exact(".mcp.json"),
    McpConfigFormat::JsonMcpServers,
)];

const CLAUDE_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] = &[home_exact(".claude/CLAUDE.md")];
const CLAUDE_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[
    project_exact("CLAUDE.md"),
    project_exact(".claude/CLAUDE.md"),
];

const CODEX_DETECT_PATHS: &[PathPattern] = &[home_exact(".codex")];

const CODEX_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    home_exact(".codex/skills"),
    SkillSourceTier::User,
)];
const CODEX_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".codex/skills"),
    SkillSourceTier::User,
)];

const CODEX_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    home_exact(".codex/config.toml"),
    McpConfigFormat::TomlMcpServers,
)];
const CODEX_PROJECT_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    project_exact(".codex/config.toml"),
    McpConfigFormat::TomlMcpServers,
)];

const CODEX_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] = &[home_exact(".codex/AGENTS.md")];
const CODEX_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[project_exact("AGENTS.md")];

const GROK_DETECT_PATHS: &[PathPattern] = &[exact(GROK_BASE, "")];
const GROK_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    exact(GROK_BASE, "skills"),
    SkillSourceTier::User,
)];
const GROK_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".grok/skills"),
    SkillSourceTier::User,
)];
const GROK_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    exact(GROK_BASE, "config.toml"),
    McpConfigFormat::TomlMcpServers,
)];
const GROK_PROJECT_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    project_exact(".grok/config.toml"),
    McpConfigFormat::TomlMcpServers,
)];
const GROK_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] =
    &[exact(GROK_BASE, "GROK.md"), exact(GROK_BASE, "AGENTS.md")];
const GROK_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[
    project_exact("GROK.md"),
    project_exact(".grok/GROK.md"),
    project_exact("AGENTS.md"),
];

const CURSOR_DETECT_PATHS: &[PathPattern] = &[home_exact(".cursor")];
const CURSOR_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    home_exact(".cursor/skills"),
    SkillSourceTier::User,
)];
const CURSOR_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".cursor/skills"),
    SkillSourceTier::User,
)];
const CURSOR_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    home_exact(".cursor/mcp.json"),
    McpConfigFormat::JsonMcpServers,
)];
const CURSOR_PROJECT_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    project_exact(".cursor/mcp.json"),
    McpConfigFormat::JsonMcpServers,
)];
const CURSOR_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] = &[home_exact(".cursor/rules")];
const CURSOR_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[
    project_exact(".cursor/rules"),
    project_exact(".cursorrules"),
];

const WINDSURF_DETECT_PATHS: &[PathPattern] = &[home_exact(".codeium/windsurf")];
const WINDSURF_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    home_exact(".codeium/windsurf/skills"),
    SkillSourceTier::User,
)];
const WINDSURF_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".windsurf/skills"),
    SkillSourceTier::User,
)];
const WINDSURF_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    home_exact(".codeium/windsurf/mcp_config.json"),
    McpConfigFormat::JsonMcpServers,
)];
const WINDSURF_PROJECT_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    project_exact(".windsurf/mcp_config.json"),
    McpConfigFormat::JsonMcpServers,
)];
const WINDSURF_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] = &[home_exact(".codeium/windsurf/rules")];
const WINDSURF_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[
    project_exact(".windsurf/rules"),
    project_exact(".windsurfrules"),
];

const OPENCODE_DETECT_PATHS: &[PathPattern] = &[home_exact(".config/opencode")];
const OPENCODE_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[
    skill_source(home_exact(".config/opencode/skills"), SkillSourceTier::User),
    skill_source(home_exact(".config/opencode/skill"), SkillSourceTier::User),
];
const OPENCODE_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".opencode/skills"),
    SkillSourceTier::User,
)];
const OPENCODE_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    home_exact(".config/opencode/opencode.json"),
    McpConfigFormat::JsonOpenCodeMcp,
)];
const OPENCODE_PROJECT_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    project_exact("opencode.json"),
    McpConfigFormat::JsonOpenCodeMcp,
)];
const OPENCODE_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] =
    &[home_exact(".config/opencode/AGENTS.md")];
const OPENCODE_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[project_exact("AGENTS.md")];

const GEMINI_CLI_DETECT_PATHS: &[PathPattern] = &[
    home_exact(".gemini/settings.json"),
    home_exact(".gemini/skills"),
];
const GEMINI_CLI_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    home_exact(".gemini/skills"),
    SkillSourceTier::User,
)];
const GEMINI_CLI_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".gemini/skills"),
    SkillSourceTier::User,
)];
const GEMINI_CLI_GLOBAL_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    home_exact(".gemini/settings.json"),
    McpConfigFormat::JsonMcpServers,
)];
const GEMINI_CLI_PROJECT_MCP_CONFIGS: &[McpConfigSpec] = &[mcp_config(
    project_exact(".gemini/settings.json"),
    McpConfigFormat::JsonMcpServers,
)];
const GEMINI_CLI_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] = &[home_exact(".gemini/GEMINI.md")];
const GEMINI_CLI_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[project_exact("GEMINI.md")];

const DSH_DETECT_PATHS: &[PathPattern] = &[exact(DSH_BASE, "")];
const DSH_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    exact(DSH_BASE, "skills"),
    SkillSourceTier::User,
)];
const DSH_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".dsh/skills"),
    SkillSourceTier::User,
)];
const DSH_GLOBAL_INSTRUCTION_PATHS: &[PathPattern] = &[exact(DSH_BASE, "AGENTS.md")];
const DSH_PROJECT_INSTRUCTION_PATHS: &[PathPattern] = &[project_exact("AGENTS.md")];

const SHARED_AGENTS_DETECT_PATHS: &[PathPattern] = &[home_exact(".agents/skills")];
const SHARED_AGENTS_GLOBAL_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    home_exact(".agents/skills"),
    SkillSourceTier::Shared,
)];
const SHARED_AGENTS_PROJECT_SKILL_SOURCES: &[SkillSourceSpec] = &[skill_source(
    project_exact(".agents/skills"),
    SkillSourceTier::Shared,
)];

pub const AGENT_REGISTRY: &[AgentSpec] = &[
    AgentSpec {
        id: "antigravity",
        display_name: "Antigravity",
        display_root: "~/.gemini/config/",
        kind: AgentKind::Mainstream,
        detect_paths: ANTIGRAVITY_DETECT_PATHS,
        global_skill_sources: ANTIGRAVITY_GLOBAL_SKILL_SOURCES,
        project_skill_sources: &[],
        global_mcp_configs: ANTIGRAVITY_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: &[],
        global_instruction_paths: ANTIGRAVITY_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: ANTIGRAVITY_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "claude",
        display_name: "Claude Code",
        display_root: "~/.claude/",
        kind: AgentKind::Mainstream,
        detect_paths: CLAUDE_DETECT_PATHS,
        global_skill_sources: CLAUDE_GLOBAL_SKILL_SOURCES,
        project_skill_sources: CLAUDE_PROJECT_SKILL_SOURCES,
        global_mcp_configs: CLAUDE_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: CLAUDE_PROJECT_MCP_CONFIGS,
        global_instruction_paths: CLAUDE_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: CLAUDE_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "codex",
        display_name: "Codex",
        display_root: "~/.codex/",
        kind: AgentKind::Mainstream,
        detect_paths: CODEX_DETECT_PATHS,
        global_skill_sources: CODEX_GLOBAL_SKILL_SOURCES,
        project_skill_sources: CODEX_PROJECT_SKILL_SOURCES,
        global_mcp_configs: CODEX_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: CODEX_PROJECT_MCP_CONFIGS,
        global_instruction_paths: CODEX_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: CODEX_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "grok",
        display_name: "Grok Build",
        display_root: "~/.grok/",
        kind: AgentKind::Mainstream,
        detect_paths: GROK_DETECT_PATHS,
        global_skill_sources: GROK_GLOBAL_SKILL_SOURCES,
        project_skill_sources: GROK_PROJECT_SKILL_SOURCES,
        global_mcp_configs: GROK_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: GROK_PROJECT_MCP_CONFIGS,
        global_instruction_paths: GROK_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: GROK_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "cursor",
        display_name: "Cursor",
        display_root: "~/.cursor/",
        kind: AgentKind::Mainstream,
        detect_paths: CURSOR_DETECT_PATHS,
        global_skill_sources: CURSOR_GLOBAL_SKILL_SOURCES,
        project_skill_sources: CURSOR_PROJECT_SKILL_SOURCES,
        global_mcp_configs: CURSOR_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: CURSOR_PROJECT_MCP_CONFIGS,
        global_instruction_paths: CURSOR_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: CURSOR_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "windsurf",
        display_name: "Windsurf",
        display_root: "~/.codeium/windsurf/",
        kind: AgentKind::Mainstream,
        detect_paths: WINDSURF_DETECT_PATHS,
        global_skill_sources: WINDSURF_GLOBAL_SKILL_SOURCES,
        project_skill_sources: WINDSURF_PROJECT_SKILL_SOURCES,
        global_mcp_configs: WINDSURF_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: WINDSURF_PROJECT_MCP_CONFIGS,
        global_instruction_paths: WINDSURF_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: WINDSURF_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "opencode",
        display_name: "OpenCode",
        display_root: "~/.config/opencode/",
        kind: AgentKind::Mainstream,
        detect_paths: OPENCODE_DETECT_PATHS,
        global_skill_sources: OPENCODE_GLOBAL_SKILL_SOURCES,
        project_skill_sources: OPENCODE_PROJECT_SKILL_SOURCES,
        global_mcp_configs: OPENCODE_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: OPENCODE_PROJECT_MCP_CONFIGS,
        global_instruction_paths: OPENCODE_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: OPENCODE_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "gemini_cli",
        display_name: "Gemini CLI",
        display_root: "~/.gemini/",
        kind: AgentKind::Mainstream,
        detect_paths: GEMINI_CLI_DETECT_PATHS,
        global_skill_sources: GEMINI_CLI_GLOBAL_SKILL_SOURCES,
        project_skill_sources: GEMINI_CLI_PROJECT_SKILL_SOURCES,
        global_mcp_configs: GEMINI_CLI_GLOBAL_MCP_CONFIGS,
        project_mcp_configs: GEMINI_CLI_PROJECT_MCP_CONFIGS,
        global_instruction_paths: GEMINI_CLI_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: GEMINI_CLI_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "dsh",
        display_name: "DeepSeek Harness",
        display_root: "~/.dsh/",
        kind: AgentKind::Harness,
        detect_paths: DSH_DETECT_PATHS,
        global_skill_sources: DSH_GLOBAL_SKILL_SOURCES,
        project_skill_sources: DSH_PROJECT_SKILL_SOURCES,
        global_mcp_configs: &[],
        project_mcp_configs: &[],
        global_instruction_paths: DSH_GLOBAL_INSTRUCTION_PATHS,
        project_instruction_paths: DSH_PROJECT_INSTRUCTION_PATHS,
    },
    AgentSpec {
        id: "shared_agents",
        display_name: "共享标准 (.agents)",
        display_root: "~/.agents/",
        kind: AgentKind::SharedStandard,
        detect_paths: SHARED_AGENTS_DETECT_PATHS,
        global_skill_sources: SHARED_AGENTS_GLOBAL_SKILL_SOURCES,
        project_skill_sources: SHARED_AGENTS_PROJECT_SKILL_SOURCES,
        global_mcp_configs: &[],
        project_mcp_configs: &[],
        global_instruction_paths: &[],
        project_instruction_paths: &[],
    },
];

pub fn all_agent_specs() -> &'static [AgentSpec] {
    AGENT_REGISTRY
}

pub fn find_agent_spec(id: &str) -> Option<&'static AgentSpec> {
    AGENT_REGISTRY.iter().find(|spec| spec.id == id)
}

fn resolve_base(
    base: PathBase,
    ctx: &ResolveContext,
    project_root: Option<&Path>,
) -> Option<PathBuf> {
    match base {
        PathBase::Home => Some(ctx.home.clone()),
        PathBase::EnvOrHome {
            env_var,
            fallback_rel,
        } => {
            if let Some(path) = ctx.env_overrides.get(env_var) {
                if !path.to_string_lossy().trim().is_empty() {
                    return Some(path.clone());
                }
            }
            Some(ctx.home.join(fallback_rel))
        }
        PathBase::Project => project_root.map(Path::to_path_buf),
    }
}

pub fn resolve_pattern(
    pattern: &PathPattern,
    ctx: &ResolveContext,
    project_root: Option<&Path>,
) -> Vec<PathBuf> {
    match pattern {
        PathPattern::Exact { base, rel } => {
            let Some(root) = resolve_base(*base, ctx, project_root) else {
                return Vec::new();
            };
            let rel = rel.trim_start_matches("./");
            let path = if rel.is_empty() { root } else { root.join(rel) };
            vec![path]
        }
        PathPattern::GlobOneLevel {
            base,
            prefix,
            suffix,
        } => {
            let Some(root) = resolve_base(*base, ctx, project_root) else {
                return Vec::new();
            };
            let parent = if prefix.is_empty() {
                root
            } else {
                root.join(prefix)
            };
            if !parent.is_dir() {
                return Vec::new();
            }
            let mut children = Vec::new();
            if let Ok(entries) = fs::read_dir(&parent) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        children.push(path);
                    }
                }
            }
            children.sort();
            let mut resolved = Vec::new();
            for child in children {
                let candidate = if suffix.is_empty() {
                    child
                } else {
                    child.join(suffix)
                };
                if candidate.exists() {
                    resolved.push(candidate);
                }
            }
            resolved
        }
    }
}

pub fn is_agent_detected(spec: &AgentSpec, ctx: &ResolveContext) -> bool {
    spec.detect_paths
        .iter()
        .flat_map(|pattern| resolve_pattern(pattern, ctx, None))
        .any(|path| path.exists())
}

fn resolve_skill_sources(
    sources: &[SkillSourceSpec],
    ctx: &ResolveContext,
    project_root: Option<&Path>,
) -> Vec<ResolvedSkillSource> {
    let mut resolved = Vec::new();
    let mut seen = HashSet::new();
    for source in sources {
        for path in resolve_pattern(&source.pattern, ctx, project_root) {
            if path.is_dir() && seen.insert(path.clone()) {
                resolved.push(ResolvedSkillSource {
                    path,
                    tier: source.tier,
                });
            }
        }
    }
    resolved
}

fn resolve_mcp_configs(
    configs: &[McpConfigSpec],
    ctx: &ResolveContext,
    project_root: Option<&Path>,
) -> Vec<ResolvedMcpConfig> {
    let mut resolved = Vec::new();
    let mut seen = HashSet::new();
    for config in configs {
        for path in resolve_pattern(&config.pattern, ctx, project_root) {
            if path.is_file() && seen.insert(path.clone()) {
                resolved.push(ResolvedMcpConfig {
                    path,
                    format: config.format,
                });
            }
        }
    }
    resolved
}

fn resolve_instruction_paths(
    patterns: &[PathPattern],
    ctx: &ResolveContext,
    project_root: Option<&Path>,
) -> Vec<PathBuf> {
    let mut resolved = Vec::new();
    let mut seen = HashSet::new();
    for pattern in patterns {
        for path in resolve_pattern(pattern, ctx, project_root) {
            if path.exists() && seen.insert(path.clone()) {
                resolved.push(path);
            }
        }
    }
    resolved
}

pub fn resolve_global_paths(spec: &AgentSpec, ctx: &ResolveContext) -> ResolvedAgentPaths {
    ResolvedAgentPaths {
        id: spec.id,
        display_name: spec.display_name,
        display_root: spec.display_root,
        kind: spec.kind,
        detected: is_agent_detected(spec, ctx),
        global_skill_dirs: resolve_skill_sources(spec.global_skill_sources, ctx, None),
        global_mcp_configs: resolve_mcp_configs(spec.global_mcp_configs, ctx, None),
        global_instruction_paths: resolve_instruction_paths(
            spec.global_instruction_paths,
            ctx,
            None,
        ),
    }
}

pub fn resolve_project_paths(
    spec: &AgentSpec,
    ctx: &ResolveContext,
    project_root: &Path,
) -> ResolvedProjectPaths {
    ResolvedProjectPaths {
        skill_dirs: resolve_skill_sources(spec.project_skill_sources, ctx, Some(project_root)),
        mcp_configs: resolve_mcp_configs(spec.project_mcp_configs, ctx, Some(project_root)),
        instruction_paths: resolve_instruction_paths(
            spec.project_instruction_paths,
            ctx,
            Some(project_root),
        ),
    }
}

pub fn detect_installed_agents(ctx: &ResolveContext) -> Vec<ResolvedAgentPaths> {
    AGENT_REGISTRY
        .iter()
        .filter(|spec| is_agent_detected(spec, ctx))
        .map(|spec| resolve_global_paths(spec, ctx))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicUsize = AtomicUsize::new(0);
            let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "agentsense_registry_{}_{}_{}",
                std::process::id(),
                unique,
                label
            ));
            if path.exists() {
                let _ = fs::remove_dir_all(&path);
            }
            fs::create_dir_all(&path).expect("create temp dir");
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

    fn make_dir(path: &Path) {
        fs::create_dir_all(path).expect("create dir");
    }

    fn write_file(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            make_dir(parent);
        }
        fs::write(path, contents).expect("write file");
    }

    fn assert_clean_path(path: &Path) {
        let rendered = path.to_string_lossy();
        assert!(
            !rendered.contains("/./"),
            "path contains a redundant '/./' component: {}",
            rendered
        );
    }

    #[test]
    fn registry_completeness_and_unique_ids() {
        let specs = all_agent_specs();
        assert_eq!(specs.len(), 10);

        let mut ids = HashSet::new();
        for spec in specs {
            assert!(ids.insert(spec.id), "duplicate id: {}", spec.id);
        }

        assert_eq!(
            specs
                .iter()
                .filter(|spec| spec.kind == AgentKind::Mainstream)
                .count(),
            8
        );
        assert_eq!(
            specs
                .iter()
                .filter(|spec| spec.kind == AgentKind::Harness)
                .count(),
            1
        );
        assert_eq!(
            specs
                .iter()
                .filter(|spec| spec.kind == AgentKind::SharedStandard)
                .count(),
            1
        );

        assert_eq!(
            find_agent_spec("claude").unwrap().display_name,
            "Claude Code"
        );
        assert_eq!(find_agent_spec("dsh").unwrap().display_root, "~/.dsh/");
        assert!(find_agent_spec("does-not-exist").is_none());
    }

    #[test]
    fn antigravity_and_gemini_cli_do_not_collide() {
        let anti_home = TempDirGuard::new("anti_collision");
        make_dir(&anti_home.path().join(".gemini/antigravity"));
        let anti_ctx = ResolveContext::new(anti_home.path());
        assert!(is_agent_detected(
            find_agent_spec("antigravity").unwrap(),
            &anti_ctx
        ));
        assert!(!is_agent_detected(
            find_agent_spec("gemini_cli").unwrap(),
            &anti_ctx
        ));

        let gemini_home = TempDirGuard::new("gemini_collision");
        write_file(&gemini_home.path().join(".gemini/settings.json"), "{}");
        let gemini_ctx = ResolveContext::new(gemini_home.path());
        assert!(is_agent_detected(
            find_agent_spec("gemini_cli").unwrap(),
            &gemini_ctx
        ));
        assert!(!is_agent_detected(
            find_agent_spec("antigravity").unwrap(),
            &gemini_ctx
        ));
    }

    #[test]
    fn antigravity_plugin_glob_expands_deterministically() {
        let guard = TempDirGuard::new("anti_plugin_glob");
        let root = guard.path();
        make_dir(&root.join(".gemini/config/skills"));
        make_dir(&root.join(".gemini/antigravity/builtin/skills"));
        make_dir(&root.join(".gemini/config/plugins/z-plugin/skills"));
        make_dir(&root.join(".gemini/config/plugins/a-plugin/skills"));
        make_dir(&root.join(".gemini/config/plugins/m-plugin"));
        write_file(&root.join(".gemini/config/plugins/not-a-dir"), "");

        let ctx = ResolveContext::new(root);
        let resolved = resolve_global_paths(find_agent_spec("antigravity").unwrap(), &ctx);
        assert_eq!(resolved.global_skill_dirs.len(), 4);

        let plugin_sources: Vec<_> = resolved
            .global_skill_dirs
            .iter()
            .filter(|source| source.tier == SkillSourceTier::Plugin)
            .collect();
        assert_eq!(plugin_sources.len(), 2);
        assert_eq!(
            plugin_sources[0].path,
            root.join(".gemini/config/plugins/a-plugin/skills")
        );
        assert_eq!(
            plugin_sources[1].path,
            root.join(".gemini/config/plugins/z-plugin/skills")
        );
        assert_eq!(resolved.global_skill_dirs[0].tier, SkillSourceTier::User);
        assert_eq!(resolved.global_skill_dirs[3].tier, SkillSourceTier::Builtin);
    }

    #[test]
    fn env_override_and_fallback_for_grok_and_dsh() {
        let guard = TempDirGuard::new("env_override");
        let root = guard.path();
        let grok_custom = root.join("custom-grok");
        let dsh_custom = root.join("custom-dsh");
        make_dir(&grok_custom.join("skills"));
        write_file(&grok_custom.join("config.toml"), "");
        write_file(&grok_custom.join("AGENTS.md"), "");
        make_dir(&dsh_custom.join("skills"));
        write_file(&dsh_custom.join("AGENTS.md"), "");

        let ctx = ResolveContext::new(root)
            .with_env("GROK_HOME", grok_custom.clone())
            .with_env("DSH_HOME", dsh_custom.clone());

        let grok = resolve_global_paths(find_agent_spec("grok").unwrap(), &ctx);
        assert!(grok.detected);
        assert_eq!(
            grok.global_skill_dirs,
            vec![ResolvedSkillSource {
                path: grok_custom.join("skills"),
                tier: SkillSourceTier::User,
            }]
        );
        assert_eq!(
            grok.global_mcp_configs,
            vec![ResolvedMcpConfig {
                path: grok_custom.join("config.toml"),
                format: McpConfigFormat::TomlMcpServers,
            }]
        );
        assert_eq!(
            grok.global_instruction_paths,
            vec![grok_custom.join("AGENTS.md")]
        );

        let dsh = resolve_global_paths(find_agent_spec("dsh").unwrap(), &ctx);
        assert!(dsh.detected);
        assert_eq!(
            dsh.global_skill_dirs,
            vec![ResolvedSkillSource {
                path: dsh_custom.join("skills"),
                tier: SkillSourceTier::User,
            }]
        );
        assert_eq!(
            dsh.global_instruction_paths,
            vec![dsh_custom.join("AGENTS.md")]
        );

        make_dir(&root.join(".grok/skills"));
        make_dir(&root.join(".dsh/skills"));
        let fallback_ctx = ResolveContext::new(root)
            .with_env("GROK_HOME", "")
            .with_env("DSH_HOME", "   ");

        let grok = resolve_global_paths(find_agent_spec("grok").unwrap(), &fallback_ctx);
        assert_eq!(
            grok.global_skill_dirs,
            vec![ResolvedSkillSource {
                path: root.join(".grok/skills"),
                tier: SkillSourceTier::User,
            }]
        );

        let dsh = resolve_global_paths(find_agent_spec("dsh").unwrap(), &fallback_ctx);
        assert_eq!(
            dsh.global_skill_dirs,
            vec![ResolvedSkillSource {
                path: root.join(".dsh/skills"),
                tier: SkillSourceTier::User,
            }]
        );
    }

    #[test]
    fn detect_installed_agents_filters_uninstalled() {
        let guard = TempDirGuard::new("detect_installed");
        let root = guard.path();
        assert!(detect_installed_agents(&ResolveContext::new(root)).is_empty());

        make_dir(&root.join(".claude"));
        make_dir(&root.join(".codex"));
        make_dir(&root.join(".agents/skills"));

        let detected = detect_installed_agents(&ResolveContext::new(root));
        let ids: Vec<_> = detected.iter().map(|agent| agent.id).collect();
        assert_eq!(ids, vec!["claude", "codex", "shared_agents"]);
        assert!(detected.iter().all(|agent| agent.detected));
    }

    #[test]
    fn resolve_project_paths_filters_existing_and_dedups() {
        let guard = TempDirGuard::new("project_paths");
        let root = guard.path();
        make_dir(&root.join(".claude/skills"));
        make_dir(&root.join(".claude/plugins"));
        make_dir(&root.join(".grok/skills"));
        make_dir(&root.join(".agents/skills"));
        make_dir(&root.join(".cursor/skills"));
        make_dir(&root.join(".cursor/rules"));
        write_file(&root.join(".mcp.json"), "{}");
        write_file(&root.join(".grok/config.toml"), "");
        write_file(&root.join(".cursor/mcp.json"), "{}");
        write_file(&root.join("CLAUDE.md"), "# Claude");
        write_file(&root.join(".claude/CLAUDE.md"), "# Claude nested");
        write_file(&root.join("AGENTS.md"), "# Agents");
        write_file(&root.join(".cursorrules"), "rules");

        let ctx = ResolveContext::new(root);

        let claude = resolve_project_paths(find_agent_spec("claude").unwrap(), &ctx, root);
        assert_eq!(
            claude
                .skill_dirs
                .iter()
                .map(|source| source.path.clone())
                .collect::<Vec<_>>(),
            vec![root.join(".claude/skills"), root.join(".claude/plugins"),]
        );
        assert_eq!(
            claude
                .mcp_configs
                .iter()
                .map(|config| config.path.clone())
                .collect::<Vec<_>>(),
            vec![root.join(".mcp.json")]
        );
        assert_eq!(
            claude.instruction_paths,
            vec![root.join("CLAUDE.md"), root.join(".claude/CLAUDE.md")]
        );

        let grok = resolve_project_paths(find_agent_spec("grok").unwrap(), &ctx, root);
        assert_eq!(
            grok.skill_dirs
                .iter()
                .map(|source| source.path.clone())
                .collect::<Vec<_>>(),
            vec![root.join(".grok/skills")]
        );
        assert_eq!(
            grok.mcp_configs
                .iter()
                .map(|config| config.path.clone())
                .collect::<Vec<_>>(),
            vec![root.join(".grok/config.toml")]
        );
        assert_eq!(grok.instruction_paths, vec![root.join("AGENTS.md")]);

        let cursor = resolve_project_paths(find_agent_spec("cursor").unwrap(), &ctx, root);
        assert_eq!(
            cursor.instruction_paths,
            vec![root.join(".cursor/rules"), root.join(".cursorrules")]
        );

        let codex = resolve_project_paths(find_agent_spec("codex").unwrap(), &ctx, root);
        assert_eq!(codex.instruction_paths, vec![root.join("AGENTS.md")]);
        assert!(codex.mcp_configs.is_empty());

        for path in claude
            .skill_dirs
            .iter()
            .map(|source| &source.path)
            .chain(claude.mcp_configs.iter().map(|config| &config.path))
            .chain(claude.instruction_paths.iter())
            .chain(grok.skill_dirs.iter().map(|source| &source.path))
            .chain(grok.mcp_configs.iter().map(|config| &config.path))
            .chain(grok.instruction_paths.iter())
            .chain(cursor.skill_dirs.iter().map(|source| &source.path))
            .chain(cursor.mcp_configs.iter().map(|config| &config.path))
            .chain(cursor.instruction_paths.iter())
            .chain(codex.skill_dirs.iter().map(|source| &source.path))
            .chain(codex.mcp_configs.iter().map(|config| &config.path))
            .chain(codex.instruction_paths.iter())
        {
            assert_clean_path(path);
        }
    }

    #[test]
    fn opencode_supports_plural_and_singular_skill_dirs() {
        let guard = TempDirGuard::new("opencode_skills");
        let root = guard.path();
        make_dir(&root.join(".config/opencode/skills"));
        make_dir(&root.join(".config/opencode/skill"));
        write_file(&root.join(".config/opencode/opencode.json"), "{}");

        let ctx = ResolveContext::new(root);
        let opencode = resolve_global_paths(find_agent_spec("opencode").unwrap(), &ctx);
        assert!(opencode.detected);
        assert_eq!(
            opencode.global_skill_dirs,
            vec![
                ResolvedSkillSource {
                    path: root.join(".config/opencode/skills"),
                    tier: SkillSourceTier::User,
                },
                ResolvedSkillSource {
                    path: root.join(".config/opencode/skill"),
                    tier: SkillSourceTier::User,
                },
            ]
        );
        assert_eq!(
            opencode.global_mcp_configs,
            vec![ResolvedMcpConfig {
                path: root.join(".config/opencode/opencode.json"),
                format: McpConfigFormat::JsonOpenCodeMcp,
            }]
        );
    }

    #[test]
    fn resolve_pattern_project_without_root_returns_empty() {
        let guard = TempDirGuard::new("project_without_root");
        let ctx = ResolveContext::new(guard.path());

        let exact_pattern = PathPattern::Exact {
            base: PathBase::Project,
            rel: "AGENTS.md",
        };
        assert!(resolve_pattern(&exact_pattern, &ctx, None).is_empty());

        let glob_pattern = PathPattern::GlobOneLevel {
            base: PathBase::Project,
            prefix: "plugins",
            suffix: "skills",
        };
        assert!(resolve_pattern(&glob_pattern, &ctx, None).is_empty());

        let home_pattern = home_exact("AGENTS.md");
        assert_eq!(
            resolve_pattern(&home_pattern, &ctx, None),
            vec![guard.path().join("AGENTS.md")]
        );
    }

    #[test]
    fn resolve_pattern_normalizes_leading_dot_slash() {
        let guard = TempDirGuard::new("normalize_dot_slash");
        let root = guard.path();
        write_file(&root.join("GEMINI.md"), "# Gemini");

        let ctx = ResolveContext::new(root);
        let pattern = PathPattern::Exact {
            base: PathBase::Project,
            rel: "./GEMINI.md",
        };
        let resolved = resolve_pattern(&pattern, &ctx, Some(root));
        assert_eq!(resolved, vec![root.join("GEMINI.md")]);
        assert_clean_path(&resolved[0]);
    }

    #[test]
    fn skill_sources_require_directories_and_mcp_configs_require_files() {
        let guard = TempDirGuard::new("path_type_checks");
        let root = guard.path();
        let ctx = ResolveContext::new(root);

        // Project-level: a skill source that is a regular file is ignored,
        // while an MCP config path that is a directory is ignored.
        make_dir(&root.join(".claude/skills"));
        write_file(&root.join(".claude/plugins"), "not a directory");
        write_file(&root.join(".mcp.json"), "{}");
        make_dir(&root.join(".grok/config.toml"));

        let claude = resolve_project_paths(find_agent_spec("claude").unwrap(), &ctx, root);
        assert_eq!(
            claude.skill_dirs,
            vec![ResolvedSkillSource {
                path: root.join(".claude/skills"),
                tier: SkillSourceTier::User,
            }]
        );
        assert_eq!(
            claude.mcp_configs,
            vec![ResolvedMcpConfig {
                path: root.join(".mcp.json"),
                format: McpConfigFormat::JsonMcpServers,
            }]
        );
        assert_clean_path(&claude.skill_dirs[0].path);
        assert_clean_path(&claude.mcp_configs[0].path);

        let grok = resolve_project_paths(find_agent_spec("grok").unwrap(), &ctx, root);
        assert!(grok.mcp_configs.is_empty());

        // Global-level: a skill path that is a regular file is ignored,
        // while an MCP config path that is a directory is ignored.
        make_dir(&root.join(".config/opencode/skill"));
        write_file(&root.join(".config/opencode/skills"), "not a directory");
        make_dir(&root.join(".config/opencode/opencode.json"));

        let opencode = resolve_global_paths(find_agent_spec("opencode").unwrap(), &ctx);
        assert_eq!(
            opencode.global_skill_dirs,
            vec![ResolvedSkillSource {
                path: root.join(".config/opencode/skill"),
                tier: SkillSourceTier::User,
            }]
        );
        assert!(opencode.global_mcp_configs.is_empty());
    }

    #[test]
    fn env_override_values_are_trimmed() {
        let mut ctx = ResolveContext::new("/home/test");
        apply_env_override(&mut ctx, "GROK_HOME", "  /custom/grok  ");
        apply_env_override(&mut ctx, "DSH_HOME", "   ");

        assert_eq!(
            ctx.env_overrides.get("GROK_HOME"),
            Some(&PathBuf::from("/custom/grok"))
        );
        assert!(!ctx.env_overrides.contains_key("DSH_HOME"));
    }

    #[test]
    fn resolve_project_paths_dedups_duplicate_declarations() {
        const DUP_SKILL: PathPattern = PathPattern::Exact {
            base: PathBase::Project,
            rel: ".claude/skills",
        };
        const DUP_MCP: PathPattern = PathPattern::Exact {
            base: PathBase::Project,
            rel: ".mcp.json",
        };
        const DUP_INSTRUCTION: PathPattern = PathPattern::Exact {
            base: PathBase::Project,
            rel: "AGENTS.md",
        };
        const DUP_SKILL_SOURCES: &[SkillSourceSpec] = &[
            SkillSourceSpec {
                pattern: DUP_SKILL,
                tier: SkillSourceTier::User,
            },
            SkillSourceSpec {
                pattern: DUP_SKILL,
                tier: SkillSourceTier::Plugin,
            },
        ];
        const DUP_MCP_CONFIGS: &[McpConfigSpec] = &[
            McpConfigSpec {
                pattern: DUP_MCP,
                format: McpConfigFormat::JsonMcpServers,
            },
            McpConfigSpec {
                pattern: DUP_MCP,
                format: McpConfigFormat::TomlMcpServers,
            },
        ];
        const DUP_INSTRUCTION_PATHS: &[PathPattern] = &[DUP_INSTRUCTION, DUP_INSTRUCTION];

        let guard = TempDirGuard::new("project_dedup");
        let root = guard.path();
        make_dir(&root.join(".claude/skills"));
        write_file(&root.join(".mcp.json"), "{}");
        write_file(&root.join("AGENTS.md"), "# Agents");

        let spec = AgentSpec {
            id: "dedup_test",
            display_name: "Dedup Test",
            display_root: "./",
            kind: AgentKind::Mainstream,
            detect_paths: &[],
            global_skill_sources: &[],
            project_skill_sources: DUP_SKILL_SOURCES,
            global_mcp_configs: &[],
            project_mcp_configs: DUP_MCP_CONFIGS,
            global_instruction_paths: &[],
            project_instruction_paths: DUP_INSTRUCTION_PATHS,
        };

        let resolved = resolve_project_paths(&spec, &ResolveContext::new(root), root);
        assert_eq!(
            resolved.skill_dirs,
            vec![ResolvedSkillSource {
                path: root.join(".claude/skills"),
                tier: SkillSourceTier::User,
            }]
        );
        assert_eq!(
            resolved.mcp_configs,
            vec![ResolvedMcpConfig {
                path: root.join(".mcp.json"),
                format: McpConfigFormat::JsonMcpServers,
            }]
        );
        assert_eq!(resolved.instruction_paths, vec![root.join("AGENTS.md")]);
    }
}
