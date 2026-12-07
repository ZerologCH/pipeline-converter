use indexmap::IndexMap;
use serde::Serialize;

use crate::model::{ConvertResponse, Diagnostic, FeatureStatus, Severity, SupplyChainRef};
use crate::ValidateResponse;

const SARIF_SCHEMA_URL: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const TOOL_INFO_URI: &str = "https://pipeline-converter.zerolog.ch/";

fn default_source_artifact_uri(platform: &str) -> String {
    match platform {
        "github-actions" => ".github/workflows/pipeline.yml".to_string(),
        "gitlab-ci" => ".gitlab-ci.yml".to_string(),
        "forgejo-actions" => ".forgejo/workflows/pipeline.yml".to_string(),
        "gitea-actions" => ".gitea/workflows/pipeline.yml".to_string(),
        "woodpecker-ci" => ".woodpecker.yml".to_string(),
        "drone-ci" => ".drone.yml".to_string(),
        "jenkins-declarative" => "Jenkinsfile".to_string(),
        "azure-pipelines" => "azure-pipelines.yml".to_string(),
        "bitbucket-pipelines" => "bitbucket-pipelines.yml".to_string(),
        "circleci" => ".circleci/config.yml".to_string(),
        "tekton" => "pipeline.yaml".to_string(),
        "argo-workflows" => "workflow.yaml".to_string(),
        other => format!("{}-pipeline.yml", other),
    }
}

fn map_diagnostic_level(severity: Severity, status: FeatureStatus) -> &'static str {
    if severity == Severity::Blocker || status == FeatureStatus::Blocked {
        "error"
    } else if severity == Severity::Warning
        || status == FeatureStatus::Unsupported
        || status == FeatureStatus::Partial
    {
        "warning"
    } else {
        "note"
    }
}

fn severity_str(s: Severity) -> &'static str {
    match s {
        Severity::Info => "info",
        Severity::Warning => "warning",
        Severity::Blocker => "blocker",
    }
}

fn status_str(s: FeatureStatus) -> &'static str {
    match s {
        FeatureStatus::Exact => "exact",
        FeatureStatus::EquivalentWithConditions => "equivalent_with_conditions",
        FeatureStatus::Partial => "partial",
        FeatureStatus::Unsupported => "unsupported",
        FeatureStatus::Blocked => "blocked",
    }
}

