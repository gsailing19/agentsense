//! Isolated unit tests for the BYOK diagnosis client.
//!
//! Tests never reach an external network. HTTP protocol behaviour is exercised
//! against in-process `tokio::net::TcpListener` instances bound to `127.0.0.1:0`,
//! and all database/config state lives inside a unique temp directory.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

use super::*;
use crate::contract_generated::{AgentBill, CheckupReport, SkillBillItem};

static SANDBOX_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDataDir {
    path: PathBuf,
}

impl TempDataDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SANDBOX_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "agentsense-byok-test-{}-{}-{}-{}",
            std::process::id(),
            seq,
            nanos,
            label
        ));
        fs::create_dir_all(&path).expect("create temp data dir");
        Self { path }
    }
}

impl Drop for TempDataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn make_skill(
    id: &str,
    agent_id: &str,
    name: &str,
    path: &str,
    tier: &str,
    meta_tokens: i64,
    description: &str,
) -> SkillBillItem {
    SkillBillItem {
        id: id.to_string(),
        agent_id: agent_id.to_string(),
        name: name.to_string(),
        dir_name: name.to_string(),
        description: description.to_string(),
        path: path.to_string(),
        source_tier: tier.to_string(),
        scope: "global".to_string(),
        project_name: None,
        is_symlink: false,
        symlink_broken: false,
        meta_tokens,
        body_bytes: 2048,
        content_hash: "0123456789abcdef".to_string(),
        trimmable: true,
        status_note: String::new(),
        prescription_id: None,
    }
}

fn make_agent(id: &str, display_name: &str, skills: Vec<SkillBillItem>) -> AgentBill {
    let skill_meta_tokens = skills.iter().map(|s| s.meta_tokens).sum();
    let skill_count = skills.len() as i64;
    AgentBill {
        id: id.to_string(),
        display_name: display_name.to_string(),
        display_root: format!("/virtual/{id}"),
        kind: "mainstream".to_string(),
        instruction_tokens: 100,
        skill_meta_tokens,
        mcp_tokens: 0,
        mcp_count: 0,
        skill_count,
        instruction_files: Vec::new(),
        skills,
        mcp_servers: Vec::new(),
    }
}

fn make_report(agents: Vec<AgentBill>) -> CheckupReport {
    CheckupReport {
        schema_version: "2.0".to_string(),
        scanned_at: "2026-01-01T00:00:00Z".to_string(),
        duration_ms: 1,
        scan_root: "/virtual".to_string(),
        base_score: 80,
        agents,
        prescriptions: Vec::new(),
        scan_errors: Vec::new(),
        curated_rules_version: "test".to_string(),
        locale: Some("zh".to_string()),
    }
}

fn local_skill_ref(
    skill_id: &str,
    agent_display: &str,
    name: &str,
    path: &str,
    tier: &str,
    meta_tokens: i64,
) -> LocalSkillRef {
    LocalSkillRef {
        skill_id: skill_id.to_string(),
        agent_display: agent_display.to_string(),
        name: name.to_string(),
        path: path.to_string(),
        source_tier: tier.to_string(),
        meta_tokens,
    }
}

struct CapturedHttpRequest {
    headers: String,
    body: Vec<u8>,
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

async fn read_http_request(stream: &mut TcpStream) -> CapturedHttpRequest {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];

    let header_end = loop {
        let read = stream.read(&mut chunk).await.expect("read HTTP request");
        if read == 0 {
            break buffer.len();
        }
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(pos) = find_subsequence(&buffer, b"\r\n\r\n") {
            break pos + 4;
        }
    };

    let headers_end = header_end.min(buffer.len());
    let headers = String::from_utf8_lossy(&buffer[..headers_end]).to_string();
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.eq_ignore_ascii_case("content-length") {
                value.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0);

    while buffer.len() < header_end + content_length {
        let read = stream.read(&mut chunk).await.expect("read HTTP body");
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }

    let body = if buffer.len() >= header_end {
        buffer[header_end..].to_vec()
    } else {
        Vec::new()
    };
    CapturedHttpRequest { headers, body }
}

