// Phase 3 Step 3.3: unified async BYOK client (OpenAI-compatible + Anthropic Messages),
// defense-in-depth redacted payload builder, bilingual prompts, and resilient structured diagnosis parser.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::{Duration, Instant};

use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::contract_generated::{
    ByokConfig, ByokDiagnosisResult, ByokPayloadPreview, ByokTestResult, CheckupReport,
    PrescriptionAction, PrescriptionItem, SaveByokConfigRequest,
};
use crate::i18n::Locale;
use crate::scanner::parsers::{estimate_tokens, scan_text_for_secrets, sha256_short_hex};

const MAX_SKILLS_IN_PAYLOAD: usize = 120;
const MAX_DESC_CHARS: usize = 100;
const MAX_AI_FINDINGS: usize = 8;

#[derive(Debug, Clone)]
pub struct LocalSkillRef {
    pub skill_id: String,
    pub agent_display: String,
    pub name: String,
    pub path: String,
    pub source_tier: String,
    pub meta_tokens: i64,
}

#[derive(Debug, Deserialize)]
struct RawByokDiagnosis {
    #[serde(default)]
    summary_eli5: String,
    #[serde(default)]
    findings: Vec<RawByokFinding>,
}

#[derive(Debug, Deserialize)]
struct RawByokFinding {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    eli5: String,
    #[serde(default)]
    keep_ref: Option<String>,
    #[serde(default)]
    trim_refs: Vec<String>,
    #[serde(default)]
    recommended_official: Option<String>,
    #[serde(default)]
    install_command: Option<String>,
    #[serde(default)]
    reason_tech: String,
}

pub fn default_provider_meta(provider: &str) -> (&'static str, &'static str) {
    match provider {
        "xai" => ("grok-4-1-fast", "https://api.x.ai/v1"),
        "gemini" => (
            "gemini-2.5-flash",
            "https://generativelanguage.googleapis.com/v1beta/openai",
        ),
        "deepseek" => ("deepseek-chat", "https://api.deepseek.com/v1"),
        "openai" => ("gpt-4.1-mini", "https://api.openai.com/v1"),
        "anthropic" => ("claude-sonnet-4-20250514", "https://api.anthropic.com/v1"),
        "ollama" => ("qwen2.5:14b", "http://localhost:11434/v1"),
        _ => ("", ""),
    }
}

pub fn is_local_endpoint(endpoint: &str) -> bool {
    let lower = endpoint.trim().to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        .unwrap_or(&lower);
    let host_port = without_scheme.split('/').next().unwrap_or("");
    let host = if let Some(rest) = host_port.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    matches!(host, "localhost" | "127.0.0.1" | "::1" | "0.0.0.0") || host.ends_with(".local")
}

pub fn chat_url_for_provider(provider: &str, endpoint: &str) -> Result<String, String> {
    chat_url_for_provider_with_locale(provider, endpoint, Locale::Zh)
}

pub fn chat_url_for_provider_with_locale(
    provider: &str,
    endpoint: &str,
    locale: Locale,
) -> Result<String, String> {
    let trimmed = endpoint.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(if locale.is_zh() {
            "API Endpoint 不能为空".to_string()
        } else {
            "API Endpoint cannot be empty".to_string()
        });
    }
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err(if locale.is_zh() {
            "API Endpoint 必须以 https:// 或 http:// 开头".to_string()
        } else {
            "API Endpoint must start with https:// or http://".to_string()
        });
    }
    if provider == "anthropic" {
        if trimmed.ends_with("/messages") {
            Ok(trimmed.to_string())
        } else {
            Ok(format!("{}/messages", trimmed))
        }
    } else if trimmed.ends_with("/chat/completions") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{}/chat/completions", trimmed))
    }
}

pub fn build_http_client(
    endpoint: &str,
    proxy_url: Option<&str>,
    timeout_secs: u64,
) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(concat!("AgentSense/", env!("CARGO_PKG_VERSION")));

    if is_local_endpoint(endpoint) {
        builder = builder.no_proxy();
    } else if let Some(url) = proxy_url.filter(|u| !u.trim().is_empty()) {
        if let Ok(proxy) = reqwest::Proxy::all(url) {
            builder = builder.proxy(proxy);
        }
    }

    builder
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {}", e))
}