fn sanitize_rule_name(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

fn resolve_source_uri(platform: &str, override_uri: Option<&str>) -> String {
    if let Some(raw) = override_uri {
        let trimmed = raw.trim().replace('\\', "/");
        let trimmed = trimmed.trim_start_matches("./");
        if !trimmed.is_empty() && trimmed != "-" {
            return trimmed.to_string();
        }
    }
    default_source_artifact_uri(platform)
}

#[derive(Debug, Serialize)]
struct SarifText {
    text: String,
}

#[derive(Debug, Serialize)]
struct SarifDefaultConfig {
    level: String,
}

#[derive(Debug, Serialize)]
struct SarifRuleProps {
    tags: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifRule {
    id: String,
    name: String,
    short_description: SarifText,
    #[serde(skip_serializing_if = "Option::is_none")]
    help: Option<SarifText>,
    default_configuration: SarifDefaultConfig,
    properties: SarifRuleProps,
}

#[derive(Debug, Serialize)]
struct SarifArtifactLocation {
    uri: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifRegion {
    start_line: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifPhysicalLocation {
    artifact_location: SarifArtifactLocation,
    #[serde(skip_serializing_if = "Option::is_none")]
    region: Option<SarifRegion>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifLocation {
    physical_location: SarifPhysicalLocation,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifResult {
    rule_id: String,
    level: String,
    message: SarifText,
    locations: Vec<SarifLocation>,
    properties: serde_json::Value,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifDriver {
    name: String,
    information_uri: String,
    version: String,
    rules: Vec<SarifRule>,
}

#[derive(Debug, Serialize)]
struct SarifTool {
    driver: SarifDriver,
}

#[derive(Debug, Serialize)]
struct SarifRun {
    tool: SarifTool,
    results: Vec<SarifResult>,
    properties: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct SarifReport {
    #[serde(rename = "$schema")]
    schema: String,
    version: String,
    runs: Vec<SarifRun>,
}

fn collect_sarif_entries(
    diagnostics: &[Diagnostic],
    supply_chain_refs: &[SupplyChainRef],
    source_platform: &str,
    target_platform: Option<&str>,
    source_uri: &str,
    is_de: bool,
) -> (Vec<SarifRule>, Vec<SarifResult>) {
    let mut rules: IndexMap<String, SarifRule> = IndexMap::new();
    let mut results: Vec<SarifResult> = Vec::new();

    for diag in diagnostics {
        let level = map_diagnostic_level(diag.severity, diag.status);
        let msg = if is_de && !diag.message_de.trim().is_empty() {
            diag.message_de.trim()
        } else {
            diag.message_en.trim()
        };
        let rem = if is_de && !diag.manual_step_de.trim().is_empty() {
            diag.manual_step_de.trim()
        } else {
            diag.manual_step_en.trim()
        };

        let is_sec =
            diag.code.starts_with("PL-SEC-") || diag.code.starts_with("PL-JENKINS-SCRIPTED");
        let is_sc = diag.code.contains("PIN") || diag.code.contains("ACTION");

        if !rules.contains_key(&diag.code) {
            let mut tags = vec!["ci-migration".to_string(), source_platform.to_string()];
            if let Some(target) = target_platform {
                tags.push(target.to_string());
            }
            if is_sec {
                tags.push("security".to_string());
            }
            if is_sc {
                tags.push("supply-chain".to_string());
            }
            rules.insert(
                diag.code.clone(),
                SarifRule {
                    id: diag.code.clone(),
                    name: sanitize_rule_name(&diag.code),
                    short_description: SarifText {
                        text: if msg.is_empty() {
                            format!("{} ({})", diag.code, diag.feature)
                        } else {
                            msg.to_string()
                        },
                    },
                    help: if rem.is_empty() {
                        None
                    } else {
                        Some(SarifText {
                            text: rem.to_string(),
                        })
                    },
                    default_configuration: SarifDefaultConfig {
                        level: level.to_string(),
                    },
                    properties: SarifRuleProps { tags },
                },
            );
        }

        let region = diag
            .source_line
            .filter(|&line| line >= 1)
            .map(|start_line| SarifRegion { start_line });

        let text = if rem.is_empty() {
            msg.to_string()
        } else {
            format!("{} ({})", msg, rem)
        };

        results.push(SarifResult {
            rule_id: diag.code.clone(),
            level: level.to_string(),
            message: SarifText { text },
            locations: vec![SarifLocation {
                physical_location: SarifPhysicalLocation {
                    artifact_location: SarifArtifactLocation {
                        uri: source_uri.to_string(),
                    },
                    region,
                },
            }],
            properties: serde_json::json!({
                "feature": diag.feature,
                "status": status_str(diag.status),
                "severity": severity_str(diag.severity),
                "source_path": diag.source_path,
            }),
        });
    }

    for sc_ref in supply_chain_refs {
        if sc_ref.pin_status != "unpinned_floating" && sc_ref.pin_status != "version_tagged" {
            continue;
        }
        let is_floating = sc_ref.pin_status == "unpinned_floating";
        let rule_id = if is_floating {
            "PL-SC-UNPINNED-FLOATING"
        } else {
            "PL-SC-VERSION-TAGGED"
        };
        let level = if is_floating { "error" } else { "warning" };
        let rec = if is_de && !sc_ref.recommendation_de.trim().is_empty() {
            sc_ref.recommendation_de.trim()
        } else {
            sc_ref.recommendation_en.trim()
        };

        if !rules.contains_key(rule_id) {
            let short_desc = if is_floating {
                if is_de {
                    "Ungepinnte oder mutable externe CI/CD-Referenz erkannt"
                } else {
                    "Unpinned or floating external CI/CD reference detected"
                }
            } else if is_de {
                "Versions-getaggte externe CI/CD-Referenz ohne SHA-Digest erkannt"
            } else {
                "Version-tagged external CI/CD reference without immutable SHA digest detected"
            };

            let help_text = if is_de {
                "Externe Actions, Container-Images und Templates für reproduzierbare Builds auf unveränderliche SHA-Digests pinnen."
            } else {
                "Pin external actions, container images, and templates to immutable SHA digests for reproducible supply-chain integrity."
            };

            rules.insert(
                rule_id.to_string(),
                SarifRule {
                    id: rule_id.to_string(),
                    name: if is_floating {
                        "SupplyChainUnpinnedFloating".to_string()
                    } else {
                        "SupplyChainVersionTagged".to_string()
                    },
                    short_description: SarifText {
                        text: short_desc.to_string(),
                    },
                    help: Some(SarifText {
                        text: help_text.to_string(),
                    }),
                    default_configuration: SarifDefaultConfig {
                        level: level.to_string(),
                    },
                    properties: SarifRuleProps {
                        tags: vec![
                            "ci-migration".to_string(),
                            "security".to_string(),
                            "supply-chain".to_string(),
                        ],
                    },
                },
            );
        }

        results.push(SarifResult {
            rule_id: rule_id.to_string(),
            level: level.to_string(),
            message: SarifText {
                text: format!("{} {} ({}): {}", sc_ref.kind, sc_ref.reference, sc_ref.location, rec),
            },
            locations: vec![SarifLocation {
                physical_location: SarifPhysicalLocation {
                    artifact_location: SarifArtifactLocation {
                        uri: source_uri.to_string(),
                    },
                    region: None,
                },
            }],
            properties: serde_json::json!({
                "kind": sc_ref.kind,
                "reference": sc_ref.reference,
                "pin_status": sc_ref.pin_status,
                "risk": sc_ref.risk,
                "location": sc_ref.location,
            }),
        });
    }

    (rules.into_values().collect(), results)
}

/// Build a deterministic, zero-secret OASIS SARIF 2.1.0 security & migration audit report
/// from a `ConvertResponse`. Compatible with GitHub Code Scanning, GitLab SAST, Forgejo/Gitea,
/// Azure DevOps Advanced Security, and VS Code SARIF Viewer.
pub fn build_sarif_report(
    resp: &ConvertResponse,
    lang: &str,
    source_uri_override: Option<&str>,
) -> String {
    let is_de = lang.eq_ignore_ascii_case("de") || lang.eq_ignore_ascii_case("de-ch");
    let source_uri = resolve_source_uri(&resp.source_platform, source_uri_override);
    let (rules, results) = collect_sarif_entries(
        &resp.diagnostics,
        &resp.supply_chain_refs,
        &resp.source_platform,
        Some(&resp.target_platform),
        &source_uri,
        is_de,
    );

    let report = SarifReport {
        schema: SARIF_SCHEMA_URL.to_string(),
        version: "2.1.0".to_string(),
        runs: vec![SarifRun {
            tool: SarifTool {
                driver: SarifDriver {
                    name: "ZeroLog Pipeline Converter".to_string(),
                    information_uri: TOOL_INFO_URI.to_string(),
                    version: resp.engine_version.clone(),
                    rules,
                },
            },
            results,
            properties: serde_json::json!({
                "ir_schema_version": resp.ir_schema_version,
                "source_platform": resp.source_platform,
                "target_platform": resp.target_platform,
                "target_filename": resp.target_filename,
                "readiness": resp.readiness.as_str(),
                "secrets_referenced": resp.summary.secrets_referenced,
                "secret_literals_redacted": resp.summary.secret_literals_redacted,
                "local_only": true,
            }),
        }],
    };

    let mut out = serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string());
    out.push('\n');
    out
}

/// Build a deterministic, zero-secret OASIS SARIF 2.1.0 audit report from a standalone
/// `ValidateResponse` (for CI security/supply-chain scanning without conversion).
pub fn build_validate_sarif_report(
    res: &ValidateResponse,
    lang: &str,
    source_uri_override: Option<&str>,
) -> String {
    let is_de = lang.eq_ignore_ascii_case("de") || lang.eq_ignore_ascii_case("de-ch");
    let source_uri = resolve_source_uri(&res.platform, source_uri_override);
    let (rules, results) = collect_sarif_entries(
        &res.diagnostics,
        &res.supply_chain_refs,
        &res.platform,
        None,
        &source_uri,
        is_de,
    );

    let report = SarifReport {
        schema: SARIF_SCHEMA_URL.to_string(),
        version: "2.1.0".to_string(),
        runs: vec![SarifRun {
            tool: SarifTool {
                driver: SarifDriver {
                    name: "ZeroLog Pipeline Converter".to_string(),
                    information_uri: TOOL_INFO_URI.to_string(),
                    version: crate::model::ENGINE_VERSION.to_string(),
                    rules,
                },
            },
            results,
            properties: serde_json::json!({
                "ir_schema_version": crate::model::IR_SCHEMA_VERSION,
                "platform": res.platform,
                "ok": res.ok,
                "jobs_total": res.jobs_total,
                "steps_total": res.steps_total,
                "secrets_referenced": res.secrets_referenced,
                "secret_literals_detected": res.secret_literals_detected,
                "local_only": true,
            }),
        }],
    };

    let mut out = serde_json::to_string_pretty(&report).unwrap_or_else(|_| "{}".to_string());
    out.push('\n');
    out
}
