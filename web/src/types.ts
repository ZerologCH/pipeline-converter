export type Platform =
  | 'github-actions'
  | 'gitlab-ci'
  | 'forgejo-actions'
  | 'gitea-actions'
  | 'woodpecker-ci'
  | 'drone-ci'
  | 'jenkins-declarative'
  | 'azure-pipelines'
  | 'bitbucket-pipelines'
  | 'circleci'
  | 'tekton'
  | 'argo-workflows';

export type Lang = 'en' | 'de';
export type Theme = 'light' | 'dark';

export type Readiness = 'ready' | 'review_required' | 'blocked';

export type MappingStatus =
  | 'exact'
  | 'equivalent_with_conditions'
  | 'partial'
  | 'unsupported'
  | 'blocked'
  | 'unknown';

export type Severity = 'info' | 'warning' | 'blocker';

export interface ConvertOptions {
  strict_supply_chain_pins: boolean;
  annotate_yaml: boolean;
  default_runner?: string;
  default_image?: string;
}

export interface ConvertRequest {
  source_platform: Platform;
  target_platform: Platform;
  input_yaml: string;
  filename?: string;
  options: ConvertOptions;
}

export interface ConversionSummary {
  jobs_total: number;
  steps_total: number;
  secrets_referenced: number;
  secret_literals_redacted: number;
  exact_count: number;
  equivalent_count: number;
  partial_count: number;
  unsupported_count: number;
  blocked_count: number;
}

export interface Diagnostic {
  code: string;
  severity: Severity;
  status: MappingStatus;
  feature: string;
  source_line: number | null;
  source_path: string;
  message_en: string;
  message_de: string;
  manual_step_en: string;
  manual_step_de: string;
}

export interface FeatureMatrixEntry {
  feature: string;
  status: MappingStatus;
  detail_en: string;
  detail_de: string;
}

export interface BundleManifest {
  schema_version: string;
  source_platform: string;
  target_platform: string;
  target_filename: string;
  readiness: Readiness;
  secrets_referenced: number;
  secret_literals_redacted: number;
  local_only: boolean;
}

export interface DagJobNode {
  id: string;
  name: string;
  stage: string | null;
  depends_on: string[];
  steps_count: number;
  has_approval_gate: boolean;
  environment: string | null;
  has_matrix: boolean;
  secrets_count: number;
  services_count: number;
}

export interface DagWave {
  wave_index: number;
  jobs: DagJobNode[];
}

export interface DagPreview {
  total_waves: number;
  total_edges: number;
  critical_path_len: number;
  has_cycle: boolean;
  waves: DagWave[];
}

export interface DetectPlatformResult {
  detected: boolean;
  platform: Platform | null;
  confidence: 'high' | 'medium' | 'none';
  reason_en: string;
  reason_de: string;
}

export type SupplyChainPinStatus =
  | 'sha_pinned'
  | 'version_tagged'
  | 'unpinned_floating'
  | 'local_relative';

export type SupplyChainRisk = 'low' | 'medium' | 'high';

export interface SupplyChainRef {
  kind: string;
  reference: string;
  pin_status: SupplyChainPinStatus;
  risk: SupplyChainRisk;
  location: string;
  recommendation_en: string;
  recommendation_de: string;
}

export interface SecretChecklistItem {
  name: string;
  used_in_jobs: string[];
  was_redacted_literal: boolean;
  target_cli_command: string;
  setup_hint_en: string;
  setup_hint_de: string;
}

export interface SecretChecklist {
  total_secrets: number;
  rotation_required_count: number;
  items: SecretChecklistItem[];
  env_example: string;
  setup_script: string;
}

export interface ConvertResponse {
  ok: boolean;
  error: string | null;
  ir_schema_version: string;
  engine_version: string;
  source_platform: string;
  target_platform: string;
  target_filename: string;
  readiness: Readiness;
  output_yaml: string;
  sanitized_source_yaml: string;
  summary: ConversionSummary;
  diagnostics: Diagnostic[];
  feature_matrix: FeatureMatrixEntry[];
  supply_chain_refs: SupplyChainRef[];
  secret_checklist?: SecretChecklist;
  dag_preview: DagPreview;
  report_markdown_en: string;
  report_markdown_de: string;
  rollback_guide_en: string;
  rollback_guide_de: string;
  manifest: BundleManifest;
}

export interface WorkerRequestMessage {
  id: string;
  type: 'convert';
  payload: ConvertRequest;
}

export interface WorkerResponseMessage {
  id: string;
  ok: boolean;
  data?: ConvertResponse;
  error?: string;
}
