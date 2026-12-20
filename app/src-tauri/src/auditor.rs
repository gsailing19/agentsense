// Phase 3 Step 3.2: pure 12-rule static checkup auditor with ELI5 copy, bilingual locale support, and SSOT token accounting.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use serde::Deserialize;

use crate::collectors::registry::SkillSourceTier;
use crate::contract_generated::{
    AgentBill, CheckupError, InstructionFileItem, McpBillItem, PrescriptionAction,
    PrescriptionItem, SkillBillItem, UpgradeDiagram,
};
use crate::i18n::Locale;
use crate::scanner::parsers::{
    sha256_short_hex, ParsedMcpServer, ScannedSkill, SkillDirAnomaly, BLOAT_SKILL_BYTES_THRESHOLD,
};

pub const AGENT_TOKEN_TAX_THRESHOLD: i64 = 6_000;
pub const BLOAT_SKILL_BYTES: i64 = BLOAT_SKILL_BYTES_THRESHOLD;

#[derive(Debug, Clone)]
pub struct McpConfigError {
    pub path: PathBuf,
    pub error: String,
}

#[derive(Debug, Clone)]
pub struct ScannedAgentInput {
    pub id: String,
    pub display_name: String,
    pub display_root: String,
    pub kind: String,
    pub instruction_files: Vec<InstructionFileItem>,
    pub skills: Vec<ScannedSkill>,
    pub anomalies: Vec<SkillDirAnomaly>,
    pub mcp_servers: Vec<ParsedMcpServer>,
    pub mcp_errors: Vec<McpConfigError>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CuratedUpgradeEntry {
    pub id: String,
    pub match_names: Vec<String>,
    pub official_name: String,
    #[serde(default)]
    pub official_name_en: Option<String>,
    pub vendor: String,
    #[serde(default)]
    pub official_plugin_hint: Option<String>,
    pub reason_eli5: String,
    #[serde(default)]
    pub reason_eli5_en: Option<String>,
    #[serde(default)]
    pub install_commands: HashMap<String, String>,
    #[serde(default)]
    pub install_commands_en: HashMap<String, String>,
    #[serde(default)]
    pub docs_url: Option<String>,
}

impl CuratedUpgradeEntry {
    pub fn official_name_for(&self, locale: Locale) -> &str {
        if !locale.is_zh() {
            if let Some(en) = self
                .official_name_en
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return en;
            }
        }
        &self.official_name
    }

    pub fn reason_eli5_for(&self, locale: Locale) -> &str {
        if !locale.is_zh() {
            if let Some(en) = self
                .reason_eli5_en
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                return en;
            }
        }
        &self.reason_eli5
    }

    pub fn install_commands_for(&self, locale: Locale) -> &HashMap<String, String> {
        if !locale.is_zh() && !self.install_commands_en.is_empty() {
            &self.install_commands_en
        } else {
            &self.install_commands
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CuratedCatalog {
    pub version: String,
    #[serde(default)]
    pub upgrades: Vec<CuratedUpgradeEntry>,
}

#[derive(Debug, Clone)]
pub struct AuditOutput {
    pub base_score: i64,
    pub agents: Vec<AgentBill>,
    pub prescriptions: Vec<PrescriptionItem>,
    pub scan_errors: Vec<CheckupError>,
}

#[derive(Clone)]
struct IndexedSkill<'a> {
    skill_id: String,
    agent_display: &'a str,
    skill: &'a ScannedSkill,
}

pub fn parse_curated_catalog(raw_json: &str) -> Result<CuratedCatalog, String> {
    serde_json::from_str(raw_json).map_err(|e| format!("Failed to parse curated upgrades catalog: {}", e))
}

fn make_skill_id(skill: &ScannedSkill) -> String {
    format!(
        "{}::{}",
        skill.agent_id,
        sha256_short_hex(skill.path.to_string_lossy().as_bytes())
    )
}

fn make_mcp_id(mcp: &ParsedMcpServer) -> String {
    format!(
        "{}::{}::{}",
        mcp.agent_id,
        mcp.name,
        sha256_short_hex(mcp.config_path.to_string_lossy().as_bytes())
    )
}

fn tier_str(tier: SkillSourceTier) -> &'static str {
    match tier {
        SkillSourceTier::User => "user",
        SkillSourceTier::Plugin => "plugin",
        SkillSourceTier::Builtin => "builtin",
        SkillSourceTier::Shared => "shared",
    }
}

fn tier_priority(tier: SkillSourceTier) -> u8 {
    match tier {
        SkillSourceTier::Plugin => 3,
        SkillSourceTier::Builtin => 2,
        SkillSourceTier::Shared => 1,
        SkillSourceTier::User => 0,
    }
}

fn default_status_note(tier: SkillSourceTier, locale: Locale) -> &'static str {
    if locale.is_zh() {
        match tier {
            SkillSourceTier::Plugin => "官方维护",
            SkillSourceTier::Builtin => "随应用内置",
            SkillSourceTier::Shared => "跨工具复用",
            SkillSourceTier::User => "正常",
        }
    } else {
        match tier {
            SkillSourceTier::Plugin => "Official",
            SkillSourceTier::Builtin => "Built-in",
            SkillSourceTier::Shared => "Shared",
            SkillSourceTier::User => "Healthy",
        }
    }
}

fn format_tokens(n: i64) -> String {
    let s = n.abs().to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    if n < 0 {
        format!("-{}", out)
    } else {
        out
    }
}

fn format_kb(bytes: i64) -> String {
    let kb = bytes as f64 / 1024.0;
    if kb >= 10.0 {
        format!("{:.0} KB", kb)
    } else {
        format!("{:.1} KB", kb)
    }
}

fn unique_strings<I: IntoIterator<Item = String>>(iter: I) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in iter {
        if seen.insert(item.clone()) {
            out.push(item);
        }
    }
    out
}

fn category_rank(cat: &str) -> u8 {
    match cat {
        "danger" => 0,
        "upgrade" => 1,
        _ => 2,
    }
}

fn severity_rank(sev: &str) -> u8 {
    match sev {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    }
}

fn prescription_supports_quarantine(rx: &PrescriptionItem) -> bool {
    rx.primary_action.action_type == "quarantine"
        || rx
            .secondary_action
            .as_ref()
            .map(|a| a.action_type == "quarantine")
            .unwrap_or(false)
}

fn short_status_note_for_rule(rule_id: &str, locale: Locale) -> &'static str {
    if locale.is_zh() {
        match rule_id {
            "SEC-02" => "含远端执行命令",
            "SEC-04" => "含高危系统命令",
            "UPG-02" => "已有本机官方插件",
            "UPG-01" => "有官方维护版",
            "RED-01" => "多份副本版本不一致",
            "RED-02" => "多份重复拷贝",
            "TOK-02" => "正文超 12 KB",
            "HLT-01" => "目录名与声明名不一致",
            _ => "可精简",
        }
    } else {
        match rule_id {
            "SEC-02" => "Remote pipe exec",
            "SEC-04" => "Destructive command",
            "UPG-02" => "Official plugin installed",
            "UPG-01" => "Official version available",
            "RED-01" => "Diverged duplicate",
            "RED-02" => "Duplicate copy",
            "TOK-02" => "Body > 12 KB",
            "HLT-01" => "Name mismatch",
            _ => "Trimmable",
        }
    }
}

fn format_impact_text(rx: &PrescriptionItem, token_save: i64, locale: Locale) -> String {
    if locale.is_zh() {
        match rx.rule_id.as_str() {
            "SEC-01" => "高风险".to_string(),
            "SEC-02" => {
                if rx.severity == "info" {
                    "官方插件".to_string()
                } else {
                    "高风险".to_string()
                }
            }
            "SEC-03" | "HLT-02" => "中风险".to_string(),
            "SEC-04" => {
                if rx.severity == "info" {
                    "官方插件".to_string()
                } else {
                    "中风险".to_string()
                }
            }
            "TOK-01" => "超出阈值".to_string(),
            "UPG-02" => {
                if token_save > 0 {
                    format!("省 {} tok", format_tokens(token_save))
                } else {
                    "已有官方插件".to_string()
                }
            }
            "UPG-01" => {
                if token_save > 0 {
                    format!("省 {} tok", format_tokens(token_save))
                } else {
                    "官方维护".to_string()
                }
            }
            "RED-01" | "RED-02" => {
                if token_save > 0 {
                    format!("省 {} tok", format_tokens(token_save))
                } else {
                    "可去重".to_string()
                }
            }
            "TOK-02" => {
                if token_save > 0 {
                    format!("省 {} tok", format_tokens(token_save))
                } else {
                    "正文过长".to_string()
                }
            }
            "HLT-01" => "命名冲突".to_string(),
            _ => rx.impact_text.clone(),
        }
    } else {
        match rx.rule_id.as_str() {
            "SEC-01" => "High risk".to_string(),
            "SEC-02" => {
                if rx.severity == "info" {
                    "Official plugin".to_string()
                } else {
                    "High risk".to_string()
                }
            }
            "SEC-03" | "HLT-02" => "Medium risk".to_string(),
            "SEC-04" => {
                if rx.severity == "info" {
                    "Official plugin".to_string()
                } else {
                    "Medium risk".to_string()
                }
            }
            "TOK-01" => "Over threshold".to_string(),
            "UPG-02" => {
                if token_save > 0 {
                    format!("Save {} tok", format_tokens(token_save))
                } else {
                    "Plugin installed".to_string()
                }
            }
            "UPG-01" => {
                if token_save > 0 {
                    format!("Save {} tok", format_tokens(token_save))
                } else {
                    "Official".to_string()
                }
            }
            "RED-01" | "RED-02" => {
                if token_save > 0 {
                    format!("Save {} tok", format_tokens(token_save))
                } else {
                    "Duplicate".to_string()
                }
            }
            "TOK-02" => {
                if token_save > 0 {
                    format!("Save {} tok", format_tokens(token_save))
                } else {
                    "Oversized".to_string()
                }
            }
            "HLT-01" => "Name mismatch".to_string(),
            _ => rx.impact_text.clone(),
        }
    }
}

