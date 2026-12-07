import type {
  BundleManifest,
  ConversionSummary,
  ConvertRequest,
  ConvertResponse,
  DagJobNode,
  DagPreview,
  DagWave,
  Diagnostic,
  FeatureMatrixEntry,
  MappingStatus,
  Readiness,
  SecretChecklist,
  SecretChecklistItem,
  Severity,
  SupplyChainPinStatus,
  SupplyChainRef,
  SupplyChainRisk,
  WorkerRequestMessage,
  WorkerResponseMessage,
} from '../types';
import { PLATFORM_MAP } from '../data/platforms';

interface WasmModule {
  default: () => Promise<unknown>;
  convert_pipeline: (requestJson: string) => string;
}

let wasmModulePromise: Promise<WasmModule> | null = null;

async function loadWasm(): Promise<WasmModule> {
  if (!wasmModulePromise) {
    wasmModulePromise = (async () => {
      const mod = (await import('../wasm-pkg/pipeline_wasm.js')) as unknown as WasmModule;
      if (typeof mod.default === 'function') {
        await mod.default();
      }
      if (typeof mod.convert_pipeline !== 'function') {
        throw new Error('WASM module does not export convert_pipeline(json)');
      }
      return mod;
    })().catch((err) => {
      wasmModulePromise = null;
      throw err;
    });
  }
  return wasmModulePromise;
}

function normalizeReadiness(raw: unknown): Readiness {
  if (raw === 'ready' || raw === 'review_required' || raw === 'blocked') {
    return raw;
  }
  return 'review_required';
}

function normalizeStatus(raw: unknown): MappingStatus {
  if (
    raw === 'exact' ||
    raw === 'equivalent_with_conditions' ||
    raw === 'partial' ||
    raw === 'unsupported' ||
    raw === 'blocked' ||
    raw === 'unknown'
  ) {
    return raw;
  }
  return 'unknown';
}

function normalizeSeverity(raw: unknown): Severity {
  if (raw === 'info' || raw === 'warning' || raw === 'blocker') {
    return raw;
  }
  if (raw === 'error' || raw === 'critical') {
    return 'blocker';
  }
  return 'warning';
}

function normalizePinStatus(raw: unknown): SupplyChainPinStatus {
  if (
    raw === 'sha_pinned' ||
    raw === 'version_tagged' ||
    raw === 'unpinned_floating' ||
    raw === 'local_relative'
  ) {
    return raw;
  }
  return 'unpinned_floating';
}

function normalizeSupplyChainRisk(raw: unknown): SupplyChainRisk {
  if (raw === 'low' || raw === 'medium' || raw === 'high') {
    return raw;
  }
  return 'medium';
}

function normalizeSupplyChainRefs(raw: unknown): SupplyChainRef[] {
  if (!Array.isArray(raw)) {
    return [];
  }
  return raw.map((item) => {
    const obj = (item && typeof item === 'object' ? item : {}) as Record<string, unknown>;
    const recEn = String(obj.recommendation_en ?? '');
    return {
      kind: String(obj.kind ?? 'reference'),
      reference: String(obj.reference ?? ''),
      pin_status: normalizePinStatus(obj.pin_status),
      risk: normalizeSupplyChainRisk(obj.risk),
      location: String(obj.location ?? ''),
      recommendation_en: recEn,
      recommendation_de: String(obj.recommendation_de ?? recEn),
    };
  });
}

function normalizeDagPreview(raw: unknown): DagPreview {
  if (!raw || typeof raw !== 'object') {
    return {
      total_waves: 0,
      total_edges: 0,
      critical_path_len: 0,
      has_cycle: false,
      waves: [],
    };
  }

  const obj = raw as Record<string, unknown>;
  const waves: DagWave[] = Array.isArray(obj.waves)
    ? obj.waves.map((w, idx) => {
        const waveObj = (w && typeof w === 'object' ? w : {}) as Record<string, unknown>;
        const jobs: DagJobNode[] = Array.isArray(waveObj.jobs)
          ? waveObj.jobs.map((j, jIdx) => {
              const jobObj = (j && typeof j === 'object' ? j : {}) as Record<string, unknown>;
              const id = typeof jobObj.id === 'string' && jobObj.id.length > 0 ? jobObj.id : `job_${jIdx}`;
              return {
                id,
                name: typeof jobObj.name === 'string' && jobObj.name.length > 0 ? jobObj.name : id,
                stage: typeof jobObj.stage === 'string' && jobObj.stage.length > 0 ? jobObj.stage : null,
                depends_on: Array.isArray(jobObj.depends_on)
                  ? jobObj.depends_on.map((dep) => String(dep))
                  : [],
                steps_count: typeof jobObj.steps_count === 'number' ? jobObj.steps_count : 0,
                has_approval_gate: jobObj.has_approval_gate === true,
                environment:
                  typeof jobObj.environment === 'string' && jobObj.environment.length > 0
                    ? jobObj.environment
                    : null,
                has_matrix: jobObj.has_matrix === true,
                secrets_count: typeof jobObj.secrets_count === 'number' ? jobObj.secrets_count : 0,
                services_count: typeof jobObj.services_count === 'number' ? jobObj.services_count : 0,
              };
            })
          : [];
        return {
          wave_index: typeof waveObj.wave_index === 'number' ? waveObj.wave_index : idx,
          jobs,
        };
      })
    : [];

  return {
    total_waves: typeof obj.total_waves === 'number' ? obj.total_waves : waves.length,
    total_edges: typeof obj.total_edges === 'number' ? obj.total_edges : 0,
    critical_path_len: typeof obj.critical_path_len === 'number' ? obj.critical_path_len : waves.length,
    has_cycle: obj.has_cycle === true,
    waves,
  };
}