fn redact_local_paths(text: &str) -> String {
    let mut out = text.to_string();
    for prefix in ["/Users/", "/home/", "C:\\Users\\", "c:\\Users\\"] {
        while let Some(idx) = out.find(prefix) {
            let after_prefix = &out[idx + prefix.len()..];
            let sep = if prefix.contains('\\') { '\\' } else { '/' };
            let user_end = after_prefix
                .find(|c: char| {
                    c == sep || c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ')' | ']')
                })
                .unwrap_or(after_prefix.len());
            let mut replaced = String::with_capacity(out.len());
            replaced.push_str(&out[..idx]);
            replaced.push('~');
            replaced.push_str(&after_prefix[user_end..]);
            out = replaced;
        }
    }
    out
}

fn sanitize_description_for_byok(raw: &str, locale: Locale) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if !scan_text_for_secrets(&collapsed, "byok_desc").is_empty() {
        return if locale.is_zh() {
            "[疑似敏感片段已自动脱敏]".to_string()
        } else {
            "[Sensitive content redacted]".to_string()
        };
    }
    let path_redacted = redact_local_paths(&collapsed);
    path_redacted.chars().take(MAX_DESC_CHARS).collect()
}

/// Build the strictly redacted metadata summary AND opaque local skill ref map.
/// Shared by `preview_byok_payload` and `run_byok_diagnosis` (zero local paths / env / secrets).
#[allow(dead_code)]
pub fn build_redacted_payload_and_refs(
    report: Option<&CheckupReport>,
    provider: &str,
    model: &str,
    endpoint: &str,
) -> (ByokPayloadPreview, HashMap<String, LocalSkillRef>) {
    build_redacted_payload_and_refs_with_locale(report, provider, model, endpoint, Locale::Zh)
}

pub fn build_redacted_payload_and_refs_with_locale(
    report: Option<&CheckupReport>,
    provider: &str,
    model: &str,
    endpoint: &str,
    locale: Locale,
) -> (ByokPayloadPreview, HashMap<String, LocalSkillRef>) {
    let local_only = provider == "ollama" || is_local_endpoint(endpoint);
    let mut ref_map: HashMap<String, LocalSkillRef> = HashMap::new();
    let mut next_ref = 1usize;

    let mut total_tokens = 0i64;
    let mut static_titles: Vec<String> = Vec::new();
    let mut agents_summary: Vec<Value> = Vec::new();

    if let Some(rep) = report {
        for rx in rep.prescriptions.iter().take(20) {
            static_titles.push(format!("[{}] {}", rx.rule_id, rx.title));
        }
        for ag in &rep.agents {
            total_tokens += ag.instruction_tokens + ag.skill_meta_tokens + ag.mcp_tokens;

            // Prioritize user-tier and higher-token skills when capping payload size
            let mut skill_indices: Vec<usize> = (0..ag.skills.len()).collect();
            skill_indices.sort_by(|&a, &b| {
                let sa = &ag.skills[a];
                let sb = &ag.skills[b];
                let user_a = sa.source_tier == "user";
                let user_b = sb.source_tier == "user";
                user_b
                    .cmp(&user_a)
                    .then_with(|| sb.meta_tokens.cmp(&sa.meta_tokens))
                    .then_with(|| sa.name.cmp(&sb.name))
            });

            let mut skills_json: Vec<Value> = Vec::new();
            for idx in skill_indices {
                if next_ref > MAX_SKILLS_IN_PAYLOAD {
                    break;
                }
                let s = &ag.skills[idx];
                let ref_id = format!("S{}", next_ref);
                next_ref += 1;

                ref_map.insert(
                    ref_id.clone(),
                    LocalSkillRef {
                        skill_id: s.id.clone(),
                        agent_display: ag.display_name.clone(),
                        name: s.name.clone(),
                        path: s.path.clone(),
                        source_tier: s.source_tier.clone(),
                        meta_tokens: s.meta_tokens,
                    },
                );

                let body_kb = ((s.body_bytes as f64) / 1024.0 * 10.0).round() / 10.0;
                skills_json.push(json!({
                    "ref_id": ref_id,
                    "name": s.name,
                    "tier": s.source_tier,
                    "scope": s.scope,
                    "meta_tokens": s.meta_tokens,
                    "body_kb": body_kb,
                    "trimmable_by_static": s.trimmable,
                    "description": sanitize_description_for_byok(&s.description, locale),
                }));
            }

            let mcps: Vec<String> = ag.mcp_servers.iter().map(|m| m.name.clone()).collect();
            agents_summary.push(json!({
                "agent": ag.display_name,
                "instruction_tokens": ag.instruction_tokens,
                "skill_count": ag.skill_count,
                "mcp_names": mcps,
                "skills": skills_json,
            }));
        }
    }

    let privacy_notice = if locale.is_zh() {
        "仅发送脱敏后的技能名称、简短描述与体积摘要，绝不含本地路径、源码、环境变量或密钥"
    } else {
        "Only redacted skill names, capped descriptions, and size metadata are sent—never local file paths, source code, env vars, or API keys."
    };

    let redacted = json!({
        "privacy_notice": privacy_notice,
        "summary": {
            "agent_count": agents_summary.len(),
            "total_tokens": total_tokens,
            "existing_static_findings": static_titles,
        },
        "agents": agents_summary,
    });

    let redacted_json = serde_json::to_string_pretty(&redacted).unwrap_or_else(|_| "{}".to_string());
    let preview = ByokPayloadPreview {
        provider: provider.to_string(),
        model: model.to_string(),
        local_only,
        estimated_prompt_tokens: estimate_tokens(&redacted_json),
        redacted_json,
    };

    (preview, ref_map)
}

