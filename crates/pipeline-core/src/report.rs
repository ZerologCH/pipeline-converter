use indexmap::IndexMap;

use crate::ir::PipelineIr;
use crate::model::{
    BundleManifest, ConversionSummary, Diagnostic, FeatureMatrixEntry, FeatureStatus, Platform,
    Readiness, Severity, MANIFEST_SCHEMA_VERSION,
};

pub struct ReportBundle {
    pub readiness: Readiness,
    pub summary: ConversionSummary,
    pub feature_matrix: Vec<FeatureMatrixEntry>,
    pub report_markdown_en: String,
    pub report_markdown_de: String,
    pub rollback_guide_en: String,
    pub rollback_guide_de: String,
    pub manifest: BundleManifest,
}

fn worst_diag_status_for(diagnostics: &[Diagnostic], feature: &str) -> Option<FeatureStatus> {
    diagnostics
        .iter()
        .filter(|d| d.feature == feature)
        .map(|d| d.status)
        .reduce(|a, b| a.worst(b))
}

pub fn build_feature_matrix(
    ir: &PipelineIr,
    target: Platform,
    diagnostics: &[Diagnostic],
) -> Vec<FeatureMatrixEntry> {
    let mut entries: IndexMap<&'static str, FeatureMatrixEntry> = IndexMap::new();

    // 1. Triggers
    let trig_status = worst_diag_status_for(diagnostics, "triggers").unwrap_or_else(|| {
        if ir.source_platform.supports_actions_syntax() && target.supports_actions_syntax() {
            FeatureStatus::Exact
        } else {
            FeatureStatus::EquivalentWithConditions
        }
    });
    entries.insert(
        "triggers",
        FeatureMatrixEntry {
            feature: "triggers".to_string(),
            status: trig_status,
            detail_en: format!(
                "Mapped {} trigger definition(s) to native {} event rules.",
                ir.triggers.len().max(1),
                target.display_name()
            ),
            detail_de: format!(
                "{} Trigger-Definition(en) auf native {}-Event-Regeln abgebildet.",
                ir.triggers.len().max(1),
                target.display_name()
            ),
        },
    );

    // 2. Jobs & DAG
    let dag_status = worst_diag_status_for(diagnostics, "dag").unwrap_or(FeatureStatus::Exact);
    entries.insert(
        "jobs_dag",
        FeatureMatrixEntry {
            feature: "jobs_dag".to_string(),
            status: dag_status,
            detail_en: format!(
                "Translated {} job(s) and {} step(s) preserving DAG dependency ordering.",
                ir.jobs.len(),
                ir.total_steps()
            ),
            detail_de: format!(
                "{} Job(s) und {} Schritt(e) unter Beibehaltung der DAG-Abhängigkeitsreihenfolge übersetzt.",
                ir.jobs.len(),
                ir.total_steps()
            ),
        },
    );

    // 3. Permissions (if present in source or flagged by privileged/host-volume security checks)
    let has_perms = ir.permissions.is_some()
        || ir.jobs.iter().any(|j| j.permissions.is_some())
        || diagnostics.iter().any(|d| d.feature == "permissions");
    if has_perms {
        let perm_status =
            worst_diag_status_for(diagnostics, "permissions").unwrap_or(FeatureStatus::Exact);
        entries.insert(
            "permissions",
            FeatureMatrixEntry {
                feature: "permissions".to_string(),
                status: perm_status,
                detail_en: match perm_status {
                    FeatureStatus::Blocked => format!(
                        "Granular token permissions cannot be expressed natively in {} YAML; manual least-privilege configuration required.",
                        target.display_name()
                    ),
                    FeatureStatus::EquivalentWithConditions => {
                        "Token permissions preserved; verify OIDC issuer compatibility.".to_string()
                    }
                    _ => "Token permission scopes preserved identically.".to_string(),
                },
                detail_de: match perm_status {
                    FeatureStatus::Blocked => format!(
                        "Granulare Token-Berechtigungen sind im {}-YAML nicht nativ abbildbar; manuelle Least-Privilege-Konfiguration erforderlich.",
                        target.display_name()
                    ),
                    FeatureStatus::EquivalentWithConditions => {
                        "Token-Berechtigungen übernommen; prüfen Sie die OIDC-Issuer-Kompatibilität.".to_string()
                    }
                    _ => "Token-Berechtigungen identisch übernommen.".to_string(),
                },
            },
        );
    }

    // 4. Secrets
    let has_secrets = !ir.secrets_referenced.is_empty()
        || diagnostics.iter().any(|d| d.feature == "secrets");
    if has_secrets {
        let sec_status =
            worst_diag_status_for(diagnostics, "secrets").unwrap_or(FeatureStatus::Exact);
        entries.insert(
            "secrets",
            FeatureMatrixEntry {
                feature: "secrets".to_string(),
                status: sec_status,
                detail_en: match sec_status {
                    FeatureStatus::Blocked => format!(
                        "Literal secret(s) detected and redacted; {} secret reference(s) must be provisioned in target store.",
                        ir.secrets_referenced.len()
                    ),
                    _ => format!(
                        "{} secret reference(s) translated without exposing values.",
                        ir.secrets_referenced.len()
                    ),
                },
                detail_de: match sec_status {
                    FeatureStatus::Blocked => format!(
                        "Literale Secret-Werte erkannt und geschwärzt; {} Secret-Referenz(en) müssen im Ziel-Store hinterlegt werden.",
                        ir.secrets_referenced.len()
                    ),
                    _ => format!(
                        "{} Secret-Referenz(en) ohne Offenlegung von Werten übersetzt.",
                        ir.secrets_referenced.len()
                    ),
                },
            },
        );
    }

    // 5. Supply-chain pinning
    if let Some(pin_status) = worst_diag_status_for(diagnostics, "supply_chain_pinning") {
        entries.insert(
            "supply_chain_pinning",
            FeatureMatrixEntry {
                feature: "supply_chain_pinning".to_string(),
                status: pin_status,
                detail_en:
                    "Supply-chain pin verification flagged mutable tags, unpinned refs, or cross-platform SHA-to-digest transitions."
                        .to_string(),
                detail_de:
                    "Die Supply-Chain-Pin-Prüfung hat veränderliche Tags, ungepinnte Referenzen oder plattformübergreifende SHA-zu-Digest-Übergänge markiert."
                        .to_string(),
            },
        );
    } else if ir.source_platform.supports_actions_syntax() && target.supports_actions_syntax() {
        entries.insert(
            "supply_chain_pinning",
            FeatureMatrixEntry {
                feature: "supply_chain_pinning".to_string(),
                status: FeatureStatus::Exact,
                detail_en: "Action commit SHA pins preserved without modification.".to_string(),
                detail_de: "Action-Commit-SHA-Pins wurden unverändert übernommen.".to_string(),
            },
        );
    }

    // 6. Approval gates / Environments
    let has_env = ir
        .jobs
        .iter()
        .any(|j| j.environment.is_some() || j.manual_approval)
        || diagnostics.iter().any(|d| d.feature == "approval_gates");
    if has_env {
        let gate_status = worst_diag_status_for(diagnostics, "approval_gates")
            .unwrap_or(FeatureStatus::Blocked);
        entries.insert(
            "approval_gates",
            FeatureMatrixEntry {
                feature: "approval_gates".to_string(),
                status: gate_status,
                detail_en:
                    "Protected deployment environment / manual approval gate requires manual reviewer configuration in target platform settings."
                        .to_string(),
                detail_de:
                    "Geschützte Deployment-Umgebung bzw. manuelles Approval-Gate erfordert eine manuelle Reviewer-Konfiguration in den Zielplattform-Einstellungen."
                        .to_string(),
            },
        );
    }

    // 7. Matrix
    let has_matrix =
        ir.top_level_matrix.is_some() || ir.jobs.iter().any(|j| j.matrix.is_some());
    if has_matrix {
        let m_status = worst_diag_status_for(diagnostics, "matrix").unwrap_or_else(|| {
            if ir.source_platform.supports_actions_syntax() && target.supports_actions_syntax() {
                FeatureStatus::Exact
            } else {
                FeatureStatus::EquivalentWithConditions
            }
        });
        entries.insert(
            "matrix",
            FeatureMatrixEntry {
                feature: "matrix".to_string(),
                status: m_status,
                detail_en: format!("Matrix strategy translated for {}.", target.display_name()),
                detail_de: format!("Matrix-Strategie für {} übersetzt.", target.display_name()),
            },
        );
    }

    // 8. Cache
    if ir.jobs.iter().any(|j| !j.caches.is_empty()) {
        let c_status = worst_diag_status_for(diagnostics, "cache").unwrap_or(
            if matches!(
                target,
                Platform::WoodpeckerCi
                    | Platform::DroneCi
                    | Platform::Tekton
                    | Platform::ArgoWorkflows
            ) {
                FeatureStatus::EquivalentWithConditions
            } else {
                FeatureStatus::Exact
            },
        );
        entries.insert(
            "cache",
            FeatureMatrixEntry {
                feature: "cache".to_string(),
                status: c_status,
                detail_en: format!("Cache configuration mapped for {}.", target.display_name()),
                detail_de: format!("Cache-Konfiguration für {} abgebildet.", target.display_name()),
            },
        );
    }

    // 9. Artifacts
    if ir
        .jobs
        .iter()
        .any(|j| !j.artifacts_upload.is_empty() || !j.artifacts_download.is_empty())
    {
        let a_status = worst_diag_status_for(diagnostics, "artifacts").unwrap_or(
            if matches!(
                target,
                Platform::WoodpeckerCi | Platform::DroneCi | Platform::Tekton
            ) {
                FeatureStatus::EquivalentWithConditions
            } else {
                FeatureStatus::Exact
            },
        );
        entries.insert(
            "artifacts",
            FeatureMatrixEntry {
                feature: "artifacts".to_string(),
                status: a_status,
                detail_en: format!(
                    "Artifact upload/download configuration mapped for {}.",
                    target.display_name()
                ),
                detail_de: format!(
                    "Artefakt-Upload/-Download für {} abgebildet.",
                    target.display_name()
                ),
            },
        );
    }

    // 10. Services
    if !ir.default_services.is_empty() || ir.jobs.iter().any(|j| !j.services.is_empty()) {
        entries.insert(
            "services",
            FeatureMatrixEntry {
                feature: "services".to_string(),
                status: FeatureStatus::Exact,
                detail_en: format!(
                    "Sidecar service container(s) mapped to {} services.",
                    target.display_name()
                ),
                detail_de: format!(
                    "Sidecar-Service-Container auf {}-Services abgebildet.",
                    target.display_name()
                ),
            },
        );
    }

    // 11. Concurrency
    if ir.concurrency.is_some() || ir.jobs.iter().any(|j| j.concurrency.is_some()) {
        let conc_status = worst_diag_status_for(diagnostics, "concurrency")
            .unwrap_or(FeatureStatus::Exact);
        entries.insert(
            "concurrency",
            FeatureMatrixEntry {
                feature: "concurrency".to_string(),
                status: conc_status,
                detail_en: match conc_status {
                    FeatureStatus::Unsupported => format!(
                        "Concurrency groups are not natively supported in {} YAML.",
                        target.display_name()
                    ),
                    FeatureStatus::EquivalentWithConditions => {
                        if target == Platform::JenkinsDeclarative {
                            "Mapped to Jenkins options { disableConcurrentBuilds() }.".to_string()
                        } else if target == Platform::AzurePipelines {
                            "Review Azure DevOps lockBehavior: sequential / Exclusive Lock checks."
                                .to_string()
                        } else if target == Platform::CircleCi {
                            "Configure CircleCI project auto-cancel redundant workflows and queue controls."
                                .to_string()
                        } else if target == Platform::ArgoWorkflows {
                            "Configure Argo Workflows synchronization mutex/semaphore or CronWorkflow concurrencyPolicy."
                                .to_string()
                        } else {
                            "Mapped to GitLab resource_group + interruptible.".to_string()
                        }
                    }
                    _ => "Concurrency group and cancel-in-progress preserved.".to_string(),
                },
                detail_de: match conc_status {
                    FeatureStatus::Unsupported => format!(
                        "Concurrency-Gruppen werden im {}-YAML nicht nativ unterstützt.",
                        target.display_name()
                    ),
                    FeatureStatus::EquivalentWithConditions => {
                        if target == Platform::JenkinsDeclarative {
                            "Auf Jenkins options { disableConcurrentBuilds() } abgebildet."
                                .to_string()
                        } else if target == Platform::AzurePipelines {
                            "Prüfen Sie Azure DevOps lockBehavior: sequential bzw. Exclusive-Lock-Checks."
                                .to_string()
                        } else if target == Platform::CircleCi {
                            "Konfigurieren Sie CircleCI Auto-Cancel redundanter Workflows und Queue-Regeln."
                                .to_string()
                        } else if target == Platform::ArgoWorkflows {
                            "Konfigurieren Sie Argo-Workflows-Synchronization-Mutex/Semaphor oder CronWorkflow concurrencyPolicy."
                                .to_string()
                        } else {
                            "Auf GitLab resource_group + interruptible abgebildet.".to_string()
                        }
                    }
                    _ => "Concurrency-Gruppe und cancel-in-progress übernommen.".to_string(),
                },
            },
        );
    }

    // 12. Includes / Reusable workflows
    if !ir.includes.is_empty() {
        let inc_status = worst_diag_status_for(diagnostics, "includes")
            .unwrap_or(FeatureStatus::Unsupported);
        entries.insert(
            "includes",
            FeatureMatrixEntry {
                feature: "includes".to_string(),
                status: inc_status,
                detail_en: format!(
                    "{} include / reusable workflow reference(s) detected and left unexpanded (local-only safety).",
                    ir.includes.len()
                ),
                detail_de: format!(
                    "{} Include- bzw. Reusable-Workflow-Referenz(en) erkannt und aus Sicherheitsgründen nicht remote nachgeladen.",
                    ir.includes.len()
                ),
            },
        );
    }

    // 13. Expressions
    if let Some(expr_status) = worst_diag_status_for(diagnostics, "expressions") {
        entries.insert(
            "expressions",
            FeatureMatrixEntry {
                feature: "expressions".to_string(),
                status: expr_status,
                detail_en: "Some complex expressions or conditions require manual adaptation."
                    .to_string(),
                detail_de: "Einige komplexe Ausdrücke oder Bedingungen erfordern eine manuelle Anpassung."
                    .to_string(),
            },
        );
    }

    // 14. Jenkins Scripted Pipeline (static-only security analysis, never executed)
    if let Some(scripted_status) = worst_diag_status_for(diagnostics, "jenkins_scripted") {
        entries.insert(
            "jenkins_scripted",
            FeatureMatrixEntry {
                feature: "jenkins_scripted".to_string(),
                status: scripted_status,
                detail_en: "Scripted Jenkinsfile detected; Groovy is never executed. Static-only analysis and migration skeleton generated; manual refactoring required.".to_string(),
                detail_de: "Scripted Jenkinsfile erkannt; Groovy wird niemals ausgeführt. Ausschliesslich statische Analyse und Migrationsgerüst erzeugt; manuelle Überführung erforderlich.".to_string(),
            },
        );
    }

    // 15. Jenkins inline script {} blocks
    if let Some(script_block_status) = worst_diag_status_for(diagnostics, "jenkins_script_block") {
        entries.insert(
            "jenkins_script_block",
            FeatureMatrixEntry {
                feature: "jenkins_script_block".to_string(),
                status: script_block_status,
                detail_en: "Imperative Jenkins script {} block(s) analyzed statically without executing Groovy; extracted commands require review.".to_string(),
                detail_de: "Imperative Jenkins-script-{}-Blöcke wurden statisch ohne Groovy-Ausführung analysiert; extrahierte Befehle erfordern eine Prüfung.".to_string(),
            },
        );
    }

    entries.into_values().collect()
}