function normalizeSecretChecklist(raw: unknown): SecretChecklist {
  if (!raw || typeof raw !== 'object') {
    return {
      total_secrets: 0,
      rotation_required_count: 0,
      items: [],
      env_example: '',
      setup_script: '',
    };
  }
  const obj = raw as Record<string, unknown>;
  const items: SecretChecklistItem[] = Array.isArray(obj.items)
    ? obj.items.map((entry: unknown) => {
        const item = (entry ?? {}) as Record<string, unknown>;
        return {
          name: String(item.name ?? ''),
          used_in_jobs: Array.isArray(item.used_in_jobs)
            ? item.used_in_jobs.map((j) => String(j))
            : [],
          was_redacted_literal: item.was_redacted_literal === true,
          target_cli_command: String(item.target_cli_command ?? ''),
          setup_hint_en: String(item.setup_hint_en ?? ''),
          setup_hint_de: String(item.setup_hint_de ?? item.setup_hint_en ?? ''),
        };
      })
    : [];
  return {
    total_secrets: typeof obj.total_secrets === 'number' ? obj.total_secrets : items.length,
    rotation_required_count:
      typeof obj.rotation_required_count === 'number'
        ? obj.rotation_required_count
        : items.filter((i) => i.was_redacted_literal).length,
    items,
    env_example: typeof obj.env_example === 'string' ? obj.env_example : '',
    setup_script: typeof obj.setup_script === 'string' ? obj.setup_script : '',
  };
}