async fn spawn_mock_http(
    status: u16,
    body: String,
) -> (String, oneshot::Receiver<CapturedHttpRequest>) {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .expect("bind mock HTTP listener");
    let addr = listener.local_addr().expect("mock listener address");
    let (tx, rx) = oneshot::channel();

    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept mock request");
        let captured = read_http_request(&mut stream).await;
        let _ = tx.send(captured);
        let reason = if status == 200 { "OK" } else { "Unauthorized" };
        let response = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            status,
            reason,
            body.len(),
            body
        );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.shutdown().await;
    });

    (format!("http://{}", addr), rx)
}

fn byok_request(provider: &str, model: &str, endpoint: &str) -> SaveByokConfigRequest {
    SaveByokConfigRequest {
        enabled: true,
        provider: provider.to_string(),
        model: model.to_string(),
        endpoint: endpoint.to_string(),
        api_key: None,
    }
}

#[test]
fn provider_defaults_and_local_endpoint_detection() {
    assert_eq!(
        default_provider_meta("xai"),
        ("grok-4-1-fast", "https://api.x.ai/v1")
    );
    assert_eq!(
        default_provider_meta("gemini"),
        (
            "gemini-2.5-flash",
            "https://generativelanguage.googleapis.com/v1beta/openai"
        )
    );
    assert_eq!(
        default_provider_meta("deepseek"),
        ("deepseek-chat", "https://api.deepseek.com/v1")
    );
    assert_eq!(
        default_provider_meta("openai"),
        ("gpt-4.1-mini", "https://api.openai.com/v1")
    );
    assert_eq!(
        default_provider_meta("anthropic"),
        ("claude-sonnet-4-20250514", "https://api.anthropic.com/v1")
    );
    assert_eq!(
        default_provider_meta("ollama"),
        ("qwen2.5:14b", "http://localhost:11434/v1")
    );
    assert_eq!(default_provider_meta("custom"), ("", ""));

    for local in [
        "http://localhost:11434/v1",
        "http://127.0.0.1:8080",
        "http://[::1]:11434/v1",
        "http://macmini.local:11434",
    ] {
        assert!(is_local_endpoint(local), "{local} should be local");
    }
    assert!(!is_local_endpoint("https://api.x.ai/v1"));
}

#[test]
fn chat_url_for_provider_normalizes_openai_and_anthropic() {
    assert_eq!(
        chat_url_for_provider("openai", "https://api.openai.com/v1/").unwrap(),
        "https://api.openai.com/v1/chat/completions"
    );
    assert_eq!(
        chat_url_for_provider("openai", "https://api.openai.com/v1/chat/completions").unwrap(),
        "https://api.openai.com/v1/chat/completions"
    );
    assert_eq!(
        chat_url_for_provider("anthropic", "https://api.anthropic.com/v1/").unwrap(),
        "https://api.anthropic.com/v1/messages"
    );
    assert_eq!(
        chat_url_for_provider("anthropic", "https://api.anthropic.com/v1/messages").unwrap(),
        "https://api.anthropic.com/v1/messages"
    );

    assert!(chat_url_for_provider("openai", "").is_err());
    assert!(chat_url_for_provider("openai", "   ").is_err());
    assert!(chat_url_for_provider("openai", "ftp://example.com/v1").is_err());
    assert!(chat_url_for_provider("anthropic", "api.anthropic.com/v1").is_err());
}

#[test]
fn redacted_payload_strips_paths_and_embedded_secrets() {
    let report = make_report(vec![make_agent(
        "claude-code",
        "Claude Code",
        vec![make_skill(
            "skill-secret",
            "claude-code",
            "secret-skill",
            "/Users/alice/.claude/skills/secret-skill",
            "user",
            1234,
            concat!("Use API key ", "sk-live", "-SUPERSECRET999999999999 for every request"),
        )],
    )]);

    let (preview, ref_map) = build_redacted_payload_and_refs(
        Some(&report),
        "xai",
        "grok-4-1-fast",
        "https://api.x.ai/v1",
    );

    assert!(!preview.local_only, "remote xAI endpoint must not be local-only");
    assert!(!preview.redacted_json.contains("/Users/alice"));
    assert!(!preview.redacted_json.contains("SUPERSECRET"));
    assert!(
        preview
            .redacted_json
            .contains("[疑似敏感片段已自动脱敏]"),
        "embedded secret must be replaced by the redaction marker"
    );
    assert!(preview.estimated_prompt_tokens > 0);

    assert_eq!(ref_map.len(), 1);
    let mapped = ref_map.get("S1").expect("S1 must map to the local skill");
    assert_eq!(mapped.skill_id, "skill-secret");
    assert_eq!(mapped.path, "/Users/alice/.claude/skills/secret-skill");
    assert_eq!(mapped.meta_tokens, 1234);
    assert_eq!(mapped.name, "secret-skill");
    assert_eq!(mapped.source_tier, "user");

    let (ollama_preview, _) = build_redacted_payload_and_refs(
        Some(&report),
        "ollama",
        "qwen2.5:14b",
        "http://localhost:11434/v1",
    );
    assert!(ollama_preview.local_only, "ollama must always be local-only");

    let (openai_preview, _) = build_redacted_payload_and_refs(
        Some(&report),
        "openai",
        "gpt-4.1-mini",
        "https://api.openai.com/v1",
    );
    assert!(!openai_preview.local_only);
}

