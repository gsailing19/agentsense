// Auto-generated from contracts/tauri-commands.yaml
// DO NOT EDIT MANUALLY. Run: npx tsx scripts/generate-from-contract.ts

import { invoke } from "@tauri-apps/api/core";

// ── Shared Types ──

export interface SkillBillItem {
  id: string;
  agent_id: string;
  name: string;
  dir_name: string;
  description: string;
  path: string;
  source_tier: "user" | "plugin" | "builtin" | "shared";
  scope: "global" | "project";
  project_name?: string;
  is_symlink: boolean;
  symlink_broken: boolean;
  meta_tokens: number;
  body_bytes: number;
  content_hash: string;
  trimmable: boolean;
  status_note: string;
  prescription_id?: string;
}

export interface McpBillItem {
  id: string;
  agent_id: string;
  name: string;
  config_path: string;
  command: string;
  args: string[];
  estimated_tokens: number;
  has_secret_risk: boolean;
  unpinned_dynamic: boolean;
}

export interface InstructionFileItem {
  agent_id: string;
  path: string;
  scope: "global" | "project";
  bytes: number;
  estimated_tokens: number;
}

export interface AgentBill {
  id: string;
  display_name: string;
  display_root: string;
  kind: "mainstream" | "harness" | "shared_standard";
  instruction_tokens: number;
  skill_meta_tokens: number;
  mcp_tokens: number;
  mcp_count: number;
  skill_count: number;
  instruction_files: InstructionFileItem[];
  skills: SkillBillItem[];
  mcp_servers: McpBillItem[];
}

export interface PrescriptionAction {
  action_type: "quarantine" | "copy" | "reveal";
  label: string;
  copy_text?: string;
  target_paths: string[];
}

export interface UpgradeDiagram {
  grid_compact: boolean;
  left_label: string;
  right_title: string;
  right_meta: string;
}

export interface PrescriptionItem {
  id: string;
  rule_id: string;
  category: "danger" | "upgrade" | "prune";
  severity: "high" | "medium" | "info";
  kind_label: string;
  source: "static_rule" | "curated_upgrade" | "byok_ai";
  title: string;
  eli5: string;
  agents: string[];
  impact_text: string;
  impact_tone: "risk" | "upgrade" | "save";
  score_gain: number;
  token_save: number;
  affected_skill_ids: string[];
  target_paths: string[];
  tech_detail: string;
  diagram?: UpgradeDiagram;
  primary_action: PrescriptionAction;
  secondary_action?: PrescriptionAction;
}

export interface CheckupError {
  agent_id: string;
  path: string;
  message: string;
}

export interface CheckupReport {
  schema_version: string;
  scanned_at: string;
  duration_ms: number;
  scan_root: string;
  base_score: number;
  agents: AgentBill[];
  prescriptions: PrescriptionItem[];
  scan_errors: CheckupError[];
  curated_rules_version: string;
  locale?: string;
}

export interface QuarantineRequest {
  prescription_id?: string;
  display_name: string;
  agent_name: string;
  source_paths: string[];
  skill_ids: string[];
  saved_tokens: number;
}

export interface QuarantineRecord {
  id: string;
  prescription_id?: string;
  display_name: string;
  agent_name: string;
  original_paths: string[];
  quarantined_paths: string[];
  skill_ids: string[];
  saved_tokens: number;
  quarantined_at: string;
}

export interface ByokConfig {
  enabled: boolean;
  provider: "xai" | "gemini" | "deepseek" | "openai" | "anthropic" | "ollama" | "custom";
  model: string;
  endpoint: string;
  has_api_key: boolean;
  api_key_hint?: string;
}

export interface SaveByokConfigRequest {
  enabled: boolean;
  provider: "xai" | "gemini" | "deepseek" | "openai" | "anthropic" | "ollama" | "custom";
  model: string;
  endpoint: string;
  api_key?: string;
}

export interface ByokTestResult {
  ok: boolean;
  provider: string;
  model: string;
  latency_ms: number;
  message: string;
}

export interface ByokPayloadPreview {
  provider: string;
  model: string;
  local_only: boolean;
  estimated_prompt_tokens: number;
  redacted_json: string;
}

export interface ByokDiagnosisResult {
  provider: string;
  model: string;
  generated_at: string;
  summary_eli5: string;
  prescriptions: PrescriptionItem[];
}

export interface CuratedRulesInfo {
  version: string;
  mapping_count: number;
  static_rule_count: number;
  source: "builtin" | "cached_remote";
  last_updated_at?: string;
}