function normalizeResponse(raw: Record<string, unknown>, req: ConvertRequest): ConvertResponse {
  const targetFilename =
    typeof raw.target_filename === 'string' && raw.target_filename.length > 0
      ? raw.target_filename
      : PLATFORM_MAP[req.target_platform].defaultFile;

  const readiness = normalizeReadiness(raw.readiness);

  const diagnostics: Diagnostic[] = Array.isArray(raw.diagnostics)
    ? raw.diagnostics.map((d: Record<string, unknown>) => ({
        code: String(d.code ?? 'DIAG'),
        severity: normalizeSeverity(d.severity),
        status: normalizeStatus(d.status),
        feature: String(d.feature ?? 'pipeline'),
        source_line: typeof d.source_line === 'number' ? d.source_line : null,
        source_path: String(d.source_path ?? ''),
        message_en: String(d.message_en ?? d.message ?? ''),
        message_de: String(d.message_de ?? d.message_en ?? d.message ?? ''),
        manual_step_en: String(d.manual_step_en ?? d.remediation ?? ''),
        manual_step_de: String(d.manual_step_de ?? d.manual_step_en ?? d.remediation ?? ''),
      }))
    : [];

  const featureMatrix: FeatureMatrixEntry[] = Array.isArray(raw.feature_matrix)
    ? raw.feature_matrix.map((row: Record<string, unknown>) => ({
        feature: String(row.feature ?? ''),
        status: normalizeStatus(row.status),
        detail_en: String(row.detail_en ?? row.notes ?? ''),
        detail_de: String(row.detail_de ?? row.detail_en ?? row.notes ?? ''),
      }))
    : [];

  const supplyChainRefs = normalizeSupplyChainRefs(raw.supply_chain_refs);
  const secretChecklist = normalizeSecretChecklist(raw.secret_checklist);

  const dagPreview = normalizeDagPreview(raw.dag_preview);

  const rawSummary = (raw.summary ?? {}) as Record<string, unknown>;
  const summary: ConversionSummary = {
    jobs_total: typeof rawSummary.jobs_total === 'number' ? rawSummary.jobs_total : 0,
    steps_total: typeof rawSummary.steps_total === 'number' ? rawSummary.steps_total : 0,
    secrets_referenced:
      typeof rawSummary.secrets_referenced === 'number' ? rawSummary.secrets_referenced : 0,
    secret_literals_redacted:
      typeof rawSummary.secret_literals_redacted === 'number'
        ? rawSummary.secret_literals_redacted
        : 0,
    exact_count: typeof rawSummary.exact_count === 'number' ? rawSummary.exact_count : 0,
    equivalent_count:
      typeof rawSummary.equivalent_count === 'number' ? rawSummary.equivalent_count : 0,
    partial_count: typeof rawSummary.partial_count === 'number' ? rawSummary.partial_count : 0,
    unsupported_count:
      typeof rawSummary.unsupported_count === 'number' ? rawSummary.unsupported_count : 0,
    blocked_count: typeof rawSummary.blocked_count === 'number' ? rawSummary.blocked_count : 0,
  };

  const rawManifest = (raw.manifest ?? {}) as Record<string, unknown>;
  const manifest: BundleManifest = {
    schema_version:
      typeof rawManifest.schema_version === 'string' ? rawManifest.schema_version : '1.0',
    source_platform:
      typeof rawManifest.source_platform === 'string'
        ? rawManifest.source_platform
        : req.source_platform,
    target_platform:
      typeof rawManifest.target_platform === 'string'
        ? rawManifest.target_platform
        : req.target_platform,
    target_filename:
      typeof rawManifest.target_filename === 'string'
        ? rawManifest.target_filename
        : targetFilename,
    readiness: normalizeReadiness(rawManifest.readiness ?? readiness),
    secrets_referenced:
      typeof rawManifest.secrets_referenced === 'number'
        ? rawManifest.secrets_referenced
        : summary.secrets_referenced,
    secret_literals_redacted:
      typeof rawManifest.secret_literals_redacted === 'number'
        ? rawManifest.secret_literals_redacted
        : summary.secret_literals_redacted,
    local_only: rawManifest.local_only !== false,
  };

  return {
    ok: raw.ok !== false,
    error: typeof raw.error === 'string' ? raw.error : null,
    ir_schema_version:
      typeof raw.ir_schema_version === 'string' ? raw.ir_schema_version : 'pipeline-ir/v1',
    engine_version: typeof raw.engine_version === 'string' ? raw.engine_version : '0.8.0',
    source_platform:
      typeof raw.source_platform === 'string' ? raw.source_platform : req.source_platform,
    target_platform:
      typeof raw.target_platform === 'string' ? raw.target_platform : req.target_platform,
    target_filename: targetFilename,
    readiness,
    output_yaml: typeof raw.output_yaml === 'string' ? raw.output_yaml : '',
    sanitized_source_yaml:
      typeof raw.sanitized_source_yaml === 'string' ? raw.sanitized_source_yaml : '',
    summary,
    diagnostics,
    feature_matrix: featureMatrix,
    supply_chain_refs: supplyChainRefs,
    secret_checklist: secretChecklist,
    dag_preview: dagPreview,
    report_markdown_en:
      typeof raw.report_markdown_en === 'string' ? raw.report_markdown_en : '',
    report_markdown_de:
      typeof raw.report_markdown_de === 'string'
        ? raw.report_markdown_de
        : typeof raw.report_markdown_en === 'string'
          ? raw.report_markdown_en
          : '',
    rollback_guide_en: typeof raw.rollback_guide_en === 'string' ? raw.rollback_guide_en : '',
    rollback_guide_de:
      typeof raw.rollback_guide_de === 'string'
        ? raw.rollback_guide_de
        : typeof raw.rollback_guide_en === 'string'
          ? raw.rollback_guide_en
          : '',
    manifest,
  };
}

self.onmessage = async (event: MessageEvent<WorkerRequestMessage>) => {
  const message = event.data;
  if (!message || message.type !== 'convert') {
    return;
  }

  try {
    const wasm = await loadWasm();
    const rawOutput = wasm.convert_pipeline(JSON.stringify(message.payload));
    const parsed = JSON.parse(rawOutput) as Record<string, unknown>;
    const normalized = normalizeResponse(parsed, message.payload);
    const reply: WorkerResponseMessage = {
      id: message.id,
      ok: true,
      data: normalized,
    };
    self.postMessage(reply);
  } catch (err) {
    const reply: WorkerResponseMessage = {
      id: message.id,
      ok: false,
      error: err instanceof Error ? err.message : String(err),
    };
    self.postMessage(reply);
  }
};
