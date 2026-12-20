// Auto-generated from contracts/tauri-commands.yaml
// DO NOT EDIT MANUALLY. Run: npx tsx scripts/generate-from-contract.ts

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillBillItem {
    pub id: String,
    pub agent_id: String,
    pub name: String,
    pub dir_name: String,
    pub description: String,
    pub path: String,
    /// Valid values: user | plugin | builtin | shared
    pub source_tier: String,
    /// Valid values: global | project
    pub scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    pub is_symlink: bool,
    pub symlink_broken: bool,
    pub meta_tokens: i64,
    pub body_bytes: i64,
    pub content_hash: String,
    pub trimmable: bool,
    pub status_note: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescription_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpBillItem {
    pub id: String,
    pub agent_id: String,
    pub name: String,
    pub config_path: String,
    pub command: String,
    pub args: Vec<String>,
    pub estimated_tokens: i64,
    pub has_secret_risk: bool,
    pub unpinned_dynamic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstructionFileItem {
    pub agent_id: String,
    pub path: String,
    /// Valid values: global | project
    pub scope: String,
    pub bytes: i64,
    pub estimated_tokens: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentBill {
    pub id: String,
    pub display_name: String,
    pub display_root: String,
    /// Valid values: mainstream | harness | shared_standard
    pub kind: String,
    pub instruction_tokens: i64,
    pub skill_meta_tokens: i64,
    pub mcp_tokens: i64,
    pub mcp_count: i64,
    pub skill_count: i64,
    pub instruction_files: Vec<InstructionFileItem>,
    pub skills: Vec<SkillBillItem>,
    pub mcp_servers: Vec<McpBillItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrescriptionAction {
    /// Valid values: quarantine | copy | reveal
    pub action_type: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy_text: Option<String>,
    pub target_paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpgradeDiagram {
    pub grid_compact: bool,
    pub left_label: String,
    pub right_title: String,
    pub right_meta: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrescriptionItem {
    pub id: String,
    pub rule_id: String,
    /// Valid values: danger | upgrade | prune
    pub category: String,
    /// Valid values: high | medium | info
    pub severity: String,
    pub kind_label: String,
    /// Valid values: static_rule | curated_upgrade | byok_ai
    pub source: String,
    pub title: String,
    pub eli5: String,
    pub agents: Vec<String>,
    pub impact_text: String,
    /// Valid values: risk | upgrade | save
    pub impact_tone: String,
    pub score_gain: i64,
    pub token_save: i64,
    pub affected_skill_ids: Vec<String>,
    pub target_paths: Vec<String>,
    pub tech_detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagram: Option<UpgradeDiagram>,
    pub primary_action: PrescriptionAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_action: Option<PrescriptionAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckupError {
    pub agent_id: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckupReport {
    pub schema_version: String,
    pub scanned_at: String,
    pub duration_ms: i64,
    pub scan_root: String,
    pub base_score: i64,
    pub agents: Vec<AgentBill>,
    pub prescriptions: Vec<PrescriptionItem>,
    pub scan_errors: Vec<CheckupError>,
    pub curated_rules_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescription_id: Option<String>,
    pub display_name: String,
    pub agent_name: String,
    pub source_paths: Vec<String>,
    pub skill_ids: Vec<String>,
    pub saved_tokens: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prescription_id: Option<String>,
    pub display_name: String,
    pub agent_name: String,
    pub original_paths: Vec<String>,
    pub quarantined_paths: Vec<String>,
    pub skill_ids: Vec<String>,
    pub saved_tokens: i64,
    pub quarantined_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ByokConfig {
    pub enabled: bool,
    /// Valid values: xai | gemini | deepseek | openai | anthropic | ollama | custom
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    pub has_api_key: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveByokConfigRequest {
    pub enabled: bool,
    /// Valid values: xai | gemini | deepseek | openai | anthropic | ollama | custom
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ByokTestResult {
    pub ok: bool,
    pub provider: String,
    pub model: String,
    pub latency_ms: i64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ByokPayloadPreview {
    pub provider: String,
    pub model: String,
    pub local_only: bool,
    pub estimated_prompt_tokens: i64,
    pub redacted_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ByokDiagnosisResult {
    pub provider: String,
    pub model: String,
    pub generated_at: String,
    pub summary_eli5: String,
    pub prescriptions: Vec<PrescriptionItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CuratedRulesInfo {
    pub version: String,
    pub mapping_count: i64,
    pub static_rule_count: i64,
    /// Valid values: builtin | cached_remote
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<i64>,
    pub verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckupProgressEvent {
    /// Valid values: detecting | scanning | auditing | saving | done | error
    pub phase: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<String>,
    pub detail: String,
    pub completed: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupAssetItem {
    pub id: String,
    /// Valid values: instruction | skill | mcp_config
    pub kind: String,
    pub agent_id: String,
    pub display_name: String,
    pub source_path: String,
    pub archive_path: String,
    pub bytes: i64,
    pub estimated_tokens: i64,
    pub redacted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupExcludedItem {
    pub source_path: String,
    pub agent_id: String,
    /// Valid values: secret_risk | broken_symlink | unreadable | outside_allowlist
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupPreview {
    pub generated_at: String,
    pub archive_name: String,
    pub target_dir: String,
    pub suggested_path: String,
    pub agent_count: i64,
    pub asset_count: i64,
    pub file_count: i64,
    pub total_bytes: i64,
    pub redacted_secret_count: i64,
    pub assets: Vec<BackupAssetItem>,
    pub excluded: Vec<BackupExcludedItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupExportResult {
    pub archive_name: String,
    pub archive_path: String,
    pub asset_count: i64,
    pub file_count: i64,
    pub bytes: i64,
    pub sha256: String,
    pub redacted_secret_count: i64,
    pub exported_at: String,
}