export interface ProxyState {
  proxy_url?: string;
  proxy_type?: string;
  port?: number;
  verified: boolean;
  method?: string;
}

export interface CheckupProgressEvent {
  phase: "detecting" | "scanning" | "auditing" | "saving" | "done" | "error";
  agent_id?: string;
  detail: string;
  completed: number;
  total: number;
}

export interface BackupAssetItem {
  id: string;
  kind: "instruction" | "skill" | "mcp_config";
  agent_id: string;
  display_name: string;
  source_path: string;
  archive_path: string;
  bytes: number;
  estimated_tokens: number;
  redacted: boolean;
}

export interface BackupExcludedItem {
  source_path: string;
  agent_id: string;
  reason: "secret_risk" | "broken_symlink" | "unreadable" | "outside_allowlist";
}

export interface BackupPreview {
  generated_at: string;
  archive_name: string;
  target_dir: string;
  suggested_path: string;
  agent_count: number;
  asset_count: number;
  file_count: number;
  total_bytes: number;
  redacted_secret_count: number;
  assets: BackupAssetItem[];
  excluded: BackupExcludedItem[];
}

export interface BackupExportResult {
  archive_name: string;
  archive_path: string;
  asset_count: number;
  file_count: number;
  bytes: number;
  sha256: string;
  redacted_secret_count: number;
  exported_at: string;
}

// ── Type-safe Command Wrappers ──

export async function run_checkup(scanRoot?: string, locale?: string): Promise<CheckupReport> {
  return invoke("run_checkup", { scanRoot, locale });
}

export async function load_checkup(): Promise<CheckupReport | null> {
  return invoke("load_checkup");
}

export async function cancel_checkup(): Promise<void> {
  return invoke("cancel_checkup");
}

export async function list_quarantine(): Promise<QuarantineRecord[]> {
  return invoke("list_quarantine");
}

export async function quarantine_item(req: QuarantineRequest): Promise<QuarantineRecord> {
  return invoke("quarantine_item", { req });
}

export async function restore_quarantine_item(quarantineId: string): Promise<QuarantineRecord> {
  return invoke("restore_quarantine_item", { quarantineId });
}

export async function purge_quarantine_item(quarantineId: string): Promise<void> {
  return invoke("purge_quarantine_item", { quarantineId });
}

export async function reveal_in_finder(path: string): Promise<void> {
  return invoke("reveal_in_finder", { path });
}

export async function get_byok_config(): Promise<ByokConfig> {
  return invoke("get_byok_config");
}

export async function save_byok_config(req: SaveByokConfigRequest): Promise<ByokConfig> {
  return invoke("save_byok_config", { req });
}

export async function delete_byok_key(provider: string): Promise<ByokConfig> {
  return invoke("delete_byok_key", { provider });
}

export async function test_byok_connection(req: SaveByokConfigRequest, locale?: string): Promise<ByokTestResult> {
  return invoke("test_byok_connection", { req, locale });
}

export async function preview_byok_payload(locale?: string): Promise<ByokPayloadPreview> {
  return invoke("preview_byok_payload", { locale });
}

export async function run_byok_diagnosis(locale?: string): Promise<ByokDiagnosisResult> {
  return invoke("run_byok_diagnosis", { locale });
}

export async function get_curated_rules_info(): Promise<CuratedRulesInfo> {
  return invoke("get_curated_rules_info");
}

export async function refresh_curated_rules(): Promise<CuratedRulesInfo> {
  return invoke("refresh_curated_rules");
}

export async function get_app_config(key: string): Promise<string | null> {
  return invoke("get_app_config", { key });
}

export async function set_app_config(key: string, value: string): Promise<void> {
  return invoke("set_app_config", { key, value });
}

export async function sync_native_menu(locale: string): Promise<void> {
  return invoke("sync_native_menu", { locale });
}

export async function get_proxy_state(): Promise<ProxyState> {
  return invoke("get_proxy_state");
}

export async function preview_local_backup(): Promise<BackupPreview> {
  return invoke("preview_local_backup");
}

export async function export_local_backup(): Promise<BackupExportResult> {
  return invoke("export_local_backup");
}

// ── Event Payload Map ──

export interface ContractEventPayload {
  "checkup:progress": CheckupProgressEvent;
  "checkup:complete": CheckupReport;
  "proxy:state-changed": ProxyState;
  "menu:run-checkup": void;
  "menu:open-prefs": void;
  "menu:open-about": void;
  "menu:switch-view": string;
}
