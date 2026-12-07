pub mod dag;
pub mod detect;
pub mod exporters;
pub mod expressions;
pub mod ir;
pub mod model;
pub mod parsers;
pub mod report;
pub mod sarif;
pub mod secret_checklist;
pub mod secrets;
pub mod security;
pub mod supply_chain;
pub mod validator;
pub mod yaml_safe;

use std::str::FromStr;

pub use dag::{build_dag_mermaid, build_dag_preview};
pub use detect::{detect_platform, detect_platform_json};
pub use model::{
    engine_metadata, supported_directions, BundleManifest, ConversionSummary, ConvertOptions,
    ConvertRequest, ConvertResponse, DagJobNode, DagPreview, DagWave, DetectPlatformResponse,
    Diagnostic, EngineMetadata, FeatureMatrixEntry, FeatureStatus, Platform, PlatformInfo,
    Readiness, SecretChecklist, SecretChecklistItem, Severity, SupplyChainRef, ENGINE_VERSION,
    IR_SCHEMA_VERSION,
};
pub use sarif::{build_sarif_report, build_validate_sarif_report};
pub use secret_checklist::build_secret_checklist;
pub use supply_chain::build_supply_chain_refs;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ValidateResponse {
    pub ok: bool,
    pub platform: String,
    pub jobs_total: usize,
    pub steps_total: usize,
    pub secrets_referenced: usize,
    pub secret_literals_detected: usize,
    pub diagnostics: Vec<Diagnostic>,
    pub supply_chain_refs: Vec<SupplyChainRef>,
    pub error: Option<String>,
}