#[test]
fn extract_openai_and_anthropic_text_and_json_fences() {
    let string_body = json!({
        "choices": [{ "message": { "content": "hello world" } }]
    });
    assert_eq!(extract_openai_text(&string_body).unwrap(), "hello world");

    let array_body = json!({
        "choices": [{
            "message": {
                "content": [
                    { "type": "text", "text": "first" },
                    { "type": "text", "text": "second" }
                ]
            }
        }]
    });
    assert_eq!(extract_openai_text(&array_body).unwrap(), "first\nsecond");

    let missing_body = json!({ "choices": [] });
    let missing_err = extract_openai_text(&missing_body).expect_err("missing content must fail");
    assert!(missing_err.contains("choices[0].message.content"));

    let anthropic_body = json!({
        "content": [
            { "type": "text", "text": "alpha" },
            { "type": "tool_use", "id": "tool-1" },
            { "type": "text", "text": "beta" }
        ]
    });
    assert_eq!(
        extract_anthropic_text(&anthropic_body).unwrap(),
        "alpha\nbeta"
    );

    let anthropic_err =
        extract_anthropic_text(&json!({ "content": [] })).expect_err("empty content must fail");
    assert!(anthropic_err.contains("content[].text"));

    assert_eq!(
        extract_json_object(r#"{"plain": true}"#),
        Some(r#"{"plain": true}"#)
    );
    assert_eq!(
        extract_json_object("```json\n{\"fenced\": 1}\n```"),
        Some("{\"fenced\": 1}")
    );
    assert_eq!(
        extract_json_object("Here is the result: {\"prose\": 2} — done."),
        Some("{\"prose\": 2}")
    );
    assert_eq!(extract_json_object("this is not json at all"), None);
}

#[test]
fn parse_diagnosis_maps_semantic_and_upgrade_and_protects_plugin_skills() {
    let user_path = "/Users/alice/.claude/skills/user-skill";
    let plugin_path = "/Users/alice/.claude/plugins/plugin-skill";
    let legacy_path = "/Users/alice/.claude/skills/legacy-skill";
    let mut ref_map = HashMap::new();
    ref_map.insert(
        "S1".to_string(),
        local_skill_ref("user-skill", "Claude Code", "user-skill", user_path, "user", 300),
    );
    ref_map.insert(
        "S2".to_string(),
        local_skill_ref(
            "plugin-skill",
            "Claude Plugin",
            "plugin-skill",
            plugin_path,
            "plugin",
            500,
        ),
    );
    ref_map.insert(
        "S3".to_string(),
        local_skill_ref(
            "legacy-skill",
            "Claude Code",
            "legacy-skill",
            legacy_path,
            "user",
            200,
        ),
    );

    let raw = json!({
        "summary_eli5": "测试总结：有一个重复技能和一个可升级技能。",
        "findings": [
            {
                "kind": "semantic_overlap",
                "title": "重复的浏览器技能",
                "eli5": "大白话：两个技能做同一件事。",
                "keep_ref": "S3",
                "trim_refs": ["S1", "S2"],
                "reason_tech": "功能描述几乎一致"
            },
            {
                "kind": "official_upgrade",
                "title": "升级到官方浏览器技能",
                "eli5": "官方版本维护更好，升级更省心。",
                "trim_refs": ["S3"],
                "recommended_official": "官方浏览器技能",
                "install_command": "agentsense upgrade browser --official",
                "reason_tech": "官方插件更新更及时"
            },
            {
                "kind": "semantic_overlap",
                "title": "重复引用防护",
                "eli5": "该技能已被前一条建议覆盖。",
                "trim_refs": ["S1", "S999"],
                "reason_tech": "重复引用与不存在的 ref"
            }
        ]
    })
    .to_string();

    let result = parse_diagnosis_response(&raw, &ref_map, "xai", "grok-4-1-fast")
        .expect("diagnosis must parse");
    assert_eq!(result.provider, "xai");
    assert_eq!(result.model, "grok-4-1-fast");
    assert_eq!(result.prescriptions.len(), 3);

    let semantic = &result.prescriptions[0];
    assert_eq!(semantic.rule_id, "AI-SEM-01");
    assert_eq!(semantic.source, "byok_ai");
    assert_eq!(semantic.affected_skill_ids, vec!["user-skill"]);
    assert_eq!(semantic.target_paths, vec![user_path]);
    assert_eq!(semantic.token_save, 300);
    assert!(
        !semantic.affected_skill_ids.contains(&"plugin-skill".to_string()),
        "plugin skills must never be auto-quarantined"
    );
    assert!(!semantic.target_paths.iter().any(|p| p == plugin_path));

    let upgrade = &result.prescriptions[1];
    assert_eq!(upgrade.rule_id, "AI-UPG-01");
    assert_eq!(upgrade.source, "byok_ai");
    assert_eq!(upgrade.primary_action.action_type, "copy");
    let secondary = upgrade
        .secondary_action
        .as_ref()
        .expect("upgrade must offer a quarantine secondary action");
    assert_eq!(secondary.action_type, "quarantine");
    assert!(upgrade.tech_detail.contains("AI 建议，请核实"));
    assert!(
        !upgrade.eli5.trim().is_empty() && !upgrade.eli5.starts_with("大白话"),
        "plain copy should strip redundant prefix: {}",
        upgrade.eli5
    );
    assert!(
        !semantic.eli5.starts_with("大白话"),
        "semantic copy should strip model-emitted prefix: {}",
        semantic.eli5
    );
    assert_eq!(upgrade.affected_skill_ids, vec!["legacy-skill"]);
    assert_eq!(upgrade.target_paths, vec![legacy_path]);
    assert_eq!(upgrade.token_save, 200);

    let duplicate_refs = &result.prescriptions[2];
    assert!(
        duplicate_refs.affected_skill_ids.is_empty(),
        "already-claimed ref must not be claimed twice"
    );
    assert!(duplicate_refs.target_paths.is_empty());
    assert_eq!(duplicate_refs.token_save, 0);

    let user_claims = result
        .prescriptions
        .iter()
        .filter(|rx| rx.affected_skill_ids.iter().any(|id| id == "user-skill"))
        .count();
    assert_eq!(user_claims, 1, "user skill must be claimed exactly once");
    assert!(
        result
            .prescriptions
            .iter()
            .all(|rx| !rx.affected_skill_ids.iter().any(|id| id == "plugin-skill")
                && !rx.target_paths.iter().any(|p| p == plugin_path)),
        "plugin skill must never appear in quarantine targets"
    );
}

#[test]
fn validate_curated_refresh_url_enforces_https_or_localhost() {
    assert_eq!(
        validate_curated_refresh_url(
            "https://raw.githubusercontent.com/gsailing19/agentsense/main/data/curated-upgrades.json"
        )
        .unwrap(),
        "https://raw.githubusercontent.com/gsailing19/agentsense/main/data/curated-upgrades.json"
    );
    assert_eq!(
        validate_curated_refresh_url("http://127.0.0.1:8000/rules.json").unwrap(),
        "http://127.0.0.1:8000/rules.json"
    );
    assert!(validate_curated_refresh_url("http://example.com/rules.json").is_err());
    assert!(validate_curated_refresh_url("file:///etc/passwd").is_err());
}

#[tokio::test]
async fn mock_http_test_connection_and_run_diagnosis_openai_and_anthropic() {
    let data = TempDataDir::new("mock-http");
    let data_dir: &Path = &data.path;
    crate::db::set_config(data_dir, "proxy_mode", "direct").expect("force direct proxy mode");

    // --- OpenAI-compatible test_connection ---------------------------------
    let openai_ok_body = json!({
        "choices": [{ "message": { "content": "OK" } }]
    })
    .to_string();
    let (endpoint, captured) = spawn_mock_http(200, openai_ok_body).await;
    let req = byok_request("openai", "gpt-test", &endpoint);
    let result = test_connection(&req, Some("test-key-123"), data_dir)
        .await
        .expect("openai test_connection");
    assert!(result.ok, "openai probe failed: {}", result.message);
    assert_eq!(result.provider, "openai");
    assert_eq!(result.model, "gpt-test");
    let captured = captured.await.expect("captured openai request");
    let headers = captured.headers.to_ascii_lowercase();
    assert!(
        headers.contains("authorization: bearer test-key-123"),
        "missing bearer auth header: {}",
        captured.headers
    );
    let openai_body = String::from_utf8_lossy(&captured.body);
    assert!(openai_body.contains("\"messages\""));

    // --- Anthropic test_connection -----------------------------------------
    let anthropic_ok_body = json!({
        "content": [{ "type": "text", "text": "OK" }]
    })
    .to_string();
    let (endpoint, captured) = spawn_mock_http(200, anthropic_ok_body).await;
    let req = byok_request("anthropic", "claude-test", &endpoint);
    let result = test_connection(&req, Some("ant-key-123"), data_dir)
        .await
        .expect("anthropic test_connection");
    assert!(result.ok, "anthropic probe failed: {}", result.message);
    let captured = captured.await.expect("captured anthropic request");
    let headers = captured.headers.to_ascii_lowercase();
    assert!(
        headers.contains("x-api-key: ant-key-123"),
        "missing x-api-key header: {}",
        captured.headers
    );
    assert!(
        headers.contains("anthropic-version: 2023-06-01"),
        "missing anthropic-version header: {}",
        captured.headers
    );

    // --- 401 must become a friendly Chinese auth error ---------------------
    let (endpoint, captured) = spawn_mock_http(401, "{\"error\":\"unauthorized\"}".to_string()).await;
    let req = byok_request("openai", "gpt-test", &endpoint);
    let result = test_connection(&req, Some("test-key-123"), data_dir)
        .await
        .expect("401 probe returns Ok(ByokTestResult)");
    assert!(!result.ok);
    assert!(
        result.message.contains("认证失败"),
        "unexpected auth message: {}",
        result.message
    );
    assert!(
        !result.message.contains("test-key-123"),
        "auth error must never echo the secret key"
    );
    let _ = captured.await;

    // --- End-to-end run_diagnosis against a local mock OpenAI server -------
    let diagnosis_reply = json!({
        "summary_eli5": "AI 复诊发现一个重复技能。",
        "findings": [{
            "kind": "semantic_overlap",
            "title": "重复的本地技能",
            "eli5": "大白话：这两个技能功能重叠，停用旧的更省 token。",
            "trim_refs": ["S1"],
            "reason_tech": "两个技能描述高度相似"
        }]
    })
    .to_string();
    let mock_body = json!({
        "choices": [{ "message": { "content": diagnosis_reply } }]
    })
    .to_string();
    let (endpoint, captured) = spawn_mock_http(200, mock_body).await;

    let report = make_report(vec![make_agent(
        "claude-code",
        "Claude Code",
        vec![make_skill(
            "user-skill",
            "claude-code",
            "secret-skill",
            "/Users/alice/.claude/skills/secret-skill",
            "user",
            321,
            "A normal skill working in /Users/alice/agent/write/ project",
        )],
    )]);
    let cfg = ByokConfig {
        enabled: true,
        provider: "openai".to_string(),
        model: "gpt-test".to_string(),
        endpoint,
        has_api_key: true,
        api_key_hint: None,
    };

    let diagnosis = run_diagnosis(&cfg, Some("test-key-123"), &report, data_dir)
        .await
        .expect("run_diagnosis against mock server");
    let captured = captured.await.expect("captured diagnosis request");
    let raw_request = String::from_utf8_lossy(&captured.body);
    assert!(
        !raw_request.contains("/Users/alice"),
        "diagnosis payload must never contain local paths even if embedded in SKILL.md description"
    );
    assert!(
        raw_request.contains("~/agent/write/"),
        "embedded local user paths should be normalized to ~/..."
    );
    assert!(raw_request.contains("S1"), "payload must carry opaque refs");
    assert!(
        !raw_request.contains("SUPERSECRET"),
        "diagnosis payload must never contain secrets"
    );

    assert_eq!(diagnosis.provider, "openai");
    assert_eq!(diagnosis.model, "gpt-test");
    assert_eq!(diagnosis.prescriptions.len(), 1);
    let rx = &diagnosis.prescriptions[0];
    assert_eq!(rx.rule_id, "AI-SEM-01");
    assert_eq!(rx.source, "byok_ai");
    assert_eq!(rx.affected_skill_ids, vec!["user-skill"]);
    assert_eq!(
        rx.target_paths,
        vec!["/Users/alice/.claude/skills/secret-skill"]
    );
    assert_eq!(rx.token_save, 321);
}

#[tokio::test]
async fn english_locale_byok_payload_prompt_and_response_have_zero_cjk() {
    let has_cjk = |s: &str| s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    let data = TempDataDir::new("mock-http-en");
    let data_dir: &Path = &data.path;
    crate::db::set_config(data_dir, "proxy_mode", "direct").expect("force direct proxy mode");

    let report = make_report(vec![make_agent(
        "claude-code",
        "Claude Code",
        vec![make_skill(
            "user-skill",
            "claude-code",
            "secret-skill",
            "/Users/alice/.claude/skills/secret-skill",
            "user",
            240,
            concat!("Use API key ", "sk-live", "-SUPERSECRET999999999999 in /Users/alice/work"),
        )],
    )]);

    let (preview, _) = build_redacted_payload_and_refs_with_locale(
        Some(&report),
        "xai",
        "grok-4-1-fast",
        "https://api.x.ai/v1",
        Locale::En,
    );
    assert!(!has_cjk(&preview.redacted_json), "EN payload leaked CJK: {}", preview.redacted_json);
    assert!(preview.redacted_json.contains("[Sensitive content redacted]"));
    assert!(!preview.redacted_json.contains("SUPERSECRET"));
    assert!(!preview.redacted_json.contains("/Users/alice"));

    // 401 returns English auth error
    let (endpoint, captured) = spawn_mock_http(401, "{\"error\":\"unauthorized\"}".to_string()).await;
    let req = byok_request("openai", "gpt-test", &endpoint);
    let auth_res = test_connection_with_locale(&req, Some("test-key-en"), data_dir, Locale::En)
        .await
        .expect("401 returns Ok(ByokTestResult)");
    assert!(!auth_res.ok);
    assert!(auth_res.message.contains("authentication failed"));
    assert!(!has_cjk(&auth_res.message));
    assert!(!auth_res.message.contains("test-key-en"));
    let _ = captured.await;

    // English diagnosis request sends English system prompt & returns English labels
    let diagnosis_reply = json!({
        "summary_eli5": "Found one redundant local skill.",
        "findings": [{
            "kind": "semantic_overlap",
            "title": "Redundant helper skill",
            "eli5": "ELI5: Both skills cover the same checklist; disabling one saves tokens.",
            "trim_refs": ["S1"],
            "reason_tech": "Overlapping workflow description"
        }]
    })
    .to_string();
    let mock_body = json!({
        "choices": [{ "message": { "content": diagnosis_reply } }]
    })
    .to_string();
    let (endpoint, captured) = spawn_mock_http(200, mock_body).await;

    let cfg = ByokConfig {
        enabled: true,
        provider: "openai".to_string(),
        model: "gpt-test".to_string(),
        endpoint,
        has_api_key: true,
        api_key_hint: None,
    };

    let diag = run_diagnosis_with_locale(&cfg, Some("test-key-en"), &report, data_dir, Locale::En)
        .await
        .expect("EN diagnosis succeeds");
    let captured = captured.await.expect("captured EN request");
    let raw_req = String::from_utf8_lossy(&captured.body);
    assert!(raw_req.contains("You are the configuration review assistant for AgentSense."));
    assert!(!has_cjk(&raw_req), "EN BYOK HTTP prompt leaked CJK");
    assert!(!raw_req.contains("/Users/alice"));

    assert_eq!(diag.prescriptions.len(), 1);
    let rx = &diag.prescriptions[0];
    assert_eq!(rx.kind_label, "Overlap");
    assert!(!rx.eli5.starts_with("ELI5:"));
    assert!(!has_cjk(&rx.impact_text));
    assert!(!has_cjk(&rx.tech_detail));
    assert!(!has_cjk(&rx.primary_action.label));
}