pub fn extract_openai_text(body: &Value) -> Result<String, String> {
    if let Some(content) = body
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
    {
        if let Some(s) = content.as_str() {
            return Ok(s.to_string());
        }
        if let Some(parts) = content.as_array() {
            let joined: String = parts
                .iter()
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("\n");
            if !joined.trim().is_empty() {
                return Ok(joined);
            }
        }
    }
    Err("Unexpected model response: missing choices[0].message.content".to_string())
}

pub fn extract_anthropic_text(body: &Value) -> Result<String, String> {
    if let Some(blocks) = body.get("content").and_then(|c| c.as_array()) {
        let joined: String = blocks
            .iter()
            .filter_map(|b| {
                if b.get("type").and_then(|t| t.as_str()) == Some("text")
                    || b.get("text").is_some()
                {
                    b.get("text").and_then(|t| t.as_str())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }
    Err("Unexpected Anthropic response: missing content[].text".to_string())
}

pub fn extract_json_object(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    let candidate = if let Some(start) = trimmed.find("```") {
        let after_fence = &trimmed[start + 3..];
        let after_lang = after_fence
            .find('\n')
            .map(|i| &after_fence[i + 1..])
            .unwrap_or(after_fence);
        if let Some(end) = after_lang.rfind("```") {
            after_lang[..end].trim()
        } else {
            trimmed
        }
    } else {
        trimmed
    };

    let open = candidate.find('{')?;
    let close = candidate.rfind('}')?;
    if close <= open {
        return None;
    }
    Some(&candidate[open..=close])
}

fn clean_plain_copy(text: &str, fallback: &str) -> String {
    let cleaned = text
        .trim()
        .trim_start_matches("大白话：")
        .trim_start_matches("大白话:")
        .trim_start_matches("ELI5:")
        .trim_start_matches("Plain English:")
        .trim();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned.to_string()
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
    out
}

#[allow(dead_code)]
pub fn parse_diagnosis_response(
    raw_text: &str,
    ref_map: &HashMap<String, LocalSkillRef>,
    provider: &str,
    model: &str,
) -> Result<ByokDiagnosisResult, String> {
    parse_diagnosis_response_with_locale(raw_text, ref_map, provider, model, Locale::Zh)
}

pub fn parse_diagnosis_response_with_locale(
    raw_text: &str,
    ref_map: &HashMap<String, LocalSkillRef>,
    provider: &str,
    model: &str,
    locale: Locale,
) -> Result<ByokDiagnosisResult, String> {
    let zh = locale.is_zh();
    let json_slice = extract_json_object(raw_text).ok_or_else(|| {
        if zh {
            "模型未返回可解析的 JSON 复诊结果，请重试或更换推理能力更强的模型".to_string()
        } else {
            "Model did not return valid JSON. Retry or try a stronger reasoning model.".to_string()
        }
    })?;
    let parsed: RawByokDiagnosis = serde_json::from_str(json_slice).map_err(|e| {
        if zh {
            format!("解析模型复诊 JSON 失败: {}", e)
        } else {
            format!("Failed to parse model JSON: {}", e)
        }
    })?;

    let mut prescriptions: Vec<PrescriptionItem> = Vec::new();
    let mut claimed_skill_ids: HashSet<String> = HashSet::new();

    for finding in parsed.findings.into_iter().take(MAX_AI_FINDINGS) {
        let title = finding.title.trim();
        if title.is_empty() {
            continue;
        }

        let is_upgrade = finding.kind.trim().eq_ignore_ascii_case("official_upgrade");
        let rule_id = if is_upgrade { "AI-UPG-01" } else { "AI-SEM-01" };

        let mut matched_refs: Vec<&LocalSkillRef> = Vec::new();
        for ref_id in &finding.trim_refs {
            if let Some(info) = ref_map.get(ref_id.trim()) {
                if claimed_skill_ids.insert(info.skill_id.clone()) {
                    matched_refs.push(info);
                }
            }
        }

        // Only user-tier skills are eligible for one-click quarantine; plugin/builtin are read-only hints.
        let quarantable: Vec<&LocalSkillRef> = matched_refs
            .iter()
            .copied()
            .filter(|r| r.source_tier == "user")
            .collect();

        let affected_skill_ids: Vec<String> = quarantable
            .iter()
            .map(|r| r.skill_id.clone())
            .collect();
        let target_paths: Vec<String> = quarantable.iter().map(|r| r.path.clone()).collect();
        let token_save: i64 = quarantable.iter().map(|r| r.meta_tokens).sum();

        let mut agents: Vec<String> = Vec::new();
        let mut seen_agents: HashSet<String> = HashSet::new();
        for r in &matched_refs {
            if seen_agents.insert(r.agent_display.clone()) {
                agents.push(r.agent_display.clone());
            }
        }
        if let Some(keep_id) = finding.keep_ref.as_deref() {
            if let Some(keep_info) = ref_map.get(keep_id.trim()) {
                if seen_agents.insert(keep_info.agent_display.clone()) {
                    agents.push(keep_info.agent_display.clone());
                }
            }
        }
        if agents.is_empty() {
            agents.push(if zh { "全局环境" } else { "Global" }.to_string());
        }

        let keep_note = finding
            .keep_ref
            .as_deref()
            .and_then(|id| ref_map.get(id.trim()))
            .map(|k| {
                if zh {
                    format!("建议保留: [{}] {}", k.agent_display, k.name)
                } else {
                    format!("Recommended to keep: [{}] {}", k.agent_display, k.name)
                }
            });

        let trim_note = if matched_refs.is_empty() {
            None
        } else {
            let names: Vec<String> = matched_refs
                .iter()
                .map(|r| format!("[{}] {}", r.agent_display, r.name))
                .collect();
            Some(if zh {
                format!("涉及技能: {}", names.join("、"))
            } else {
                format!("Skills involved: {}", names.join(", "))
            })
        };

        let mut detail_parts = vec![if zh {
            format!("规则: {}（BYOK {} / {} · AI 建议，请核实）", rule_id, provider, model)
        } else {
            format!("Rule: {} (BYOK {} / {} · AI suggestion, please verify)", rule_id, provider, model)
        }];
        if let Some(official) = finding
            .recommended_official
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            detail_parts.push(if zh {
                format!("建议官方替代: {}", official.trim())
            } else {
                format!("Suggested official option: {}", official.trim())
            });
        }
        if let Some(k) = keep_note {
            detail_parts.push(k);
        }
        if let Some(t) = trim_note {
            detail_parts.push(t);
        }
        if !finding.reason_tech.trim().is_empty() {
            detail_parts.push(if zh {
                format!("技术依据: {}", finding.reason_tech.trim())
            } else {
                format!("Rationale: {}", finding.reason_tech.trim())
            });
        }

        let install_cmd = finding
            .install_command
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        let (primary_action, secondary_action) = if is_upgrade {
            if let Some(cmd) = install_cmd {
                let sec = if !target_paths.is_empty() {
                    Some(PrescriptionAction {
                        action_type: "quarantine".to_string(),
                        label: if zh { "停用旧技能" } else { "Disable Old" }.to_string(),
                        copy_text: None,
                        target_paths: target_paths.clone(),
                    })
                } else {
                    None
                };
                (
                    PrescriptionAction {
                        action_type: "copy".to_string(),
                        label: if zh { "复制升级命令" } else { "Copy Command" }.to_string(),
                        copy_text: Some(cmd),
                        target_paths: Vec::new(),
                    },
                    sec,
                )
            } else if !target_paths.is_empty() {
                (
                    PrescriptionAction {
                        action_type: "quarantine".to_string(),
                        label: if zh { "安全停用旧版" } else { "Quarantine Old" }.to_string(),
                        copy_text: None,
                        target_paths: target_paths.clone(),
                    },
                    Some(PrescriptionAction {
                        action_type: "reveal".to_string(),
                        label: if zh { "查看目录" } else { "Reveal" }.to_string(),
                        copy_text: None,
                        target_paths: target_paths.iter().take(1).cloned().collect(),
                    }),
                )
            } else {
                (
                    PrescriptionAction {
                        action_type: "copy".to_string(),
                        label: if zh { "复制建议说明" } else { "Copy Note" }.to_string(),
                        copy_text: Some(detail_parts.join("\n")),
                        target_paths: Vec::new(),
                    },
                    None,
                )
            }
        } else if !target_paths.is_empty() {
            (
                PrescriptionAction {
                    action_type: "quarantine".to_string(),
                    label: if zh {
                        if target_paths.len() > 1 {
                            format!("安全停用 {} 项", target_paths.len())
                        } else {
                            "安全停用冗余项".to_string()
                        }
                    } else if target_paths.len() > 1 {
                        format!("Quarantine {} items", target_paths.len())
                    } else {
                        "Quarantine".to_string()
                    },
                    copy_text: None,
                    target_paths: target_paths.clone(),
                },
                Some(PrescriptionAction {
                    action_type: "reveal".to_string(),
                    label: if zh { "查看目录" } else { "Reveal" }.to_string(),
                    copy_text: None,
                    target_paths: target_paths.iter().take(1).cloned().collect(),
                }),
            )
        } else {
            (
                PrescriptionAction {
                    action_type: "copy".to_string(),
                    label: if zh { "复制复诊建议" } else { "Copy Note" }.to_string(),
                    copy_text: Some(detail_parts.join("\n")),
                    target_paths: Vec::new(),
                },
                None,
            )
        };

        let impact_text = if is_upgrade {
            if token_save > 0 {
                if zh {
                    format!("AI 升级 · 省 {} tok", format_tokens(token_save))
                } else {
                    format!("AI Upgrade · Save {} tok", format_tokens(token_save))
                }
            } else if zh {
                "AI 建议 · 请核实".to_string()
            } else {
                "AI suggestion · verify".to_string()
            }
        } else if token_save > 0 {
            if zh {
                format!("语义去重 · 省 {} tok", format_tokens(token_save))
            } else {
                format!("Overlap · Save {} tok", format_tokens(token_save))
            }
        } else if zh {
            "AI 语义建议".to_string()
        } else {
            "AI review".to_string()
        };

        let id_seed = format!("{}:{}:{}", rule_id, title, target_paths.join(","));
        prescriptions.push(PrescriptionItem {
            id: format!("rx-byok-{}", sha256_short_hex(id_seed.as_bytes())),
            rule_id: rule_id.to_string(),
            category: if is_upgrade {
                "upgrade".to_string()
            } else {
                "prune".to_string()
            },
            severity: "medium".to_string(),
            kind_label: if is_upgrade {
                if zh { "升级建议" } else { "AI Upgrade" }
            } else if zh {
                "语义重叠"
            } else {
                "Overlap"
            }
            .to_string(),
            source: "byok_ai".to_string(),
            title: title.to_string(),
            eli5: clean_plain_copy(
                &finding.eli5,
                if zh {
                    "模型分析发现这组技能功能重叠或已有更合适的官方方案，建议核实后精简。"
                } else {
                    "AI review found overlapping skills or an official replacement worth verifying before trimming."
                },
            ),
            agents,
            impact_text,
            impact_tone: if is_upgrade {
                "upgrade".to_string()
            } else {
                "save".to_string()
            },
            score_gain: if token_save > 0 { 4 } else { 2 },
            token_save,
            affected_skill_ids,
            target_paths,
            tech_detail: detail_parts.join("\n"),
            diagram: None,
            primary_action,
            secondary_action,
        });
    }

    let summary_eli5 = if parsed.summary_eli5.trim().is_empty() {
        if prescriptions.is_empty() {
            if zh {
                "AI 复诊完成：当前脱敏摘要中未发现明显的跨名称语义撞车，本地 12 条静态规则已覆盖主要问题。".to_string()
            } else {
                "AI review finished: no obvious cross-name semantic overlap found beyond the 12 offline rules.".to_string()
            }
        } else if zh {
            format!(
                "AI 复诊共补充 {} 条语义级减法/升级建议，所有建议均标注「AI 建议，请核实」，操作前可随时一键还原。",
                prescriptions.len()
            )
        } else {
            format!(
                "AI review added {} semantic trim/upgrade {}. Every item is labeled for verification and can be undone via Quarantine.",
                prescriptions.len(),
                if prescriptions.len() == 1 { "suggestion" } else { "suggestions" }
            )
        }
    } else {
        parsed.summary_eli5.trim().to_string()
    };

    Ok(ByokDiagnosisResult {
        provider: provider.to_string(),
        model: model.to_string(),
        generated_at: Utc::now().to_rfc3339(),
        summary_eli5,
        prescriptions,
    })
}

fn format_http_error(
    status: reqwest::StatusCode,
    provider: &str,
    body_text: &str,
    locale: Locale,
) -> String {
    let snippet: String = body_text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(140)
        .collect();
    if locale.is_zh() {
        match status.as_u16() {
            401 | 403 => format!(
                "{} 认证失败（HTTP {}），请检查钥匙串中的 API Key 是否有效或有权限",
                provider,
                status.as_u16()
            ),
            404 => format!("{} 接口或模型不存在（HTTP 404），请核对模型名与 Endpoint 地址", provider),
            429 => format!("{} 请求过于频繁或额度不足（HTTP 429），请稍后重试", provider),
            code if code >= 500 => format!("{} 服务端暂时不可用（HTTP {}），请稍后再试", provider, code),
            code => {
                if snippet.is_empty() {
                    format!("{} 请求失败（HTTP {}）", provider, code)
                } else {
                    format!("{} 请求失败（HTTP {}）：{}", provider, code, snippet)
                }
            }
        }
    } else {
        match status.as_u16() {
            401 | 403 => format!(
                "{} authentication failed (HTTP {}). Check your API key in macOS Keychain.",
                provider,
                status.as_u16()
            ),
            404 => format!(
                "{} endpoint or model not found (HTTP 404). Verify the model ID and endpoint URL.",
                provider
            ),
            429 => format!(
                "{} rate limited or out of quota (HTTP 429). Try again shortly.",
                provider
            ),
            code if code >= 500 => {
                format!("{} server unavailable (HTTP {}). Try again later.", provider, code)
            }
            code => {
                if snippet.is_empty() {
                    format!("{} request failed (HTTP {})", provider, code)
                } else {
                    format!("{} request failed (HTTP {}): {}", provider, code, snippet)
                }
            }
        }
    }
}

async fn send_chat_request(
    client: &reqwest::Client,
    provider: &str,
    model: &str,
    endpoint: &str,
    api_key: Option<&str>,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
    locale: Locale,
) -> Result<String, String> {
    let zh = locale.is_zh();
    let url = chat_url_for_provider_with_locale(provider, endpoint, locale)?;
    let model_trimmed = model.trim();
    if model_trimmed.is_empty() {
        return Err(if zh {
            "模型名称不能为空".to_string()
        } else {
            "Model ID cannot be empty".to_string()
        });
    }

    let req = if provider == "anthropic" {
        let key = api_key
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .ok_or_else(|| {
                if zh {
                    "Anthropic 需要有效的 API Key".to_string()
                } else {
                    "Anthropic requires a valid API key".to_string()
                }
            })?;
        client
            .post(&url)
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&json!({
                "model": model_trimmed,
                "max_tokens": max_tokens,
                "temperature": 0.2,
                "system": system_prompt,
                "messages": [
                    { "role": "user", "content": user_prompt }
                ]
            }))
    } else {
        let mut builder = client
            .post(&url)
            .header("content-type", "application/json")
            .json(&json!({
                "model": model_trimmed,
                "max_tokens": max_tokens,
                "temperature": 0.2,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            }));
        if let Some(key) = api_key.map(str::trim).filter(|k| !k.is_empty()) {
            builder = builder.header("Authorization", format!("Bearer {}", key));
        }
        builder
    };

    let resp = req.send().await.map_err(|e| {
        if e.is_timeout() {
            if zh {
                format!("连接 {} 超时，请检查网络或代理设置", provider)
            } else {
                format!("Connection to {} timed out. Check your network or proxy.", provider)
            }
        } else if e.is_connect() {
            if is_local_endpoint(endpoint) {
                if zh {
                    format!("无法连接本地模型服务 {}，请确认 Ollama 等服务已启动", endpoint)
                } else {
                    format!("Cannot reach local model endpoint {}. Make sure Ollama or your local server is running.", endpoint)
                }
            } else if zh {
                format!("无法连接 {} 服务，请检查网络与代理设置", provider)
            } else {
                format!("Cannot connect to {}. Check your network and proxy settings.", provider)
            }
        } else if zh {
            format!("调用 {} 接口失败: {}", provider, e)
        } else {
            format!("Request to {} failed: {}", provider, e)
        }
    })?;

    let status = resp.status();
    let text = resp.text().await.map_err(|e| {
        if zh {
            format!("读取 {} 响应失败: {}", provider, e)
        } else {
            format!("Failed to read response from {}: {}", provider, e)
        }
    })?;

    if !status.is_success() {
        return Err(format_http_error(status, provider, &text, locale));
    }

    let body: Value = serde_json::from_str(&text).map_err(|_| {
        if zh {
            format!("{} 返回了非 JSON 响应，请确认 Endpoint 配置正确", provider)
        } else {
            format!("{} returned a non-JSON response. Verify the endpoint URL.", provider)
        }
    })?;

    if provider == "anthropic" {
        extract_anthropic_text(&body)
    } else {
        extract_openai_text(&body)
    }
}

#[allow(dead_code)]
pub async fn test_connection(
    req: &SaveByokConfigRequest,
    resolved_api_key: Option<&str>,
    data_dir: &Path,
) -> Result<ByokTestResult, String> {
    test_connection_with_locale(req, resolved_api_key, data_dir, Locale::Zh).await
}

pub async fn test_connection_with_locale(
    req: &SaveByokConfigRequest,
    resolved_api_key: Option<&str>,
    data_dir: &Path,
    locale: Locale,
) -> Result<ByokTestResult, String> {
    let zh = locale.is_zh();
    let provider = req.provider.trim();
    let (default_model, default_endpoint) = default_provider_meta(provider);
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

    let requires_key = provider != "ollama" && !is_local_endpoint(endpoint);
    if requires_key && resolved_api_key.map(|k| k.trim().is_empty()).unwrap_or(true) {
        return Ok(ByokTestResult {
            ok: false,
            provider: provider.to_string(),
            model: model.to_string(),
            latency_ms: 0,
            message: if zh {
                "尚未填写或保存该厂商的 API Key（本地 Ollama 无需密钥）".to_string()
            } else {
                "No API key entered or saved for this provider (local Ollama requires none).".to_string()
            },
        });
    }

    let proxy_state = crate::proxy::detect_proxy_with_config(data_dir);
    let client = build_http_client(endpoint, proxy_state.proxy_url.as_deref(), 15)?;

    let started = Instant::now();
    match send_chat_request(
        &client,
        provider,
        model,
        endpoint,
        resolved_api_key,
        "You are a connectivity probe. Reply with exactly OK.",
        "Ping",
        16,
        locale,
    )
    .await
    {
        Ok(_) => {
            let latency_ms = started.elapsed().as_millis() as i64;
            Ok(ByokTestResult {
                ok: true,
                provider: provider.to_string(),
                model: model.to_string(),
                latency_ms,
                message: if zh {
                    format!("连接成功（{} ms），模型 {} 响应正常", latency_ms, model)
                } else {
                    format!("Connected ({} ms). Model {} responded normally.", latency_ms, model)
                },
            })
        }
        Err(msg) => Ok(ByokTestResult {
            ok: false,
            provider: provider.to_string(),
            model: model.to_string(),
            latency_ms: started.elapsed().as_millis() as i64,
            message: msg,
        }),
    }
}

const DIAGNOSIS_SYSTEM_PROMPT_ZH: &str = r#"你是 AgentSense 的本地多 AI Agent 配置诊断顾问。
阅读脱敏后的多 Agent 技能摘要，找出本地静态规则未覆盖的两类问题：
1. semantic_overlap（跨名称语义重叠）：不同名但功能高度重叠的技能，指出建议保留（keep_ref）和可停用项（trim_refs，优先仅选 tier == "user"）。
2. official_upgrade（官方替代建议）：若 tier == "user" 的第三方技能已有更省心的官方插件或原生能力替代，简要说明理由；不要重复 existing_static_findings 已有内容。

要求：
- 仅输出严格 JSON，不要包含额外说明文字。
- eli5 用 1 句直白、克制的中文说清原因与收益，不要使用“大白话：”前缀、不要用夸张比喻。
- 仅使用输入中的 ref_id（如 "S1"、"S4"），不要编造。
- 最多返回 6 条高价值建议；无明显问题时 findings 返回 []。

严格 JSON 结构：
{
  "summary_eli5": "1-2句简洁总结当前配置最值得精简的地方。",
  "findings": [
    {
      "kind": "semantic_overlap" | "official_upgrade",
      "title": "简短中文标题（不超过28字）",
      "eli5": "1句平实中文说明原因与收益。",
      "keep_ref": "可选，建议保留的 ref_id",
      "trim_refs": ["建议停用的 ref_id"],
      "recommended_official": "可选，仅 official_upgrade 时填写",
      "install_command": "可选，仅确有把握时填写",
      "reason_tech": "一句话依据"
    }
  ]
}"#;

const DIAGNOSIS_SYSTEM_PROMPT_EN: &str = r#"You are the configuration review assistant for AgentSense.
Read the redacted multi-agent skill summary and identify two categories not already covered by offline static rules:
1. semantic_overlap: skills with different names that serve overlapping purposes. Name one keep_ref and the trim_refs to disable (prefer tier == "user" only).
2. official_upgrade: standalone tier == "user" skills superseded by an official vendor plugin or built-in capability. Do not repeat anything in existing_static_findings.

Rules:
- Output strict JSON only with no surrounding commentary.
- Write concise, plain, restrained English in eli5 (1 sentence stating why it matters and what trimming saves; no "ELI5:" prefix, no hype).
- Reference only ref_id values present in the input (e.g. "S1", "S4"). Never invent refs.
- Return at most 6 high-signal findings; return [] if nothing stands out.

Strict JSON schema:
{
  "summary_eli5": "1-2 concise English sentences summarizing the highest-value trims.",
  "findings": [
    {
      "kind": "semantic_overlap" | "official_upgrade",
      "title": "Short English title (under 65 chars)",
      "eli5": "1 clear English sentence explaining why and the benefit.",
      "keep_ref": "optional ref_id to keep",
      "trim_refs": ["ref_id values to disable"],
      "recommended_official": "optional, only for official_upgrade",
      "install_command": "optional, only when certain",
      "reason_tech": "One-sentence technical rationale"
    }
  ]
}"#;

#[allow(dead_code)]
pub async fn run_diagnosis(
    cfg: &ByokConfig,
    resolved_api_key: Option<&str>,
    report: &CheckupReport,
    data_dir: &Path,
) -> Result<ByokDiagnosisResult, String> {
    run_diagnosis_with_locale(cfg, resolved_api_key, report, data_dir, Locale::Zh).await
}

pub async fn run_diagnosis_with_locale(
    cfg: &ByokConfig,
    resolved_api_key: Option<&str>,
    report: &CheckupReport,
    data_dir: &Path,
    locale: Locale,
) -> Result<ByokDiagnosisResult, String> {
    let zh = locale.is_zh();
    let provider = cfg.provider.trim();
    let (default_model, default_endpoint) = default_provider_meta(provider);
    let model = if cfg.model.trim().is_empty() {
        default_model
    } else {
        cfg.model.trim()
    };
    let endpoint = if cfg.endpoint.trim().is_empty() {
        default_endpoint
    } else {
        cfg.endpoint.trim()
    };

    let requires_key = provider != "ollama" && !is_local_endpoint(endpoint);
    if requires_key && resolved_api_key.map(|k| k.trim().is_empty()).unwrap_or(true) {
        return Err(if zh {
            format!(
                "尚未在 macOS 钥匙串中找到 {} 的 API Key，请先在偏好设置中保存密钥",
                provider
            )
        } else {
            format!(
                "No API key found in macOS Keychain for {}. Save one in Preferences first.",
                provider
            )
        });
    }

    let (preview, ref_map) =
        build_redacted_payload_and_refs_with_locale(Some(report), provider, model, endpoint, locale);
    if ref_map.is_empty() {
        return Ok(ByokDiagnosisResult {
            provider: provider.to_string(),
            model: model.to_string(),
            generated_at: Utc::now().to_rfc3339(),
            summary_eli5: if zh {
                "当前本机尚未检测到可供复诊的技能目录，完成安装并重新体检后再试。".to_string()
            } else {
                "No local skills found to review yet. Install skills and run a checkup first.".to_string()
            },
            prescriptions: Vec::new(),
        });
    }

    let proxy_state = crate::proxy::detect_proxy_with_config(data_dir);
    let client = build_http_client(endpoint, proxy_state.proxy_url.as_deref(), 45)?;

    let (system_prompt, user_prompt) = if zh {
        (
            DIAGNOSIS_SYSTEM_PROMPT_ZH,
            format!(
                "请分析以下脱敏后的多 Agent 体检摘要并返回严格 JSON：\n\n{}",
                preview.redacted_json
            ),
        )
    } else {
        (
            DIAGNOSIS_SYSTEM_PROMPT_EN,
            format!(
                "Analyze the following redacted multi-agent checkup summary and return strict JSON:\n\n{}",
                preview.redacted_json
            ),
        )
    };

    let raw_reply = send_chat_request(
        &client,
        provider,
        model,
        endpoint,
        resolved_api_key,
        system_prompt,
        &user_prompt,
        1600,
        locale,
    )
    .await?;

    parse_diagnosis_response_with_locale(&raw_reply, &ref_map, provider, model, locale)
}

pub fn validate_curated_refresh_url(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    if trimmed.starts_with("https://") {
        return Ok(trimmed.to_string());
    }
    if trimmed.starts_with("http://") && is_local_endpoint(trimmed) {
        return Ok(trimmed.to_string());
    }
    Err("Security block: remote rule registry URL must use HTTPS".to_string())
}

#[cfg(test)]
#[path = "byok_tests.rs"]
mod byok_tests;