#[allow(dead_code)]
pub fn audit_checkup(inputs: &[ScannedAgentInput], catalog: &CuratedCatalog) -> AuditOutput {
    audit_checkup_with_locale(inputs, catalog, Locale::Zh)
}

pub fn audit_checkup_with_locale(
    inputs: &[ScannedAgentInput],
    catalog: &CuratedCatalog,
    locale: Locale,
) -> AuditOutput {
    let zh = locale.is_zh();
    let mut prescriptions: Vec<PrescriptionItem> = Vec::new();
    let mut scan_errors: Vec<CheckupError> = Vec::new();

    // Flatten indexed skills and lookup maps
    let mut all_skills: Vec<IndexedSkill<'_>> = Vec::new();
    let mut skill_meta_by_id: HashMap<String, i64> = HashMap::new();
    for ag in inputs {
        for skill in &ag.skills {
            let sid = make_skill_id(skill);
            skill_meta_by_id.insert(sid.clone(), skill.meta_tokens);
            all_skills.push(IndexedSkill {
                skill_id: sid,
                agent_display: &ag.display_name,
                skill,
            });
        }
    }

    // Installed Plugin/Builtin skills lookup scoped per-agent: (agent_id, lower_name)
    let mut official_by_agent_and_name: HashMap<(String, String), Vec<&IndexedSkill<'_>>> =
        HashMap::new();
    for item in &all_skills {
        if matches!(
            item.skill.source_tier,
            SkillSourceTier::Plugin | SkillSourceTier::Builtin
        ) {
            let aid = item.skill.agent_id.clone();
            let name_key = item.skill.name.to_ascii_lowercase();
            official_by_agent_and_name
                .entry((aid.clone(), name_key.clone()))
                .or_default()
                .push(item);
            let dir_key = item.skill.dir_name.to_ascii_lowercase();
            if dir_key != name_key {
                official_by_agent_and_name
                    .entry((aid, dir_key))
                    .or_default()
                    .push(item);
            }
        }
    }

    // -----------------------------------------------------------------------
    // SEC-01: Plaintext API keys / tokens in MCP configs and Skills
    // -----------------------------------------------------------------------
    for ag in inputs {
        let mut mcp_secrets_by_file: BTreeMap<PathBuf, Vec<(String, String, String)>> =
            BTreeMap::new();
        for mcp in &ag.mcp_servers {
            for sm in &mcp.secret_matches {
                let key_label = sm
                    .key_name
                    .clone()
                    .unwrap_or_else(|| "API_SECRET".to_string());
                mcp_secrets_by_file
                    .entry(mcp.config_path.clone())
                    .or_default()
                    .push((mcp.name.clone(), key_label, sm.fingerprint.clone()));
            }
        }

        for (config_path, hits) in mcp_secrets_by_file {
            let path_str = config_path.display().to_string();
            let first = &hits[0];
            let key_summary = if hits.len() == 1 {
                first.1.clone()
            } else if zh {
                format!("{} 等 {} 处", first.1, hits.len())
            } else {
                format!("{} (+{} more)", first.1, hits.len() - 1)
            };
            let detail_lines: Vec<String> = hits
                .iter()
                .map(|(srv, k, fp)| {
                    if zh {
                        format!("- 服务 {}: 键 {} (指纹 {}，全文已自动脱敏)", srv, k, fp)
                    } else {
                        format!("- Server {}: key {} (fingerprint {}, value redacted)", srv, k, fp)
                    }
                })
                .collect();
            let copy_hint = if zh {
                format!(
                    "将 {} 中的明文键 {} 改为环境变量 ${{{}}}，并在服务商后台轮换旧密钥。",
                    path_str, first.1, first.1
                )
            } else {
                format!(
                    "Replace plaintext key {} in {} with env var ${{{}}}, then rotate the exposed key.",
                    first.1, path_str, first.1
                )
            };
            prescriptions.push(PrescriptionItem {
                id: format!(
                    "rx-sec01-mcp-{}-{}",
                    ag.id,
                    sha256_short_hex(path_str.as_bytes())
                ),
                rule_id: "SEC-01".to_string(),
                category: "danger".to_string(),
                severity: "high".to_string(),
                kind_label: if zh { "安全" } else { "Security" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!("{} 的 MCP 配置含明文密钥 {}", ag.display_name, key_summary)
                } else {
                    format!("Plaintext secret {} in {} MCP config", key_summary, ag.display_name)
                },
                eli5: if zh {
                    format!(
                        "明文密钥（指纹 {}）在同步或分享配置时容易泄露，建议改为环境变量并轮换旧密钥。",
                        first.2
                    )
                } else {
                    format!(
                        "A hardcoded secret ({}) can leak when syncing or sharing configs. Move it to an environment variable and rotate the key.",
                        first.2
                    )
                },
                agents: vec![ag.display_name.clone()],
                impact_text: if zh { "高风险" } else { "High risk" }.to_string(),
                impact_tone: "risk".to_string(),
                score_gain: 8,
                token_save: 0,
                affected_skill_ids: Vec::new(),
                target_paths: vec![path_str.clone()],
                tech_detail: if zh {
                    format!("规则: SEC-01\n文件: {}\n{}", path_str, detail_lines.join("\n"))
                } else {
                    format!("Rule: SEC-01\nFile: {}\n{}", path_str, detail_lines.join("\n"))
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "显示文件" } else { "Reveal File" }.to_string(),
                    copy_text: None,
                    target_paths: vec![path_str],
                },
                secondary_action: Some(PrescriptionAction {
                    action_type: "copy".to_string(),
                    label: if zh { "复制建议" } else { "Copy Fix" }.to_string(),
                    copy_text: Some(copy_hint),
                    target_paths: Vec::new(),
                }),
            });
        }
    }

    for item in &all_skills {
        if item.skill.secret_matches.is_empty() {
            continue;
        }
        let path_str = item.skill.path.display().to_string();
        let first = &item.skill.secret_matches[0];
        let key_label = first
            .key_name
            .clone()
            .unwrap_or_else(|| "API_KEY".to_string());
        let detail_lines: Vec<String> = item
            .skill
            .secret_matches
            .iter()
            .map(|m| {
                if zh {
                    format!(
                        "- {} : {} (指纹 {}，原文已脱敏)",
                        m.location,
                        m.key_name.as_deref().unwrap_or("疑似密钥"),
                        m.fingerprint
                    )
                } else {
                    format!(
                        "- {} : {} (fingerprint {}, value redacted)",
                        m.location,
                        m.key_name.as_deref().unwrap_or("Suspected secret"),
                        m.fingerprint
                    )
                }
            })
            .collect();
        let copy_hint = if zh {
            format!(
                "请移除 {} 中的明文密钥 {}，改用环境变量读取并轮换凭据。",
                path_str, key_label
            )
        } else {
            format!(
                "Remove plaintext secret {} from {}, read it from an environment variable, and rotate the credential.",
                key_label, path_str
            )
        };
        prescriptions.push(PrescriptionItem {
            id: format!("rx-sec01-skill-{}", item.skill_id),
            rule_id: "SEC-01".to_string(),
            category: "danger".to_string(),
            severity: "high".to_string(),
            kind_label: if zh { "安全" } else { "Security" }.to_string(),
            source: "static_rule".to_string(),
            title: if zh {
                format!("{} 技能 {} 含明文密钥 {}", item.agent_display, item.skill.name, key_label)
            } else {
                format!("Plaintext secret {} in {} skill {}", key_label, item.agent_display, item.skill.name)
            },
            eli5: if zh {
                format!(
                    "技能说明或脚本中直接写死了密钥（指纹 {}），同步或分享时容易泄露，建议改为环境变量。",
                    first.fingerprint
                )
            } else {
                format!(
                    "This skill embeds a literal secret ({}), which can leak if synced or shared. Read it from an environment variable instead.",
                    first.fingerprint
                )
            },
            agents: vec![item.agent_display.to_string()],
            impact_text: if zh { "高风险" } else { "High risk" }.to_string(),
            impact_tone: "risk".to_string(),
            score_gain: 8,
            token_save: 0,
            affected_skill_ids: vec![item.skill_id.clone()],
            target_paths: vec![path_str.clone()],
            tech_detail: if zh {
                format!("规则: SEC-01\n技能目录: {}\n{}", path_str, detail_lines.join("\n"))
            } else {
                format!("Rule: SEC-01\nSkill path: {}\n{}", path_str, detail_lines.join("\n"))
            },
            diagram: None,
            primary_action: PrescriptionAction {
                action_type: "reveal".to_string(),
                label: if zh { "显示文件" } else { "Reveal File" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str],
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "copy".to_string(),
                label: if zh { "复制建议" } else { "Copy Fix" }.to_string(),
                copy_text: Some(copy_hint),
                target_paths: Vec::new(),
            }),
        });
    }

    // -----------------------------------------------------------------------
    // SEC-02: Remote pipe execution (curl/wget | sh) in Skills
    // -----------------------------------------------------------------------
    for item in &all_skills {
        if item.skill.pipe_exec_hits.is_empty() {
            continue;
        }
        let path_str = item.skill.path.display().to_string();
        let is_managed_official = matches!(
            item.skill.source_tier,
            SkillSourceTier::Plugin | SkillSourceTier::Builtin
        );
        if is_managed_official {
            prescriptions.push(PrescriptionItem {
                id: format!("rx-sec02-{}", item.skill_id),
                rule_id: "SEC-02".to_string(),
                category: "danger".to_string(),
                severity: "info".to_string(),
                kind_label: if zh { "提示" } else { "Notice" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!(
                        "{} 官方插件 {} 文档含在线安装脚本",
                        item.agent_display, item.skill.name
                    )
                } else {
                    format!(
                        "Official {} plugin {} mentions an install script",
                        item.agent_display, item.skill.name
                    )
                },
                eli5: if zh {
                    "该项由宿主官方插件维护，文档中附带在线安装脚本示例；请勿直接移入隔离区，如需关闭请在对应 AI Agent 的插件管理中停用。".to_string()
                } else {
                    "Maintained by an official host plugin and protected from quarantine. Manage or disable it in the host app's plugin manager.".to_string()
                },
                agents: vec![item.agent_display.to_string()],
                impact_text: if zh { "官方插件" } else { "Official plugin" }.to_string(),
                impact_tone: "upgrade".to_string(),
                score_gain: 1,
                token_save: 0,
                affected_skill_ids: Vec::new(),
                target_paths: vec![path_str.clone()],
                tech_detail: if zh {
                    format!(
                        "规则: SEC-02（官方插件只读提示，保护不隔离）\n路径: {}\n命中片段:\n- {}",
                        path_str,
                        item.skill.pipe_exec_hits.join("\n- ")
                    )
                } else {
                    format!(
                        "Rule: SEC-02 (Official plugin — read-only notice, protected from quarantine)\nPath: {}\nMatched snippets:\n- {}",
                        path_str,
                        item.skill.pipe_exec_hits.join("\n- ")
                    )
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                    copy_text: None,
                    target_paths: vec![path_str],
                },
                secondary_action: None,
            });
            continue;
        }
        prescriptions.push(PrescriptionItem {
            id: format!("rx-sec02-{}", item.skill_id),
            rule_id: "SEC-02".to_string(),
            category: "danger".to_string(),
            severity: "high".to_string(),
            kind_label: if zh { "安全" } else { "Security" }.to_string(),
            source: "static_rule".to_string(),
            title: if zh {
                format!("{} 技能 {} 含远端脚本管道执行", item.agent_display, item.skill.name)
            } else {
                format!("Remote pipe execution in {} skill {}", item.agent_display, item.skill.name)
            },
            eli5: if zh {
                "包含从网络直接下载并执行脚本的命令，远程链接若被篡改会直接在本机运行。建议核实来源或先移入隔离区。".to_string()
            } else {
                "Downloads and pipes a remote script directly into a shell. Verify the source or quarantine this skill first.".to_string()
            },
            agents: vec![item.agent_display.to_string()],
            impact_text: if zh { "高风险" } else { "High risk" }.to_string(),
            impact_tone: "risk".to_string(),
            score_gain: 8,
            token_save: item.skill.meta_tokens,
            affected_skill_ids: vec![item.skill_id.clone()],
            target_paths: vec![path_str.clone()],
            tech_detail: if zh {
                format!(
                    "规则: SEC-02\n路径: {}\n命中片段:\n- {}",
                    path_str,
                    item.skill.pipe_exec_hits.join("\n- ")
                )
            } else {
                format!(
                    "Rule: SEC-02\nPath: {}\nMatched snippets:\n- {}",
                    path_str,
                    item.skill.pipe_exec_hits.join("\n- ")
                )
            },
            diagram: None,
            primary_action: PrescriptionAction {
                action_type: "quarantine".to_string(),
                label: if zh { "移入隔离区" } else { "Quarantine" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str.clone()],
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "reveal".to_string(),
                label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str],
            }),
        });
    }

    // -----------------------------------------------------------------------
    // SEC-03: Unpinned dynamic MCP runners (npx -y / uvx without version)
    // -----------------------------------------------------------------------
    for ag in inputs {
        let mut unpinned_by_file: BTreeMap<PathBuf, Vec<(String, String)>> = BTreeMap::new();
        for mcp in &ag.mcp_servers {
            if mcp.unpinned_dynamic {
                let pkg = mcp
                    .unpinned_package
                    .clone()
                    .unwrap_or_else(|| mcp.command.clone());
                unpinned_by_file
                    .entry(mcp.config_path.clone())
                    .or_default()
                    .push((mcp.name.clone(), pkg));
            }
        }
        for (config_path, entries) in unpinned_by_file {
            let path_str = config_path.display().to_string();
            let first_pkg = &entries[0].1;
            let detail_lines: Vec<String> = entries
                .iter()
                .map(|(srv, pkg)| {
                    if zh {
                        format!("- MCP {}: 未锁定动态包 `{}`", srv, pkg)
                    } else {
                        format!("- MCP {}: unpinned package `{}`", srv, pkg)
                    }
                })
                .collect();
            let copy_hint = if zh {
                format!(
                    "建议在 {} 中将 `{}` 改为锁定明确版本号（例如 {}@x.y.z 或 ==x.y.z），防止远程包静默漂移。",
                    path_str, first_pkg, first_pkg
                )
            } else {
                format!(
                    "Pin `{}` to an explicit version (e.g. {}@x.y.z or ==x.y.z) in {} to prevent unexpected upstream updates.",
                    first_pkg, first_pkg, path_str
                )
            };
            prescriptions.push(PrescriptionItem {
                id: format!(
                    "rx-sec03-{}-{}",
                    ag.id,
                    sha256_short_hex(path_str.as_bytes())
                ),
                rule_id: "SEC-03".to_string(),
                category: "danger".to_string(),
                severity: "medium".to_string(),
                kind_label: if zh { "安全" } else { "Security" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!(
                        "{} 有 {} 个 MCP 未锁定包版本（{}）",
                        ag.display_name,
                        entries.len(),
                        first_pkg
                    )
                } else {
                    format!(
                        "{} unpinned MCP {} in {} ({})",
                        entries.len(),
                        if entries.len() == 1 { "package" } else { "packages" },
                        ag.display_name,
                        first_pkg
                    )
                },
                eli5: if zh {
                    "未锁定版本会在启动时自动拉取远端最新版，建议固定具体版本号以防上游意外变更。".to_string()
                } else {
                    "Unpinned runners fetch the latest remote package on startup. Pin an exact version to prevent silent supply-chain changes.".to_string()
                },
                agents: vec![ag.display_name.to_string()],
                impact_text: if zh { "中风险" } else { "Medium risk" }.to_string(),
                impact_tone: "risk".to_string(),
                score_gain: 4,
                token_save: 0,
                affected_skill_ids: Vec::new(),
                target_paths: vec![path_str.clone()],
                tech_detail: if zh {
                    format!("规则: SEC-03\n文件: {}\n{}", path_str, detail_lines.join("\n"))
                } else {
                    format!("Rule: SEC-03\nFile: {}\n{}", path_str, detail_lines.join("\n"))
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "显示文件" } else { "Reveal File" }.to_string(),
                    copy_text: None,
                    target_paths: vec![path_str],
                },
                secondary_action: Some(PrescriptionAction {
                    action_type: "copy".to_string(),
                    label: if zh { "复制建议" } else { "Copy Fix" }.to_string(),
                    copy_text: Some(copy_hint),
                    target_paths: Vec::new(),
                }),
            });
        }
    }

    // -----------------------------------------------------------------------
    // SEC-04: Destructive shell command patterns in Skills
    // -----------------------------------------------------------------------
    for item in &all_skills {
        if item.skill.destructive_cmd_hits.is_empty() {
            continue;
        }
        let path_str = item.skill.path.display().to_string();
        let is_managed_official = matches!(
            item.skill.source_tier,
            SkillSourceTier::Plugin | SkillSourceTier::Builtin
        );
        if is_managed_official {
            prescriptions.push(PrescriptionItem {
                id: format!("rx-sec04-{}", item.skill_id),
                rule_id: "SEC-04".to_string(),
                category: "danger".to_string(),
                severity: "info".to_string(),
                kind_label: if zh { "提示" } else { "Notice" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!(
                        "{} 官方插件 {} 文档含系统级命令示例",
                        item.agent_display, item.skill.name
                    )
                } else {
                    format!(
                        "Official {} plugin {} references system shell commands",
                        item.agent_display, item.skill.name
                    )
                },
                eli5: if zh {
                    "该项由宿主官方插件维护，文档中提及强删或改权命令；请勿直接移入隔离区，可打开原文核查。".to_string()
                } else {
                    "Maintained by an official host plugin and protected from quarantine. Inspect the file directly if you want to verify the command context.".to_string()
                },
                agents: vec![item.agent_display.to_string()],
                impact_text: if zh { "官方插件" } else { "Official plugin" }.to_string(),
                impact_tone: "upgrade".to_string(),
                score_gain: 1,
                token_save: 0,
                affected_skill_ids: Vec::new(),
                target_paths: vec![path_str.clone()],
                tech_detail: if zh {
                    format!(
                        "规则: SEC-04（官方插件只读提示，保护不隔离）\n路径: {}\n命中片段:\n- {}",
                        path_str,
                        item.skill.destructive_cmd_hits.join("\n- ")
                    )
                } else {
                    format!(
                        "Rule: SEC-04 (Official plugin — read-only notice, protected from quarantine)\nPath: {}\nMatched snippets:\n- {}",
                        path_str,
                        item.skill.destructive_cmd_hits.join("\n- ")
                    )
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                    copy_text: None,
                    target_paths: vec![path_str],
                },
                secondary_action: None,
            });
            continue;
        }
        prescriptions.push(PrescriptionItem {
            id: format!("rx-sec04-{}", item.skill_id),
            rule_id: "SEC-04".to_string(),
            category: "danger".to_string(),
            severity: "medium".to_string(),
            kind_label: if zh { "安全" } else { "Security" }.to_string(),
            source: "static_rule".to_string(),
            title: if zh {
                format!("{} 技能 {} 含高危系统命令", item.agent_display, item.skill.name)
            } else {
                format!("Destructive shell command in {} skill {}", item.agent_display, item.skill.name)
            },
            eli5: if zh {
                "包含强删目录或修改系统权限的命令，误触发可能影响本地文件。建议核查后再保留，或先停用。".to_string()
            } else {
                "Contains recursive delete or permission-changing shell commands that could harm local files if mis-triggered. Review or quarantine it.".to_string()
            },
            agents: vec![item.agent_display.to_string()],
            impact_text: if zh { "中风险" } else { "Medium risk" }.to_string(),
            impact_tone: "risk".to_string(),
            score_gain: 5,
            token_save: item.skill.meta_tokens,
            affected_skill_ids: vec![item.skill_id.clone()],
            target_paths: vec![path_str.clone()],
            tech_detail: if zh {
                format!(
                    "规则: SEC-04\n路径: {}\n命中片段:\n- {}",
                    path_str,
                    item.skill.destructive_cmd_hits.join("\n- ")
                )
            } else {
                format!(
                    "Rule: SEC-04\nPath: {}\nMatched snippets:\n- {}",
                    path_str,
                    item.skill.destructive_cmd_hits.join("\n- ")
                )
            },
            diagram: None,
            primary_action: PrescriptionAction {
                action_type: "quarantine".to_string(),
                label: if zh { "移入隔离区" } else { "Quarantine" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str.clone()],
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "reveal".to_string(),
                label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str],
            }),
        });
    }

    // -----------------------------------------------------------------------
    // UPG-02: Loose User copies superseded by same-agent installed Plugin/Builtin
    // (Strictly scoped per-agent so a plugin in Agent A never deletes Agent B's only copy)
    // -----------------------------------------------------------------------
    let mut upg02_covered: HashSet<String> = HashSet::new();

    // Case A: Curated vendor groups where the SAME agent already has a local Plugin/Builtin
    for entry in &catalog.upgrades {
        let match_set: HashSet<String> = entry
            .match_names
            .iter()
            .map(|n| n.to_ascii_lowercase())
            .collect();

        let plugin_hint = entry
            .official_plugin_hint
            .as_deref()
            .map(|h| h.to_ascii_lowercase());

        let local_officials: Vec<&IndexedSkill<'_>> = all_skills
            .iter()
            .filter(|item| {
                matches!(
                    item.skill.source_tier,
                    SkillSourceTier::Plugin | SkillSourceTier::Builtin
                ) && (match_set.contains(&item.skill.name.to_ascii_lowercase())
                    || match_set.contains(&item.skill.dir_name.to_ascii_lowercase())
                    || plugin_hint
                        .as_deref()
                        .map(|h| {
                            !h.is_empty()
                                && item
                                    .skill
                                    .path
                                    .to_string_lossy()
                                    .to_ascii_lowercase()
                                    .contains(h)
                        })
                        .unwrap_or(false))
            })
            .collect();

        if local_officials.is_empty() {
            continue;
        }

        let official_agent_ids: HashSet<&str> = local_officials
            .iter()
            .map(|i| i.skill.agent_id.as_str())
            .collect();

        let matched_loose: Vec<&IndexedSkill<'_>> = all_skills
            .iter()
            .filter(|item| {
                item.skill.source_tier == SkillSourceTier::User
                    && official_agent_ids.contains(item.skill.agent_id.as_str())
                    && !upg02_covered.contains(&item.skill_id)
                    && (match_set.contains(&item.skill.name.to_ascii_lowercase())
                        || match_set.contains(&item.skill.dir_name.to_ascii_lowercase()))
            })
            .collect();

        if matched_loose.is_empty() {
            continue;
        }

        let count = matched_loose.len();
        let total_tok: i64 = matched_loose.iter().map(|i| i.skill.meta_tokens).sum();
        let loose_bytes: i64 = matched_loose.iter().map(|i| i.skill.body_bytes).sum();
        let matched_agent_ids: HashSet<&str> = matched_loose
            .iter()
            .map(|i| i.skill.agent_id.as_str())
            .collect();
        let official_bytes: i64 = local_officials
            .iter()
            .filter(|i| matched_agent_ids.contains(i.skill.agent_id.as_str()))
            .map(|i| i.skill.body_bytes)
            .max()
            .unwrap_or(0);
        let affected_ids: Vec<String> = matched_loose.iter().map(|i| i.skill_id.clone()).collect();
        let target_paths: Vec<String> = matched_loose
            .iter()
            .map(|i| i.skill.path.display().to_string())
            .collect();
        let agents_unique = unique_strings(
            matched_loose
                .iter()
                .map(|i| i.agent_display.to_string()),
        );

        for sid in &affected_ids {
            upg02_covered.insert(sid.clone());
        }

        let official_name = entry.official_name_for(locale);
        let action_label = if zh {
            if count > 1 {
                format!("停用 {} 项", count)
            } else {
                "停用旧副本".to_string()
            }
        } else if count > 1 {
            format!("Disable {} copies", count)
        } else {
            "Disable old copy".to_string()
        };
        let detail_paths: Vec<String> = matched_loose
            .iter()
            .map(|i| format!("- [{}] {}", i.agent_display, i.skill.path.display()))
            .collect();

        prescriptions.push(PrescriptionItem {
            id: format!("rx-upg02-curated-{}", entry.id),
            rule_id: "UPG-02".to_string(),
            category: "upgrade".to_string(),
            severity: "medium".to_string(),
            kind_label: if zh { "升级" } else { "Upgrade" }.to_string(),
            source: "curated_upgrade".to_string(),
            title: if zh {
                format!(
                    "{} 有 {} 份旧副本，已装 {}",
                    entry.vendor, count, official_name
                )
            } else {
                format!(
                    "{} loose {} {} already covered by {}",
                    count,
                    entry.vendor,
                    if count == 1 { "copy" } else { "copies" },
                    official_name
                )
            },
            eli5: if zh {
                format!(
                    "{} 已装官方自动维护版，停用这 {} 份手动拷贝可避免版本过时，每轮省 {} Token。",
                    agents_unique.join("、"),
                    count,
                    format_tokens(total_tok)
                )
            } else {
                format!(
                    "{} already has the maintained official plugin. Disabling {} saves {} tokens per turn and prevents stale overrides.",
                    agents_unique.join(", "),
                    if count == 1 {
                        "this manual copy".to_string()
                    } else {
                        format!("these {} manual copies", count)
                    },
                    format_tokens(total_tok)
                )
            },
            agents: agents_unique,
            impact_text: if zh {
                format!("省 {} tok", format_tokens(total_tok))
            } else {
                format!("Save {} tok", format_tokens(total_tok))
            },
            impact_tone: "upgrade".to_string(),
            score_gain: if count >= 3 { 8 } else { 6 },
            token_save: total_tok,
            affected_skill_ids: affected_ids,
            target_paths: target_paths.clone(),
            tech_detail: if zh {
                format!(
                    "规则: UPG-02（同 AI Agent 已安装官方插件 {}）\n待停用副本:\n{}\n停用后移至 ~/.agentsense/quarantine/，随时可还原",
                    official_name,
                    detail_paths.join("\n")
                )
            } else {
                format!(
                    "Rule: UPG-02 (Official plugin {} installed in same agent)\nCopies to disable:\n{}\nMoves atomically to ~/.agentsense/quarantine/ with instant restore.",
                    official_name,
                    detail_paths.join("\n")
                )
            },
            diagram: Some(UpgradeDiagram {
                grid_compact: count >= 3,
                left_label: if zh {
                    format!("旧副本 {} 项 · {}", count, format_kb(loose_bytes))
                } else {
                    format!(
                        "{} old {} · {}",
                        count,
                        if count == 1 { "copy" } else { "copies" },
                        format_kb(loose_bytes)
                    )
                },
                right_title: official_name.to_string(),
                right_meta: if zh {
                    format!("{} · 官方维护", format_kb(official_bytes))
                } else {
                    format!("{} · Official", format_kb(official_bytes))
                },
            }),
            primary_action: PrescriptionAction {
                action_type: "quarantine".to_string(),
                label: action_label,
                copy_text: None,
                target_paths: target_paths.clone(),
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "reveal".to_string(),
                label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                copy_text: None,
                target_paths: target_paths.into_iter().take(1).collect(),
            }),
        });
    }

    // Case B: Direct same-name loose User skill vs SAME-AGENT Plugin/Builtin not covered above
    let mut direct_upg02: BTreeMap<(String, String), Vec<&IndexedSkill<'_>>> = BTreeMap::new();
    for item in &all_skills {
        if item.skill.source_tier != SkillSourceTier::User
            || upg02_covered.contains(&item.skill_id)
        {
            continue;
        }
        let key = (
            item.skill.agent_id.clone(),
            item.skill.name.to_ascii_lowercase(),
        );
        if official_by_agent_and_name.contains_key(&key) {
            direct_upg02.entry(key).or_default().push(item);
        }
    }

    for ((agent_id, name_key), loose_items) in direct_upg02 {
        let officials = &official_by_agent_and_name[&(agent_id.clone(), name_key.clone())];
        let count = loose_items.len();
        let display_skill_name = loose_items[0].skill.name.clone();
        let total_tok: i64 = loose_items.iter().map(|i| i.skill.meta_tokens).sum();
        let affected_ids: Vec<String> = loose_items.iter().map(|i| i.skill_id.clone()).collect();
        let target_paths: Vec<String> = loose_items
            .iter()
            .map(|i| i.skill.path.display().to_string())
            .collect();
        let agents_unique = unique_strings(
            loose_items
                .iter()
                .map(|i| i.agent_display.to_string()),
        );

        for sid in &affected_ids {
            upg02_covered.insert(sid.clone());
        }

        prescriptions.push(PrescriptionItem {
            id: format!(
                "rx-upg02-same-{}",
                sha256_short_hex(format!("{}::{}", agent_id, name_key).as_bytes())
            ),
            rule_id: "UPG-02".to_string(),
            category: "upgrade".to_string(),
            severity: "medium".to_string(),
            kind_label: if zh { "升级" } else { "Upgrade" }.to_string(),
            source: "curated_upgrade".to_string(),
            title: if zh {
                format!(
                    "{} 已有 {} 插件版，无需保留旧副本",
                    display_skill_name, officials[0].agent_display
                )
            } else {
                format!(
                    "{} is already provided by a {} plugin",
                    display_skill_name, officials[0].agent_display
                )
            },
            eli5: if zh {
                format!(
                    "{} 已通过插件提供 {}，停用用户目录里这 {} 份手动副本后每轮可省 {} Token。",
                    officials[0].agent_display,
                    display_skill_name,
                    count,
                    format_tokens(total_tok)
                )
            } else {
                format!(
                    "{} already ships {} via its plugin system. Disabling {} manual {} saves {} tokens per turn.",
                    officials[0].agent_display,
                    display_skill_name,
                    count,
                    if count == 1 { "copy" } else { "copies" },
                    format_tokens(total_tok)
                )
            },
            agents: agents_unique,
            impact_text: if zh {
                format!("省 {} tok", format_tokens(total_tok))
            } else {
                format!("Save {} tok", format_tokens(total_tok))
            },
            impact_tone: "upgrade".to_string(),
            score_gain: 6,
            token_save: total_tok,
            affected_skill_ids: affected_ids,
            target_paths: target_paths.clone(),
            tech_detail: if zh {
                format!(
                    "规则: UPG-02（同 AI Agent 已有插件版）\n插件路径: {}\n副本路径: {}",
                    officials[0].skill.path.display(),
                    target_paths.join(", ")
                )
            } else {
                format!(
                    "Rule: UPG-02 (Same-agent plugin installed)\nPlugin path: {}\nManual copy path: {}",
                    officials[0].skill.path.display(),
                    target_paths.join(", ")
                )
            },
            diagram: Some(UpgradeDiagram {
                grid_compact: count >= 3,
                left_label: if zh {
                    format!("手动副本 {} ({} 份)", display_skill_name, count)
                } else {
                    format!(
                        "Manual {} ({} {})",
                        display_skill_name,
                        count,
                        if count == 1 { "copy" } else { "copies" }
                    )
                },
                right_title: if zh {
                    format!("{} · 插件版", officials[0].agent_display)
                } else {
                    format!("{} · Plugin", officials[0].agent_display)
                },
                right_meta: format_kb(officials[0].skill.body_bytes),
            }),
            primary_action: PrescriptionAction {
                action_type: "quarantine".to_string(),
                label: if zh {
                    if count > 1 {
                        format!("停用 {} 项", count)
                    } else {
                        "停用旧副本".to_string()
                    }
                } else if count > 1 {
                    format!("Disable {} copies", count)
                } else {
                    "Disable old copy".to_string()
                },
                copy_text: None,
                target_paths: target_paths.clone(),
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "reveal".to_string(),
                label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                copy_text: None,
                target_paths: target_paths.into_iter().take(1).collect(),
            }),
        });
    }

    // -----------------------------------------------------------------------
    // UPG-01: Loose User skills matching curated catalog without local plugin
    // -----------------------------------------------------------------------
    let mut upg01_covered: HashSet<String> = HashSet::new();
    for entry in &catalog.upgrades {
        let match_set: HashSet<String> = entry
            .match_names
            .iter()
            .map(|n| n.to_ascii_lowercase())
            .collect();

        let matched: Vec<&IndexedSkill<'_>> = all_skills
            .iter()
            .filter(|item| {
                item.skill.source_tier == SkillSourceTier::User
                    && !upg02_covered.contains(&item.skill_id)
                    && !upg01_covered.contains(&item.skill_id)
                    && (match_set.contains(&item.skill.name.to_ascii_lowercase())
                        || match_set.contains(&item.skill.dir_name.to_ascii_lowercase()))
            })
            .collect();

        if matched.is_empty() {
            continue;
        }

        let official_name = entry.official_name_for(locale);
        let cmds_map = entry.install_commands_for(locale);
        let install_cmd = matched
            .iter()
            .find_map(|m| cmds_map.get(&m.skill.agent_id))
            .or_else(|| cmds_map.get("default"))
            .or_else(|| {
                matched
                    .iter()
                    .find_map(|m| entry.install_commands.get(&m.skill.agent_id))
                    .or_else(|| entry.install_commands.get("default"))
            })
            .cloned()
            .unwrap_or_else(|| {
                if zh {
                    format!("参考 {} 官方文档升级 {}", entry.vendor, official_name)
                } else {
                    format!("See {} docs to install {}", entry.vendor, official_name)
                }
            });

        let total_tok: i64 = matched.iter().map(|i| i.skill.meta_tokens).sum();
        let affected_ids: Vec<String> = matched.iter().map(|i| i.skill_id.clone()).collect();
        let target_paths: Vec<String> = matched
            .iter()
            .map(|i| i.skill.path.display().to_string())
            .collect();
        let agents_unique = unique_strings(matched.iter().map(|i| i.agent_display.to_string()));
        let skill_names = unique_strings(matched.iter().map(|i| i.skill.name.clone()));
        let title_skills = if skill_names.len() > 3 {
            if zh {
                format!("{} 等 {} 项", skill_names[..2].join("、"), matched.len())
            } else {
                format!("{} (+{} more)", skill_names[..2].join(", "), matched.len() - 2)
            }
        } else if zh {
            skill_names.join("、")
        } else {
            skill_names.join(", ")
        };
        let diagram_left = if skill_names.len() > 3 {
            if zh {
                format!("旧版 {} 项", matched.len())
            } else {
                format!("{} legacy skills", matched.len())
            }
        } else if zh {
            format!("旧版 {}", skill_names.join(", "))
        } else {
            format!("Legacy {}", skill_names.join(", "))
        };

        for sid in &affected_ids {
            upg01_covered.insert(sid.clone());
        }

        let eli5 = entry
            .reason_eli5_for(locale)
            .trim()
            .trim_start_matches("大白话：")
            .trim_start_matches("大白话:")
            .trim()
            .to_string();

        prescriptions.push(PrescriptionItem {
            id: format!("rx-upg01-{}", entry.id),
            rule_id: "UPG-01".to_string(),
            category: "upgrade".to_string(),
            severity: "medium".to_string(),
            kind_label: if zh { "升级" } else { "Upgrade" }.to_string(),
            source: "curated_upgrade".to_string(),
            title: if zh {
                format!("{} 可替换为 {}", title_skills, official_name)
            } else {
                format!("Upgrade {} to {}", title_skills, official_name)
            },
            eli5,
            agents: agents_unique,
            impact_text: if zh { "官方维护" } else { "Official" }.to_string(),
            impact_tone: "upgrade".to_string(),
            score_gain: 3,
            token_save: total_tok,
            affected_skill_ids: affected_ids,
            target_paths: target_paths.clone(),
            tech_detail: if zh {
                format!(
                    "规则: UPG-01（规则表 v{}）\n旧路径: {}\n安装命令: {}{}",
                    catalog.version,
                    target_paths.join(", "),
                    install_cmd,
                    entry
                        .docs_url
                        .as_deref()
                        .map(|url| format!("\n文档: {}", url))
                        .unwrap_or_default()
                )
            } else {
                format!(
                    "Rule: UPG-01 (Registry v{})\nLegacy paths: {}\nInstall command: {}{}",
                    catalog.version,
                    target_paths.join(", "),
                    install_cmd,
                    entry
                        .docs_url
                        .as_deref()
                        .map(|url| format!("\nDocs: {}", url))
                        .unwrap_or_default()
                )
            },
            diagram: Some(UpgradeDiagram {
                grid_compact: matched.len() >= 3,
                left_label: diagram_left,
                right_title: official_name.to_string(),
                right_meta: if zh {
                    format!("{} 官方维护", entry.vendor)
                } else {
                    format!("Official by {}", entry.vendor)
                },
            }),
            primary_action: PrescriptionAction {
                action_type: "copy".to_string(),
                label: if zh { "复制命令" } else { "Copy Command" }.to_string(),
                copy_text: Some(install_cmd),
                target_paths: Vec::new(),
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "quarantine".to_string(),
                label: if zh { "停用旧版" } else { "Disable Old" }.to_string(),
                copy_text: None,
                target_paths,
            }),
        });
    }

    // -----------------------------------------------------------------------
    // RED-01 (drift) & RED-02 (identical) physical duplicate skills
    // -----------------------------------------------------------------------
    let mut non_symlink_by_name: BTreeMap<String, Vec<&IndexedSkill<'_>>> = BTreeMap::new();
    for item in &all_skills {
        if item.skill.is_symlink
            || upg02_covered.contains(&item.skill_id)
            || upg01_covered.contains(&item.skill_id)
        {
            continue;
        }
        non_symlink_by_name
            .entry(item.skill.name.to_ascii_lowercase())
            .or_default()
            .push(item);
    }

    for (name_key, group) in non_symlink_by_name {
        // Deduplicate by canonical resolved path so two aliases to the exact same directory don't trigger
        let mut distinct_physical: Vec<&IndexedSkill<'_>> = Vec::new();
        let mut seen_phys: HashSet<PathBuf> = HashSet::new();
        for item in group {
            let phys = item
                .skill
                .resolved_path
                .clone()
                .unwrap_or_else(|| item.skill.path.clone());
            if seen_phys.insert(phys) {
                distinct_physical.push(item);
            }
        }
        if distinct_physical.len() < 2 {
            continue;
        }

        // Choose canonical keeper: Plugin > Builtin > Shared > User, larger body_bytes, smallest path
        distinct_physical.sort_by(|a, b| {
            tier_priority(b.skill.source_tier)
                .cmp(&tier_priority(a.skill.source_tier))
                .then_with(|| b.skill.body_bytes.cmp(&a.skill.body_bytes))
                .then_with(|| a.skill.path.cmp(&b.skill.path))
        });

        let keeper = distinct_physical[0];
        let redundant: Vec<&IndexedSkill<'_>> = distinct_physical[1..]
            .iter()
            .copied()
            .filter(|i| i.skill.source_tier == SkillSourceTier::User)
            .collect();
        if redundant.is_empty() {
            continue;
        }

        let hashes: HashSet<&str> = distinct_physical
            .iter()
            .map(|i| i.skill.content_hash.as_str())
            .collect();
        let drifted = hashes.len() >= 2;
        let total_tok: i64 = redundant.iter().map(|i| i.skill.meta_tokens).sum();
        let affected_ids: Vec<String> = redundant.iter().map(|i| i.skill_id.clone()).collect();
        let target_paths: Vec<String> = redundant
            .iter()
            .map(|i| i.skill.path.display().to_string())
            .collect();
        let mut involved: Vec<String> = vec![keeper.agent_display.to_string()];
        involved.extend(redundant.iter().map(|i| i.agent_display.to_string()));

        let detail_lines: Vec<String> = distinct_physical
            .iter()
            .enumerate()
            .map(|(idx, i)| {
                let role = if zh {
                    if idx == 0 { "建议保留" } else { "冗余副本" }
                } else if idx == 0 {
                    "Keep"
                } else {
                    "Redundant"
                };
                format!(
                    "{}. [{}] {} ({}, hash {})",
                    idx + 1,
                    i.agent_display,
                    i.skill.path.display(),
                    role,
                    &i.skill.content_hash
                )
            })
            .collect();

        if drifted {
            prescriptions.push(PrescriptionItem {
                id: format!("rx-red01-{}", sha256_short_hex(name_key.as_bytes())),
                rule_id: "RED-01".to_string(),
                category: "prune".to_string(),
                severity: "medium".to_string(),
                kind_label: if zh { "重复" } else { "Duplicate" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!(
                        "{} 存在 {} 份拷贝且内容已不一致",
                        keeper.skill.name,
                        distinct_physical.len()
                    )
                } else {
                    format!(
                        "{} has {} diverged copies across agents",
                        keeper.skill.name,
                        distinct_physical.len()
                    )
                },
                eli5: if zh {
                    format!(
                        "同一技能在多个工具里各有副本且改动不同步，建议保留 {} 的版本并停用其余副本。",
                        keeper.agent_display
                    )
                } else {
                    format!(
                        "Multiple copies of this skill have drifted out of sync. Keep the {} version and disable the extras.",
                        keeper.agent_display
                    )
                },
                agents: unique_strings(involved),
                impact_text: if zh {
                    format!("省 {} tok", format_tokens(total_tok))
                } else {
                    format!("Save {} tok", format_tokens(total_tok))
                },
                impact_tone: "save".to_string(),
                score_gain: 4,
                token_save: total_tok,
                affected_skill_ids: affected_ids,
                target_paths: target_paths.clone(),
                tech_detail: if zh {
                    format!("规则: RED-01（物理重复且内容哈希不一致）\n{}", detail_lines.join("\n"))
                } else {
                    format!("Rule: RED-01 (Diverged duplicate copies)\n{}", detail_lines.join("\n"))
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "quarantine".to_string(),
                    label: if zh {
                        format!("停用 {} 份旧副本", redundant.len())
                    } else if redundant.len() == 1 {
                        "Disable 1 extra copy".to_string()
                    } else {
                        format!("Disable {} extra copies", redundant.len())
                    },
                    copy_text: None,
                    target_paths: target_paths.clone(),
                },
                secondary_action: Some(PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                    copy_text: None,
                    target_paths: target_paths.into_iter().take(1).collect(),
                }),
            });
        } else {
            prescriptions.push(PrescriptionItem {
                id: format!("rx-red02-{}", sha256_short_hex(name_key.as_bytes())),
                rule_id: "RED-02".to_string(),
                category: "prune".to_string(),
                severity: "info".to_string(),
                kind_label: if zh { "重复" } else { "Duplicate" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!(
                        "{} 在多个 AI Agent 中重复存放了 {} 份",
                        keeper.skill.name,
                        distinct_physical.len()
                    )
                } else {
                    format!(
                        "{} is duplicated {} times across agents",
                        keeper.skill.name,
                        distinct_physical.len()
                    )
                },
                eli5: if zh {
                    "相同技能被复制到了多个工具，每轮都会重复占用上下文。可仅留一份或放进 ~/.agents/skills 共享。".to_string()
                } else {
                    "Identical copies are loaded repeatedly across tools. Keep one copy or share it via ~/.agents/skills.".to_string()
                },
                agents: unique_strings(involved),
                impact_text: if zh {
                    format!("省 {} tok", format_tokens(total_tok))
                } else {
                    format!("Save {} tok", format_tokens(total_tok))
                },
                impact_tone: "save".to_string(),
                score_gain: 2,
                token_save: total_tok,
                affected_skill_ids: affected_ids,
                target_paths: target_paths.clone(),
                tech_detail: if zh {
                    format!("规则: RED-02（物理重复且内容一致）\n{}", detail_lines.join("\n"))
                } else {
                    format!("Rule: RED-02 (Identical duplicate copies)\n{}", detail_lines.join("\n"))
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "quarantine".to_string(),
                    label: if zh {
                        format!("停用 {} 份副本", redundant.len())
                    } else if redundant.len() == 1 {
                        "Disable 1 duplicate".to_string()
                    } else {
                        format!("Disable {} duplicates", redundant.len())
                    },
                    copy_text: None,
                    target_paths: target_paths.clone(),
                },
                secondary_action: Some(PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                    copy_text: None,
                    target_paths: target_paths.into_iter().take(1).collect(),
                }),
            });
        }
    }

    // -----------------------------------------------------------------------
    // TOK-01: Agent always-on token tax > 6,000 tokens/turn
    // -----------------------------------------------------------------------
    for ag in inputs {
        let instr_tok: i64 = ag.instruction_files.iter().map(|f| f.estimated_tokens).sum();
        let skill_tok: i64 = ag.skills.iter().map(|s| s.meta_tokens).sum();
        let mcp_tok: i64 = ag.mcp_servers.iter().map(|m| m.estimated_tokens).sum();
        let total = instr_tok + skill_tok + mcp_tok;
        if total <= AGENT_TOKEN_TAX_THRESHOLD {
            continue;
        }

        let dominant = if skill_tok >= instr_tok && skill_tok >= mcp_tok {
            if zh {
                format!("技能清单税（{} tok）", format_tokens(skill_tok))
            } else {
                format!("skill metadata ({} tok)", format_tokens(skill_tok))
            }
        } else if instr_tok >= mcp_tok {
            if zh {
                format!("常驻指令文件（{} tok）", format_tokens(instr_tok))
            } else {
                format!("instruction files ({} tok)", format_tokens(instr_tok))
            }
        } else if zh {
            format!("MCP 工具估算（{} tok）", format_tokens(mcp_tok))
        } else {
            format!("MCP tool schemas ({} tok)", format_tokens(mcp_tok))
        };

        let reveal_target = ag
            .instruction_files
            .iter()
            .max_by_key(|f| f.estimated_tokens)
            .map(|f| f.path.clone())
            .or_else(|| {
                ag.skills
                    .iter()
                    .max_by_key(|s| s.meta_tokens)
                    .map(|s| s.path.display().to_string())
            })
            .unwrap_or_else(|| ag.display_root.clone());

        prescriptions.push(PrescriptionItem {
            id: format!("rx-tok01-{}", ag.id),
            rule_id: "TOK-01".to_string(),
            category: "prune".to_string(),
            severity: "medium".to_string(),
            kind_label: if zh { "过载" } else { "Heavy" }.to_string(),
            source: "static_rule".to_string(),
            title: if zh {
                format!(
                    "{} 常驻上下文达 {} Token（高于 {} 建议线）",
                    ag.display_name,
                    format_tokens(total),
                    format_tokens(AGENT_TOKEN_TAX_THRESHOLD)
                )
            } else {
                format!(
                    "{} always-on context reaches {} tokens (above {} target)",
                    ag.display_name,
                    format_tokens(total),
                    format_tokens(AGENT_TOKEN_TAX_THRESHOLD)
                )
            },
            eli5: if zh {
                format!(
                    "每轮对话开场开销偏高，主要来自{}。停用低频技能或精简指令文件可明显提速。",
                    dominant
                )
            } else {
                format!(
                    "High baseline cost on every turn, mostly from {}. Trimming unused skills or tightening rules speeds up replies.",
                    dominant
                )
            },
            agents: vec![ag.display_name.clone()],
            impact_text: if zh { "超出阈值" } else { "Over threshold" }.to_string(),
            impact_tone: "save".to_string(),
            score_gain: 3,
            token_save: 0,
            affected_skill_ids: Vec::new(),
            target_paths: vec![reveal_target.clone()],
            tech_detail: if zh {
                format!(
                    "规则: TOK-01（阈值 > {} tok/轮）\n拆分: 指令文件 {} tok + 技能清单 {} tok + MCP 估算 {} tok = {} tok",
                    format_tokens(AGENT_TOKEN_TAX_THRESHOLD),
                    format_tokens(instr_tok),
                    format_tokens(skill_tok),
                    format_tokens(mcp_tok),
                    format_tokens(total)
                )
            } else {
                format!(
                    "Rule: TOK-01 (Threshold > {} tok/turn)\nBreakdown: instructions {} tok + skills {} tok + MCP {} tok = {} tok",
                    format_tokens(AGENT_TOKEN_TAX_THRESHOLD),
                    format_tokens(instr_tok),
                    format_tokens(skill_tok),
                    format_tokens(mcp_tok),
                    format_tokens(total)
                )
            },
            diagram: None,
            primary_action: PrescriptionAction {
                action_type: "reveal".to_string(),
                label: if zh { "显示最大项" } else { "Reveal Largest" }.to_string(),
                copy_text: None,
                target_paths: vec![reveal_target],
            },
            secondary_action: None,
        });
    }

    // -----------------------------------------------------------------------
    // TOK-02: Oversized SKILL.md (> 12 KB)
    // -----------------------------------------------------------------------
    for item in &all_skills {
        if item.skill.source_tier != SkillSourceTier::User
            || item.skill.body_bytes <= BLOAT_SKILL_BYTES
            || upg02_covered.contains(&item.skill_id)
            || upg01_covered.contains(&item.skill_id)
        {
            continue;
        }
        let path_str = item.skill.path.display().to_string();
        prescriptions.push(PrescriptionItem {
            id: format!("rx-tok02-{}", item.skill_id),
            rule_id: "TOK-02".to_string(),
            category: "prune".to_string(),
            severity: "info".to_string(),
            kind_label: if zh { "过长" } else { "Oversized" }.to_string(),
            source: "static_rule".to_string(),
            title: if zh {
                format!(
                    "{} 正文达 {}（超过 12 KB）",
                    item.skill.name,
                    format_kb(item.skill.body_bytes)
                )
            } else {
                format!(
                    "{} SKILL.md is {} (over 12 KB)",
                    item.skill.name,
                    format_kb(item.skill.body_bytes)
                )
            },
            eli5: if zh {
                "触发后会占用较多上下文并拖慢回复，不常用可先移入隔离区，需要时随时还原。".to_string()
            } else {
                "Loads a large prompt body whenever triggered. Quarantine it if rarely used—you can restore it anytime.".to_string()
            },
            agents: vec![item.agent_display.to_string()],
            impact_text: if zh {
                format!("省 {} tok", format_tokens(item.skill.meta_tokens))
            } else {
                format!("Save {} tok", format_tokens(item.skill.meta_tokens))
            },
            impact_tone: "save".to_string(),
            score_gain: 2,
            token_save: item.skill.meta_tokens,
            affected_skill_ids: vec![item.skill_id.clone()],
            target_paths: vec![path_str.clone()],
            tech_detail: if zh {
                format!(
                    "规则: TOK-02（SKILL.md > 12 KB）\n路径: {}/SKILL.md ({} bytes)",
                    path_str, item.skill.body_bytes
                )
            } else {
                format!(
                    "Rule: TOK-02 (SKILL.md > 12 KB)\nPath: {}/SKILL.md ({} bytes)",
                    path_str, item.skill.body_bytes
                )
            },
            diagram: None,
            primary_action: PrescriptionAction {
                action_type: "quarantine".to_string(),
                label: if zh { "移入隔离区" } else { "Quarantine" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str.clone()],
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "reveal".to_string(),
                label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str],
            }),
        });
    }

    // -----------------------------------------------------------------------
    // HLT-01: Directory name vs frontmatter name mismatch
    // -----------------------------------------------------------------------
    for item in &all_skills {
        if item.skill.source_tier != SkillSourceTier::User {
            continue;
        }
        if item.skill.dir_name.is_empty()
            || item.skill.name.is_empty()
            || item.skill.dir_name.eq_ignore_ascii_case(&item.skill.name)
        {
            continue;
        }
        let path_str = item.skill.path.display().to_string();
        let cmd_hint = if zh {
            format!(
                "目录名: {} | 声明触发名: {}（如 Codex: ${} / Claude: /{}）",
                item.skill.dir_name, item.skill.name, item.skill.name, item.skill.dir_name
            )
        } else {
            format!(
                "Directory: {} | Frontmatter name: {} (e.g. Codex: ${} / Claude: /{})",
                item.skill.dir_name, item.skill.name, item.skill.name, item.skill.dir_name
            )
        };
        prescriptions.push(PrescriptionItem {
            id: format!("rx-hlt01-{}", item.skill_id),
            rule_id: "HLT-01".to_string(),
            category: "prune".to_string(),
            severity: "info".to_string(),
            kind_label: if zh { "命名" } else { "Naming" }.to_string(),
            source: "static_rule".to_string(),
            title: if zh {
                format!(
                    "目录名 {} 与声明名 {} 不一致",
                    item.skill.dir_name, item.skill.name
                )
            } else {
                format!(
                    "Folder {} does not match declared name {}",
                    item.skill.dir_name, item.skill.name
                )
            },
            eli5: if zh {
                format!(
                    "文件夹名为 {}，但文件内声明为 {}，不同 AI Agent 识别规则不同，可能导致命令无法触发。",
                    item.skill.dir_name, item.skill.name
                )
            } else {
                format!(
                    "The folder is named {}, while SKILL.md declares {}. Agents resolve these differently, so triggers may fail.",
                    item.skill.dir_name, item.skill.name
                )
            },
            agents: vec![item.agent_display.to_string()],
            impact_text: if zh { "命名冲突" } else { "Name mismatch" }.to_string(),
            impact_tone: "save".to_string(),
            score_gain: 2,
            token_save: item.skill.meta_tokens,
            affected_skill_ids: vec![item.skill_id.clone()],
            target_paths: vec![path_str.clone()],
            tech_detail: if zh {
                format!(
                    "规则: HLT-01\n目录: {}\n目录名: {}\n声明 name: {}",
                    path_str, item.skill.dir_name, item.skill.name
                )
            } else {
                format!(
                    "Rule: HLT-01\nPath: {}\nFolder: {}\nDeclared name: {}",
                    path_str, item.skill.dir_name, item.skill.name
                )
            },
            diagram: None,
            primary_action: PrescriptionAction {
                action_type: "copy".to_string(),
                label: if zh { "复制触发名" } else { "Copy Names" }.to_string(),
                copy_text: Some(cmd_hint),
                target_paths: Vec::new(),
            },
            secondary_action: Some(PrescriptionAction {
                action_type: "quarantine".to_string(),
                label: if zh { "停用" } else { "Disable" }.to_string(),
                copy_text: None,
                target_paths: vec![path_str],
            }),
        });
    }

    // -----------------------------------------------------------------------
    // HLT-02: Broken symlinks, empty shell skill dirs, and corrupt MCP configs
    // -----------------------------------------------------------------------
    for ag in inputs {
        if !ag.anomalies.is_empty() {
            let mut paths = Vec::new();
            let mut lines = Vec::new();
            let mut broken_count = 0usize;
            let mut missing_count = 0usize;
            for anomaly in &ag.anomalies {
                match anomaly {
                    SkillDirAnomaly::BrokenSymlink { path, dir_name } => {
                        broken_count += 1;
                        let p = path.display().to_string();
                        if zh {
                            lines.push(format!("- 失效软链 {}: {}", dir_name, p));
                        } else {
                            lines.push(format!("- Broken symlink {}: {}", dir_name, p));
                        }
                        paths.push(p);
                    }
                    SkillDirAnomaly::MissingSkillMd { path, dir_name } => {
                        missing_count += 1;
                        let p = path.display().to_string();
                        if zh {
                            lines.push(format!("- 缺 SKILL.md 空壳目录 {}: {}", dir_name, p));
                        } else {
                            lines.push(format!("- Missing SKILL.md folder {}: {}", dir_name, p));
                        }
                        paths.push(p);
                    }
                }
            }
            prescriptions.push(PrescriptionItem {
                id: format!("rx-hlt02-dir-{}", ag.id),
                rule_id: "HLT-02".to_string(),
                category: "danger".to_string(),
                severity: "medium".to_string(),
                kind_label: if zh { "异常" } else { "Health" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!(
                        "{} 有 {} 处失效链接或空技能目录",
                        ag.display_name,
                        ag.anomalies.len()
                    )
                } else {
                    format!(
                        "{} broken {} or empty skill {} in {}",
                        ag.anomalies.len(),
                        if broken_count == 1 { "symlink" } else { "symlinks" },
                        if missing_count == 1 { "folder" } else { "folders" },
                        ag.display_name
                    )
                },
                eli5: if zh {
                    format!(
                        "发现 {} 处失效软链和 {} 个缺少 SKILL.md 的空目录，移入隔离区可避免启动扫描干扰。",
                        broken_count, missing_count
                    )
                } else {
                    format!(
                        "Found {} broken {} and {} {} missing SKILL.md. Quarantine them to keep startup scans clean.",
                        broken_count,
                        if broken_count == 1 { "symlink" } else { "symlinks" },
                        missing_count,
                        if missing_count == 1 { "folder" } else { "folders" }
                    )
                },
                agents: vec![ag.display_name.clone()],
                impact_text: if zh { "中风险" } else { "Medium risk" }.to_string(),
                impact_tone: "risk".to_string(),
                score_gain: 3,
                token_save: 0,
                affected_skill_ids: Vec::new(),
                target_paths: paths.clone(),
                tech_detail: if zh {
                    format!("规则: HLT-02\n{}", lines.join("\n"))
                } else {
                    format!("Rule: HLT-02\n{}", lines.join("\n"))
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "quarantine".to_string(),
                    label: if zh { "清理目录" } else { "Clean Up" }.to_string(),
                    copy_text: None,
                    target_paths: paths.clone(),
                },
                secondary_action: Some(PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "打开位置" } else { "Reveal" }.to_string(),
                    copy_text: None,
                    target_paths: paths.into_iter().take(1).collect(),
                }),
            });
        }

        for err in &ag.mcp_errors {
            let path_str = err.path.display().to_string();
            scan_errors.push(CheckupError {
                agent_id: ag.id.clone(),
                path: path_str.clone(),
                message: err.error.clone(),
            });
            prescriptions.push(PrescriptionItem {
                id: format!(
                    "rx-hlt02-mcp-{}-{}",
                    ag.id,
                    sha256_short_hex(path_str.as_bytes())
                ),
                rule_id: "HLT-02".to_string(),
                category: "danger".to_string(),
                severity: "medium".to_string(),
                kind_label: if zh { "异常" } else { "Health" }.to_string(),
                source: "static_rule".to_string(),
                title: if zh {
                    format!("{} 的 MCP 配置文件格式有误", ag.display_name)
                } else {
                    format!("Malformed MCP config in {}", ag.display_name)
                },
                eli5: if zh {
                    "配置文件存在 JSON/TOML 语法错误导致无法读取，打开修正格式后重新扫描即可。".to_string()
                } else {
                    "This JSON/TOML config has a syntax error and cannot be loaded. Open the file, fix the syntax, and rescan.".to_string()
                },
                agents: vec![ag.display_name.clone()],
                impact_text: if zh { "中风险" } else { "Medium risk" }.to_string(),
                impact_tone: "risk".to_string(),
                score_gain: 3,
                token_save: 0,
                affected_skill_ids: Vec::new(),
                target_paths: vec![path_str.clone()],
                tech_detail: if zh {
                    format!("规则: HLT-02\n文件: {}\n解析错误: {}", path_str, err.error)
                } else {
                    format!("Rule: HLT-02\nFile: {}\nParse error: {}", path_str, err.error)
                },
                diagram: None,
                primary_action: PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "显示文件" } else { "Reveal File" }.to_string(),
                    copy_text: None,
                    target_paths: vec![path_str],
                },
                secondary_action: None,
            });
        }
    }

    // -----------------------------------------------------------------------
    // Deterministic sorting + SSOT single-owner skill claim (zero double-counting)
    // -----------------------------------------------------------------------
    prescriptions.sort_by(|a, b| {
        category_rank(&a.category)
            .cmp(&category_rank(&b.category))
            .then_with(|| severity_rank(&a.severity).cmp(&severity_rank(&b.severity)))
            .then_with(|| b.score_gain.cmp(&a.score_gain))
            .then_with(|| b.token_save.cmp(&a.token_save))
            .then_with(|| a.rule_id.cmp(&b.rule_id))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut claimed_skills: HashMap<String, (String, String)> = HashMap::new();
    for rx in &mut prescriptions {
        if prescription_supports_quarantine(rx) {
            let mut claimed_save = 0i64;
            let note = short_status_note_for_rule(&rx.rule_id, locale).to_string();
            for sid in &rx.affected_skill_ids {
                if !claimed_skills.contains_key(sid) {
                    claimed_skills.insert(sid.clone(), (rx.id.clone(), note.clone()));
                    claimed_save += skill_meta_by_id.get(sid).copied().unwrap_or(0);
                }
            }
            rx.token_save = claimed_save;
            rx.impact_text = format_impact_text(rx, claimed_save, locale);
        } else {
            rx.token_save = 0;
            rx.impact_text = format_impact_text(rx, 0, locale);
        }
    }

    // Build final AgentBill list with SSOT trimmable & prescription_id bindings
    let mut agents: Vec<AgentBill> = inputs
        .iter()
        .map(|ag| {
            let instruction_tokens: i64 = ag
                .instruction_files
                .iter()
                .map(|f| f.estimated_tokens)
                .sum();
            let skill_meta_tokens: i64 = ag.skills.iter().map(|s| s.meta_tokens).sum();
            let mcp_tokens: i64 = ag.mcp_servers.iter().map(|m| m.estimated_tokens).sum();

            let skills: Vec<SkillBillItem> = ag
                .skills
                .iter()
                .map(|skill| {
                    let sid = make_skill_id(skill);
                    let claim = claimed_skills.get(&sid);
                    SkillBillItem {
                        id: sid,
                        agent_id: skill.agent_id.clone(),
                        name: skill.name.clone(),
                        dir_name: skill.dir_name.clone(),
                        description: skill.description.clone(),
                        path: skill.path.display().to_string(),
                        source_tier: tier_str(skill.source_tier).to_string(),
                        scope: skill.scope.clone(),
                        project_name: skill.project_name.clone(),
                        is_symlink: skill.is_symlink,
                        symlink_broken: false,
                        meta_tokens: skill.meta_tokens,
                        body_bytes: skill.body_bytes,
                        content_hash: skill.content_hash.clone(),
                        trimmable: claim.is_some(),
                        status_note: claim
                            .map(|(_, note)| note.clone())
                            .unwrap_or_else(|| default_status_note(skill.source_tier, locale).to_string()),
                        prescription_id: claim.map(|(rx_id, _)| rx_id.clone()),
                    }
                })
                .collect();

            let mcp_servers: Vec<McpBillItem> = ag
                .mcp_servers
                .iter()
                .map(|mcp| McpBillItem {
                    id: make_mcp_id(mcp),
                    agent_id: mcp.agent_id.clone(),
                    name: mcp.name.clone(),
                    config_path: mcp.config_path.display().to_string(),
                    command: mcp.command.clone(),
                    args: mcp.args.clone(),
                    estimated_tokens: mcp.estimated_tokens,
                    has_secret_risk: !mcp.secret_matches.is_empty(),
                    unpinned_dynamic: mcp.unpinned_dynamic,
                })
                .collect();

            AgentBill {
                id: ag.id.clone(),
                display_name: ag.display_name.clone(),
                display_root: ag.display_root.clone(),
                kind: ag.kind.clone(),
                instruction_tokens,
                skill_meta_tokens,
                mcp_tokens,
                mcp_count: mcp_servers.len() as i64,
                skill_count: skills.len() as i64,
                instruction_files: ag.instruction_files.clone(),
                skills,
                mcp_servers,
            }
        })
        .collect();

    agents.sort_by(|a, b| {
        let total_a = a.instruction_tokens + a.skill_meta_tokens + a.mcp_tokens;
        let total_b = b.instruction_tokens + b.skill_meta_tokens + b.mcp_tokens;
        total_b.cmp(&total_a).then_with(|| a.id.cmp(&b.id))
    });

    let total_penalty: i64 = prescriptions.iter().map(|p| p.score_gain).sum();
    // Smooth integer saturating curve (identical formula shared with frontend SSOT metrics.ts):
    // clean (0) => 100, typical clutter (~30) => 70, heavy real host (~140) => 43 instead of flatlining at floor.
    let base_score = if total_penalty <= 0 {
        100
    } else {
        let denom = total_penalty + 45;
        let curved = (75 * total_penalty + denom / 2) / denom;
        (100 - curved).clamp(20, 100)
    };

    AuditOutput {
        base_score,
        agents,
        prescriptions,
        scan_errors,
    }
}

#[cfg(test)]
#[path = "auditor_tests.rs"]
mod auditor_tests;