pub fn build_reports_and_manifest(
    ir: &PipelineIr,
    target: Platform,
    target_filename: &str,
    secret_literals_redacted: usize,
    diagnostics: &[Diagnostic],
) -> ReportBundle {
    let feature_matrix = build_feature_matrix(ir, target, diagnostics);

    let mut exact_count = 0usize;
    let mut equivalent_count = 0usize;
    let mut partial_count = 0usize;
    let mut unsupported_count = 0usize;
    let mut blocked_count = 0usize;

    for entry in &feature_matrix {
        match entry.status {
            FeatureStatus::Exact => exact_count += 1,
            FeatureStatus::EquivalentWithConditions => equivalent_count += 1,
            FeatureStatus::Partial => partial_count += 1,
            FeatureStatus::Unsupported => unsupported_count += 1,
            FeatureStatus::Blocked => blocked_count += 1,
        }
    }

    let blocker_diags = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Blocker || d.status == FeatureStatus::Blocked)
        .count();
    let warning_diags = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .count();

    let readiness = if blocker_diags > 0 || blocked_count > 0 || secret_literals_redacted > 0 {
        Readiness::Blocked
    } else if partial_count > 0
        || unsupported_count > 0
        || equivalent_count > 0
        || warning_diags > 0
    {
        Readiness::ReviewRequired
    } else {
        Readiness::Ready
    };

    let summary = ConversionSummary {
        jobs_total: ir.jobs.len(),
        steps_total: ir.total_steps(),
        secrets_referenced: ir.secrets_referenced.len(),
        secret_literals_redacted,
        exact_count,
        equivalent_count,
        partial_count,
        unsupported_count,
        blocked_count: blocked_count.max(blocker_diags),
    };

    // Build EN Markdown report
    let mut report_en = String::new();
    report_en.push_str("# ZeroLog Pipeline Migration Report\n\n");
    report_en.push_str(&format!(
        "- **Source Platform**: {}\n- **Target Platform**: {}\n- **Target File**: `{}`\n- **Readiness**: `{}`\n- **Jobs / Steps**: {} / {}\n- **Secrets Referenced**: {}\n- **Secret Literals Redacted**: {}\n- **Processing Mode**: Local-only (no network access, no remote include fetches)\n\n",
        ir.source_platform.display_name(),
        target.display_name(),
        target_filename,
        readiness.as_str(),
        summary.jobs_total,
        summary.steps_total,
        summary.secrets_referenced,
        summary.secret_literals_redacted
    ));

    report_en.push_str("## Feature Compatibility Matrix\n\n");
    report_en.push_str("| Feature | Status | Detail |\n| --- | --- | --- |\n");
    for f in &feature_matrix {
        report_en.push_str(&format!(
            "| `{}` | `{:?}` | {} |\n",
            f.feature, f.status, f.detail_en
        ));
    }
    report_en.push('\n');

    if !diagnostics.is_empty() {
        report_en.push_str("## Diagnostics & Required Manual Steps\n\n");
        for d in diagnostics {
            let loc = d
                .source_line
                .map(|l| format!(" (line {})", l))
                .unwrap_or_default();
            report_en.push_str(&format!(
                "- **[{}]** `{}` `{}`{}: {}\n  - *Manual Step*: {}\n",
                d.code,
                severity_label_en(d.severity),
                d.source_path,
                loc,
                d.message_en,
                d.manual_step_en
            ));
        }
        report_en.push('\n');
    }

    if !ir.secrets_referenced.is_empty() {
        report_en.push_str("## Required Secrets Checklist\n\n");
        for s in &ir.secrets_referenced {
            report_en.push_str(&format!("- [ ] Provision secret `{}` in {}\n", s, target.display_name()));
        }
        report_en.push('\n');
    }

    // Build DE Markdown report (Swiss German: ss never ß, zero emojis!)
    let mut report_de = String::new();
    report_de.push_str("# ZeroLog Pipeline-Migrationsbericht\n\n");
    report_de.push_str(&format!(
        "- **Quellplattform**: {}\n- **Zielplattform**: {}\n- **Zieldatei**: `{}`\n- **Bereitschaft**: `{}`\n- **Jobs / Schritte**: {} / {}\n- **Referenzierte Secrets**: {}\n- **Geschwärzte Secret-Literale**: {}\n- **Verarbeitungsmodus**: Rein lokal (kein Netzwerkzugriff, kein Nachladen externer Includes)\n\n",
        ir.source_platform.display_name(),
        target.display_name(),
        target_filename,
        readiness.as_str(),
        summary.jobs_total,
        summary.steps_total,
        summary.secrets_referenced,
        summary.secret_literals_redacted
    ));

    report_de.push_str("## Funktions-Kompatibilitätsmatrix\n\n");
    report_de.push_str("| Funktion | Status | Detail |\n| --- | --- | --- |\n");
    for f in &feature_matrix {
        report_de.push_str(&format!(
            "| `{}` | `{:?}` | {} |\n",
            f.feature, f.status, f.detail_de
        ));
    }
    report_de.push('\n');

    if !diagnostics.is_empty() {
        report_de.push_str("## Diagnosen und erforderliche manuelle Schritte\n\n");
        for d in diagnostics {
            let loc = d
                .source_line
                .map(|l| format!(" (Zeile {})", l))
                .unwrap_or_default();
            report_de.push_str(&format!(
                "- **[{}]** `{}` `{}`{}: {}\n  - *Manueller Schritt*: {}\n",
                d.code,
                severity_label_de(d.severity),
                d.source_path,
                loc,
                d.message_de,
                d.manual_step_de
            ));
        }
        report_de.push('\n');
    }

    if !ir.secrets_referenced.is_empty() {
        report_de.push_str("## Checkliste erforderlicher Secrets\n\n");
        for s in &ir.secrets_referenced {
            report_de.push_str(&format!(
                "- [ ] Secret `{}` in {} hinterlegen\n",
                s,
                target.display_name()
            ));
        }
        report_de.push('\n');
    }

    let rollback_guide_en = format!(
        "# Rollback Guide ({} -> {})\n\n\
1. Keep the original `{}` pipeline file committed on your default branch until the converted `{}` pipeline passes on a non-production feature branch.\n\
2. Validate `{}` locally with `{}` before pushing.\n\
3. If the target pipeline fails or blocks a release, disable or revert the commit adding `{}` and re-enable the source `{}` runner/webhook.\n\
4. Verify that protected environments, approval gates, and least-privilege tokens remain enforced before re-enabling deployments.\n",
        ir.source_platform.display_name(),
        target.display_name(),
        ir.source_platform.default_filename(),
        target_filename,
        target_filename,
        target.native_linter(),
        target_filename,
        ir.source_platform.display_name()
    );

    let rollback_guide_de = format!(
        "# Rollback-Anleitung ({} -> {})\n\n\
1. Behalten Sie die ursprüngliche `{}`-Pipeline-Datei auf dem Haupt-Branch bei, bis die konvertierte Datei `{}` auf einem Feature-Branch erfolgreich durchläuft.\n\
2. Validieren Sie `{}` vor dem Push lokal mit `{}`.\n\
3. Falls die Ziel-Pipeline fehlschlägt oder ein Release blockiert, deaktivieren oder revertieren Sie den Commit mit `{}` und aktivieren Sie die Quell-Pipeline ({}) wieder.\n\
4. Stellen Sie sicher, dass geschützte Umgebungen, Approval-Gates und Least-Privilege-Tokens vor der Reaktivierung von Deployments aktiv sind.\n",
        ir.source_platform.display_name(),
        target.display_name(),
        ir.source_platform.default_filename(),
        target_filename,
        target_filename,
        target.native_linter(),
        target_filename,
        ir.source_platform.display_name()
    );

    let manifest = BundleManifest {
        schema_version: MANIFEST_SCHEMA_VERSION.to_string(),
        source_platform: ir.source_platform.id().to_string(),
        target_platform: target.id().to_string(),
        target_filename: target_filename.to_string(),
        readiness,
        secrets_referenced: summary.secrets_referenced,
        secret_literals_redacted: summary.secret_literals_redacted,
        local_only: true,
    };

    ReportBundle {
        readiness,
        summary,
        feature_matrix,
        report_markdown_en: report_en,
        report_markdown_de: report_de,
        rollback_guide_en,
        rollback_guide_de,
        manifest,
    }
}

fn severity_label_en(s: Severity) -> &'static str {
    match s {
        Severity::Info => "INFO",
        Severity::Warning => "WARNING",
        Severity::Blocker => "BLOCKER",
    }
}

fn severity_label_de(s: Severity) -> &'static str {
    match s {
        Severity::Info => "INFO",
        Severity::Warning => "WARNUNG",
        Severity::Blocker => "BLOCKER",
    }
}