/// Convert a CI/CD pipeline from `source_platform` to `target_platform`.
pub fn convert_pipeline(req: ConvertRequest) -> ConvertResponse {
    let source = match Platform::from_str(&req.source_platform) {
        Ok(p) => p,
        Err(msg) => {
            return ConvertResponse::error_response(
                &req.source_platform,
                &req.target_platform,
                "",
                msg,
                vec![],
            );
        }
    };

    let target = match Platform::from_str(&req.target_platform) {
        Ok(p) => p,
        Err(msg) => {
            return ConvertResponse::error_response(
                source.id(),
                &req.target_platform,
                "",
                msg,
                vec![],
            );
        }
    };

    let target_filename = target.default_filename();

    if source == target {
        let msg = format!(
            "source_platform and target_platform must differ (both were '{}')",
            source.id()
        );
        return ConvertResponse::error_response(
            source.id(),
            target.id(),
            target_filename,
            msg,
            vec![],
        );
    }

    // 1 & 2. Safe input validation + parsing into Pipeline IR v1
    let (mut parse_out, line_index) = if source == Platform::JenkinsDeclarative {
        let line_index = match yaml_safe::validate_raw_input_limits(
            &req.input_yaml,
            req.filename.as_deref(),
        ) {
            Ok(idx) => idx,
            Err(err) => {
                let diag = Diagnostic {
                    code: err.code().to_string(),
                    severity: Severity::Blocker,
                    status: FeatureStatus::Blocked,
                    feature: "security_parsing".to_string(),
                    source_line: err.line(),
                    source_path: "input".to_string(),
                    message_en: err.to_string(),
                    message_de: format!("Sichere Eingabeprüfung fehlgeschlagen: {}", err),
                    manual_step_en:
                        "Provide a valid, non-malicious Jenkinsfile under 2 MiB with safe nesting depth."
                            .to_string(),
                    manual_step_de:
                        "Stellen Sie ein gültiges, sicheres Jenkinsfile unter 2 MiB mit zulässiger Verschachtelungstiefe bereit."
                            .to_string(),
                };
                return ConvertResponse::error_response(
                    source.id(),
                    target.id(),
                    target_filename,
                    err.to_string(),
                    vec![diag],
                );
            }
        };

        let out = match parsers::jenkins::parse(&req.input_yaml, &line_index) {
            Ok(out) => out,
            Err(err_msg) => {
                let diag = Diagnostic {
                    code: "PL-PARSE-STRUCTURE".to_string(),
                    severity: Severity::Blocker,
                    status: FeatureStatus::Blocked,
                    feature: "parsing".to_string(),
                    source_line: Some(1),
                    source_path: "root".to_string(),
                    message_en: err_msg.clone(),
                    message_de: format!(
                        "Jenkinsfile-Struktur konnte nicht gelesen werden: {}",
                        err_msg
                    ),
                    manual_step_en:
                        "Verify the input is a valid Declarative Jenkinsfile ('pipeline { ... }') or Scripted Jenkinsfile ('node { ... }')."
                            .to_string(),
                    manual_step_de:
                        "Prüfen Sie, ob die Eingabe einem gültigen deklarativen Jenkinsfile ('pipeline { ... }') oder Scripted Jenkinsfile ('node { ... }') entspricht."
                            .to_string(),
                };
                return ConvertResponse::error_response(
                    source.id(),
                    target.id(),
                    target_filename,
                    err_msg,
                    vec![diag],
                );
            }
        };
        (out, line_index)
    } else {
        let parsed = match yaml_safe::parse_yaml_safe(&req.input_yaml, req.filename.as_deref()) {
            Ok(p) => p,
            Err(err) => {
                let diag = Diagnostic {
                    code: err.code().to_string(),
                    severity: Severity::Blocker,
                    status: FeatureStatus::Blocked,
                    feature: "security_parsing".to_string(),
                    source_line: err.line(),
                    source_path: "input".to_string(),
                    message_en: err.to_string(),
                    message_de: format!("Sichere YAML-Prüfung fehlgeschlagen: {}", err),
                    manual_step_en:
                        "Provide a valid, non-malicious YAML pipeline under 2 MiB with safe nesting and anchor limits."
                            .to_string(),
                    manual_step_de:
                        "Stellen Sie eine gültige, sichere YAML-Pipeline unter 2 MiB mit zulässiger Verschachtelung und Anchor-Grenzen bereit."
                            .to_string(),
                };
                return ConvertResponse::error_response(
                    source.id(),
                    target.id(),
                    target_filename,
                    err.to_string(),
                    vec![diag],
                );
            }
        };

        let out = match parsers::parse_pipeline(source, &parsed) {
            Ok(out) => out,
            Err(err_msg) => {
                let diag = Diagnostic {
                    code: "PL-PARSE-STRUCTURE".to_string(),
                    severity: Severity::Blocker,
                    status: FeatureStatus::Blocked,
                    feature: "parsing".to_string(),
                    source_line: Some(1),
                    source_path: "root".to_string(),
                    message_en: err_msg.clone(),
                    message_de: format!("Pipeline-Struktur konnte nicht gelesen werden: {}", err_msg),
                    manual_step_en: format!(
                        "Verify the input matches valid {} YAML syntax.",
                        source.display_name()
                    ),
                    manual_step_de: format!(
                        "Prüfen Sie, ob die Eingabe gültiger {}-YAML-Syntax entspricht.",
                        source.display_name()
                    ),
                };
                return ConvertResponse::error_response(
                    source.id(),
                    target.id(),
                    target_filename,
                    err_msg,
                    vec![diag],
                );
            }
        };
        (out, parsed.line_index)
    };

    let mut diagnostics = parse_out.diagnostics;

    // 3. CRITICAL: Scan & redact literal secret values across entire IR before export
    let secret_report = secrets::scan_and_redact_ir(&mut parse_out.ir, &line_index);
    diagnostics.extend(secret_report.diagnostics);

    // 4. Security, supply-chain pinning, approval gate, permissions & DAG cycle analysis
    let sec_diags = security::analyze_security_and_governance(
        &parse_out.ir,
        target,
        &req.options,
        &line_index,
    );
    diagnostics.extend(sec_diags);

    // 4b. Deterministic topological execution DAG preview, supply-chain pin audit & zero-value secret checklist (static, post-redaction)
    let dag_preview = dag::build_dag_preview(&parse_out.ir);
    let supply_chain_refs = supply_chain::build_supply_chain_refs(&parse_out.ir);
    let secret_checklist = secret_checklist::build_secret_checklist(
        &parse_out.ir,
        target,
        &secret_report.redacted_secret_names,
        &secret_report.redacted_raw_values,
    );
    let sanitized_source_yaml =
        secrets::redact_raw_source(&req.input_yaml, &secret_report.redacted_raw_values);

    // 5. Export to target platform format
    let export_out = exporters::export_pipeline(&parse_out.ir, target, &req.options);
    diagnostics.extend(export_out.diagnostics);

    // 6. Enforce zero secret leak & validate output structure
    let safe_yaml =
        validator::enforce_zero_secret_leak(&export_out.yaml, &secret_report.redacted_raw_values);
    let val_diags =
        validator::validate_output_yaml(target, &safe_yaml, &secret_report.redacted_raw_values);
    diagnostics.extend(val_diags);

    // 7. Build reports, feature matrix, readiness, and manifest
    let bundle = report::build_reports_and_manifest(
        &parse_out.ir,
        target,
        target_filename,
        secret_report.literals_redacted,
        &diagnostics,
    );

    ConvertResponse {
        ok: true,
        error: None,
        ir_schema_version: IR_SCHEMA_VERSION.to_string(),
        engine_version: ENGINE_VERSION.to_string(),
        source_platform: source.id().to_string(),
        target_platform: target.id().to_string(),
        target_filename: target_filename.to_string(),
        readiness: bundle.readiness,
        output_yaml: safe_yaml,
        sanitized_source_yaml,
        summary: bundle.summary,
        dag_preview,
        diagnostics,
        feature_matrix: bundle.feature_matrix,
        supply_chain_refs,
        secret_checklist,
        report_markdown_en: bundle.report_markdown_en,
        report_markdown_de: bundle.report_markdown_de,
        rollback_guide_en: bundle.rollback_guide_en,
        rollback_guide_de: bundle.rollback_guide_de,
        manifest: bundle.manifest,
    }
}

/// Convert from JSON string request -> JSON string response (shared by WASM & CLI).
pub fn convert_pipeline_json(req_json: &str) -> String {
    let req: ConvertRequest = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => {
            let resp = ConvertResponse::error_response(
                "unknown",
                "unknown",
                "",
                format!("Invalid JSON request: {}", e),
                vec![],
            );
            return serde_json::to_string(&resp)
                .unwrap_or_else(|_| "{\"ok\":false,\"error\":\"Serialization error\"}".to_string());
        }
    };
    let resp = convert_pipeline(req);
    serde_json::to_string(&resp)
        .unwrap_or_else(|_| "{\"ok\":false,\"error\":\"Serialization error\"}".to_string())
}

/// Validate a single pipeline file for safety, structure, secret literals, and supply-chain pins.
pub fn validate_pipeline(
    platform_str: &str,
    input_yaml: &str,
    filename: Option<&str>,
    strict_pins: bool,
) -> ValidateResponse {
    let platform = match Platform::from_str(platform_str) {
        Ok(p) => p,
        Err(msg) => {
            return ValidateResponse {
                ok: false,
                platform: platform_str.to_string(),
                jobs_total: 0,
                steps_total: 0,
                secrets_referenced: 0,
                secret_literals_detected: 0,
                diagnostics: vec![],
                supply_chain_refs: vec![],
                error: Some(msg),
            };
        }
    };

    let (mut parse_out, line_index) = if platform == Platform::JenkinsDeclarative {
        let line_index = match yaml_safe::validate_raw_input_limits(input_yaml, filename) {
            Ok(idx) => idx,
            Err(e) => {
                return ValidateResponse {
                    ok: false,
                    platform: platform.id().to_string(),
                    jobs_total: 0,
                    steps_total: 0,
                    secrets_referenced: 0,
                    secret_literals_detected: 0,
                    diagnostics: vec![Diagnostic {
                        code: e.code().to_string(),
                        severity: Severity::Blocker,
                        status: FeatureStatus::Blocked,
                        feature: "security_parsing".to_string(),
                        source_line: e.line(),
                        source_path: "input".to_string(),
                        message_en: e.to_string(),
                        message_de: format!("Sichere Eingabeprüfung fehlgeschlagen: {}", e),
                        manual_step_en: "Fix the Jenkinsfile input error before converting."
                            .to_string(),
                        manual_step_de:
                            "Beheben Sie den Jenkinsfile-Eingabefehler vor der Konvertierung."
                                .to_string(),
                    }],
                    supply_chain_refs: vec![],
                    error: Some(e.to_string()),
                };
            }
        };
        let out = match parsers::jenkins::parse(input_yaml, &line_index) {
            Ok(out) => out,
            Err(msg) => {
                return ValidateResponse {
                    ok: false,
                    platform: platform.id().to_string(),
                    jobs_total: 0,
                    steps_total: 0,
                    secrets_referenced: 0,
                    secret_literals_detected: 0,
                    diagnostics: vec![],
                    supply_chain_refs: vec![],
                    error: Some(msg),
                };
            }
        };
        (out, line_index)
    } else {
        let parsed = match yaml_safe::parse_yaml_safe(input_yaml, filename) {
            Ok(p) => p,
            Err(e) => {
                return ValidateResponse {
                    ok: false,
                    platform: platform.id().to_string(),
                    jobs_total: 0,
                    steps_total: 0,
                    secrets_referenced: 0,
                    secret_literals_detected: 0,
                    diagnostics: vec![Diagnostic {
                        code: e.code().to_string(),
                        severity: Severity::Blocker,
                        status: FeatureStatus::Blocked,
                        feature: "security_parsing".to_string(),
                        source_line: e.line(),
                        source_path: "input".to_string(),
                        message_en: e.to_string(),
                        message_de: format!("Sichere YAML-Prüfung fehlgeschlagen: {}", e),
                        manual_step_en: "Fix the YAML input error before converting.".to_string(),
                        manual_step_de:
                            "Beheben Sie den YAML-Eingabefehler vor der Konvertierung.".to_string(),
                    }],
                    supply_chain_refs: vec![],
                    error: Some(e.to_string()),
                };
            }
        };

        let out = match parsers::parse_pipeline(platform, &parsed) {
            Ok(out) => out,
            Err(msg) => {
                return ValidateResponse {
                    ok: false,
                    platform: platform.id().to_string(),
                    jobs_total: 0,
                    steps_total: 0,
                    secrets_referenced: 0,
                    secret_literals_detected: 0,
                    diagnostics: vec![],
                    supply_chain_refs: vec![],
                    error: Some(msg),
                };
            }
        };
        (out, parsed.line_index)
    };

    let mut diagnostics = parse_out.diagnostics;
    let secret_report = secrets::scan_and_redact_ir(&mut parse_out.ir, &line_index);
    diagnostics.extend(secret_report.diagnostics);

    let opts = ConvertOptions {
        strict_supply_chain_pins: strict_pins,
        ..Default::default()
    };
    let sec_diags = security::analyze_security_and_governance(
        &parse_out.ir,
        platform,
        &opts,
        &line_index,
    );
    diagnostics.extend(sec_diags);

    let supply_chain_refs = supply_chain::build_supply_chain_refs(&parse_out.ir);

    let has_blocker = diagnostics
        .iter()
        .any(|d| d.severity == Severity::Blocker || d.status == FeatureStatus::Blocked);

    ValidateResponse {
        ok: !has_blocker,
        platform: platform.id().to_string(),
        jobs_total: parse_out.ir.jobs.len(),
        steps_total: parse_out.ir.total_steps(),
        secrets_referenced: parse_out.ir.secrets_referenced.len(),
        secret_literals_detected: secret_report.literals_redacted,
        diagnostics,
        supply_chain_refs,
        error: None,
    }
}
