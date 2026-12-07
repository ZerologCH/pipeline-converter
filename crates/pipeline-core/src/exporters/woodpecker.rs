use indexmap::IndexMap;
use std::collections::HashSet;

use crate::exporters::{yaml_key, yaml_quote, ExportOutput};
use crate::expressions::{
    make_expr_diagnostic, translate_inline_expressions, translate_shell_command,
};
use crate::ir::{EnvValue, Job, MatrixStrategy, PipelineIr, Service, StepKind, Trigger};
use crate::model::{ConvertOptions, Diagnostic, FeatureStatus, Platform, Severity};

fn wp_secret_slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('_');
        }
    }
    let clean = out.trim_matches('_').to_string();
    if clean.is_empty() {
        "redacted_secret".to_string()
    } else {
        clean
    }
}

fn emit_wp_when(out: &mut String, ir: &PipelineIr) {
    out.push_str("when:\n");
    let mut emitted_any = false;
    let mut has_manual = false;
    let mut has_deployment = false;

    for trig in &ir.triggers {
        match trig {
            Trigger::Push {
                branches,
                tags,
                paths,
                ..
            } => {
                emitted_any = true;
                out.push_str("  - event: push\n");
                if !branches.is_empty() {
                    if branches.len() == 1 {
                        out.push_str(&format!("    branch: {}\n", yaml_quote(&branches[0])));
                    } else {
                        out.push_str("    branch:\n");
                        for b in branches {
                            out.push_str(&format!("      - {}\n", yaml_quote(b)));
                        }
                    }
                }
                if !paths.is_empty() {
                    out.push_str("    path:\n");
                    for p in paths {
                        out.push_str(&format!("      - {}\n", yaml_quote(p)));
                    }
                }
                if !tags.is_empty() {
                    out.push_str("  - event: tag\n");
                }
            }
            Trigger::PullRequest {
                branches, paths, ..
            } => {
                emitted_any = true;
                out.push_str("  - event: pull_request\n");
                if !branches.is_empty() {
                    if branches.len() == 1 {
                        out.push_str(&format!("    branch: {}\n", yaml_quote(&branches[0])));
                    } else {
                        out.push_str("    branch:\n");
                        for b in branches {
                            out.push_str(&format!("      - {}\n", yaml_quote(b)));
                        }
                    }
                }
                if !paths.is_empty() {
                    out.push_str("    path:\n");
                    for p in paths {
                        out.push_str(&format!("      - {}\n", yaml_quote(p)));
                    }
                }
            }
            Trigger::Tag { .. } => {
                emitted_any = true;
                out.push_str("  - event: tag\n");
            }
            Trigger::Schedule { .. } => {
                emitted_any = true;
                out.push_str("  - event: cron\n");
            }
            Trigger::Manual { .. } => {
                emitted_any = true;
                has_manual = true;
                out.push_str("  - event: manual\n");
            }
            Trigger::Deployment { .. } => {
                emitted_any = true;
                has_deployment = true;
                out.push_str("  - event: deployment\n");
            }
            Trigger::WorkflowCall | Trigger::Custom { .. } => {}
        }
    }

    let needs_deploy_or_manual = ir
        .jobs
        .iter()
        .any(|j| j.manual_approval || j.environment.is_some());
    if needs_deploy_or_manual {
        if !has_deployment {
            out.push_str("  - event: deployment\n");
            emitted_any = true;
        }
        if !has_manual {
            out.push_str("  - event: manual\n");
            emitted_any = true;
        }
    }

    if !emitted_any {
        out.push_str("  - event: push\n");
    }
    out.push('\n');
}

fn emit_wp_env_map(
    out: &mut String,
    indent: usize,
    key_name: &str,
    env: &IndexMap<String, EnvValue>,
    source: Platform,
    diags: &mut Vec<Diagnostic>,
    path_prefix: &str,
    line: Option<usize>,
) {
    if env.is_empty() {
        return;
    }
    let pad = " ".repeat(indent);
    out.push_str(&format!("{}{}:\n", pad, key_name));
    for (k, v) in env {
        match v {
            EnvValue::SecretRef(sec) => {
                out.push_str(&format!("{}  {}:\n", pad, yaml_key(k)));
                out.push_str(&format!(
                    "{}    from_secret: {}\n",
                    pad,
                    wp_secret_slug(sec)
                ));
            }
            EnvValue::Expression(expr) | EnvValue::Literal(expr) => {
                let tr = translate_inline_expressions(expr, source, Platform::WoodpeckerCi);
                if tr.partial {
                    if let Some(r) = tr.reason {
                        diags.push(make_expr_diagnostic(
                            &r,
                            format!("{}.{}", path_prefix, k),
                            line,
                        ));
                    }
                }
                out.push_str(&format!(
                    "{}  {}: {}\n",
                    pad,
                    yaml_key(k),
                    yaml_quote(&tr.value)
                ));
            }
        }
    }
}

fn collect_services(ir: &PipelineIr) -> Vec<Service> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for svc in &ir.default_services {
        if seen.insert(svc.name.clone()) {
            out.push(svc.clone());
        }
    }
    for job in &ir.jobs {
        for svc in &job.services {
            if seen.insert(svc.name.clone()) {
                out.push(svc.clone());
            }
        }
    }
    out
}

fn select_pipeline_matrix(ir: &PipelineIr, diags: &mut Vec<Diagnostic>) -> Option<MatrixStrategy> {
    if let Some(ref m) = ir.top_level_matrix {
        return Some(m.clone());
    }
    let matrices: Vec<(&Job, &MatrixStrategy)> = ir
        .jobs
        .iter()
        .filter_map(|j| j.matrix.as_ref().map(|m| (j, m)))
        .collect();
    if matrices.is_empty() {
        return None;
    }
    if matrices.len() > 1 {
        diags.push(Diagnostic {
            code: "PL-MATRIX-PARTIAL".to_string(),
            severity: Severity::Warning,
            status: FeatureStatus::Partial,
            feature: "matrix".to_string(),
            source_line: matrices[1].0.source_line,
            source_path: format!("jobs.{}.matrix", matrices[1].0.id),
            message_en:
                "Woodpecker CI applies 'matrix:' at the entire pipeline level; multiple distinct job matrices cannot be isolated in one file."
                    .to_string(),
            message_de:
                "Woodpecker CI wendet 'matrix:' auf die gesamte Pipeline an; mehrere unterschiedliche Job-Matrizen lassen sich nicht in einer Datei isolieren."
                    .to_string(),
            manual_step_en:
                "Split distinct matrix jobs into separate pipeline files under '.woodpecker/*.yml'."
                    .to_string(),
            manual_step_de:
                "Teilen Sie unterschiedliche Matrix-Jobs in separate Pipeline-Dateien unter '.woodpecker/*.yml' auf."
                    .to_string(),
        });
    }
    Some(matrices[0].1.clone())
}

pub fn export(ir: &PipelineIr, options: &ConvertOptions) -> ExportOutput {
    let mut out = String::new();
    let mut diags = Vec::new();
    let source = ir.source_platform;

    if options.annotate_yaml {
        out.push_str(&format!(
            "# Converted by ZeroLog Pipeline Converter ({} -> Woodpecker CI)\n",
            source.display_name()
        ));
        out.push_str("# Local-only conversion; review diagnostics before enabling in production.\n");
    }

    // 1. Top-level when
    emit_wp_when(&mut out, ir);

    // 2. Top-level matrix (if any)
    if let Some(matrix) = select_pipeline_matrix(ir, &mut diags) {
        if !matrix.dimensions.is_empty() {
            out.push_str("matrix:\n");
            for (dk, dvals) in &matrix.dimensions {
                let key_upper = dk.to_ascii_uppercase().replace('-', "_");
                out.push_str(&format!("  {}:\n", yaml_key(&key_upper)));
                for v in dvals {
                    out.push_str(&format!("    - {}\n", yaml_quote(v)));
                }
            }
            out.push('\n');
        }
    }

    // 3. Top-level labels
    if !ir.top_level_labels.is_empty() {
        out.push_str("labels:\n");
        for (lk, lv) in &ir.top_level_labels {
            out.push_str(&format!("  {}: {}\n", yaml_key(lk), yaml_quote(lv)));
        }
        out.push('\n');
    }

    // 4. Top-level services
    let services = collect_services(ir);
    if !services.is_empty() {
        out.push_str("services:\n");
        for svc in &services {
            out.push_str(&format!("  - name: {}\n", yaml_quote(&svc.name)));
            out.push_str(&format!("    image: {}\n", yaml_quote(&svc.image)));
            if !svc.ports.is_empty() {
                out.push_str("    ports:\n");
                for p in &svc.ports {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
            emit_wp_env_map(
                &mut out,
                4,
                "environment",
                &svc.env,
                source,
                &mut diags,
                &format!("services.{}.env", svc.name),
                Some(1),
            );
            if !svc.command.is_empty() {
                out.push_str("    commands:\n");
                for c in &svc.command {
                    out.push_str(&format!("      - {}\n", yaml_quote(c)));
                }
            }
        }
        out.push('\n');
    }

    // Check if caches or artifacts are present (Woodpecker uses workspace sharing + plugins)
    let has_caches = ir.jobs.iter().any(|j| !j.caches.is_empty());
    let has_artifacts = ir
        .jobs
        .iter()
        .any(|j| !j.artifacts_upload.is_empty() || !j.artifacts_download.is_empty());

    if has_caches {
        diags.push(Diagnostic {
            code: "PL-WP-CACHE".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "cache".to_string(),
            source_line: ir
                .jobs
                .iter()
                .find_map(|j| j.caches.first().and_then(|c| c.source_line)),
            source_path: "cache".to_string(),
            message_en:
                "Woodpecker CI does not have a built-in YAML 'cache:' block; persistent caching requires a cache plugin step (e.g. woodpeckerci/plugin-s3-cache) or mounted volume."
                    .to_string(),
            message_de:
                "Woodpecker CI besitzt keinen eingebauten YAML-'cache:'-Block; persistentes Caching erfordert einen Cache-Plugin-Schritt (z. B. woodpeckerci/plugin-s3-cache) oder ein gemountetes Volume."
                    .to_string(),
            manual_step_en:
                "Add a Woodpecker cache restore/rebuild plugin step with your object storage credentials if cross-pipeline caching is required."
                    .to_string(),
            manual_step_de:
                "Fügen Sie bei Bedarf einen Woodpecker-Cache-Plugin-Schritt mit Ihren Object-Storage-Zugangsdaten hinzu."
                    .to_string(),
        });
    }
    if has_artifacts {
        diags.push(Diagnostic {
            code: "PL-WP-ARTIFACTS".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "artifacts".to_string(),
            source_line: ir
                .jobs
                .iter()
                .find_map(|j| j.artifacts_upload.first().and_then(|a| a.source_line)),
            source_path: "artifacts".to_string(),
            message_en:
                "Woodpecker CI shares workspace files between steps within the same pipeline automatically; external artifact retention requires an S3/release upload plugin."
                    .to_string(),
            message_de:
                "Woodpecker CI teilt Workspace-Dateien innerhalb derselben Pipeline automatisch zwischen Schritten; externe Artefakt-Aufbewahrung erfordert ein S3-/Release-Upload-Plugin."
                    .to_string(),
            manual_step_en:
                "Add a Woodpecker upload plugin step if build artifacts must persist beyond the pipeline run."
                    .to_string(),
            manual_step_de:
                "Fügen Sie einen Woodpecker-Upload-Plugin-Schritt hinzu, falls Build-Artefakte über den Pipeline-Lauf hinaus gespeichert werden sollen."
                    .to_string(),
        });
    }

    // 5. Steps
    let valid_job_ids: HashSet<&str> = ir.jobs.iter().map(|j| j.id.as_str()).collect();
    let any_explicit_needs = ir.jobs.iter().any(|j| {
        j.needs
            .iter()
            .any(|d| d.as_str() != j.id.as_str() && valid_job_ids.contains(d.as_str()))
    });

    out.push_str("steps:\n");
    for job in &ir.jobs {
        let step_image = job
            .container_image
            .as_deref()
            .or_else(|| {
                job.steps
                    .iter()
                    .find_map(|s| s.image.as_deref())
            })
            .or(ir.default_image.as_deref())
            .unwrap_or_else(|| options.resolved_image());
        let adapted_image =
            translate_inline_expressions(step_image, source, Platform::WoodpeckerCi).value;

        // Check if this job is purely a Woodpecker Plugin step
        let is_pure_plugin = job.steps.len() == 1
            && matches!(job.steps[0].kind, StepKind::Plugin { .. });

        if options.annotate_yaml && (job.environment.is_some() || job.manual_approval) {
            let env_name = job
                .environment
                .as_ref()
                .map(|e| e.name.as_str())
                .unwrap_or("manual-approval");
            out.push_str(&format!(
                "  # SECURITY: Enable Woodpecker Gated approval & restrict deployment triggers for '{}'.\n",
                env_name
            ));
        }

        out.push_str(&format!("  - name: {}\n", yaml_quote(&job.id)));

        if is_pure_plugin {
            if let StepKind::Plugin {
                ref image,
                ref settings,
            } = job.steps[0].kind
            {
                let base_img = image
                    .trim()
                    .trim_start_matches("docker.io/")
                    .split(':')
                    .next()
                    .unwrap_or(image)
                    .to_ascii_lowercase();
                let migrated_image: Option<&'static str> = match base_img.as_str() {
                    "plugins/docker"
                    | "plugins/ecr"
                    | "plugins/gcr"
                    | "plugins/acr"
                    | "plugins/kaniko" => Some("woodpeckerci/plugin-kaniko"),
                    _ => None,
                };
                let effective_image = if let Some(replacement) = migrated_image {
                    if options.annotate_yaml {
                        out.push_str(&format!(
                            "    # Migrated legacy Drone plugin '{}' -> '{}' for Woodpecker v3 compatibility\n",
                            image, replacement
                        ));
                    }
                    diags.push(Diagnostic {
                        code: "PL-WP-PLUGIN-MIGRATION".to_string(),
                        severity: Severity::Warning,
                        status: FeatureStatus::Partial,
                        feature: "plugins".to_string(),
                        source_line: job.source_line,
                        source_path: format!("jobs.{}.image", job.id),
                        message_en: format!(
                            "Legacy Drone plugin '{}' is no longer privileged by default in Woodpecker CI v3; migrated to '{}' so pipelines pass woodpecker-cli lint.",
                            image, replacement
                        ),
                        message_de: format!(
                            "Das Legacy-Drone-Plugin '{}' ist in Woodpecker CI v3 standardmässig nicht mehr privilegiert; auf '{}' migriert, damit woodpecker-cli lint besteht.",
                            image, replacement
                        ),
                        manual_step_en: format!(
                            "Verify plugin settings for '{}' (or explicitly allowlist '{}' in WOODPECKER_PLUGINS_PRIVILEGED if you must keep the legacy image).",
                            replacement, image
                        ),
                        manual_step_de: format!(
                            "Prüfen Sie die Plugin-Einstellungen für '{}' (oder nehmen Sie '{}' explizit in WOODPECKER_PLUGINS_PRIVILEGED auf, falls das Legacy-Image erforderlich ist).",
                            replacement, image
                        ),
                    });
                    replacement
                } else {
                    image.as_str()
                };
                out.push_str(&format!("    image: {}\n", yaml_quote(effective_image)));
                emit_wp_env_map(
                    &mut out,
                    4,
                    "settings",
                    settings,
                    source,
                    &mut diags,
                    &format!("jobs.{}.settings", job.id),
                    job.source_line,
                );
            }
        } else {
            out.push_str(&format!("    image: {}\n", yaml_quote(&adapted_image)));

            // Shared working directory if applicable
            let workdirs: Vec<&str> = job
                .steps
                .iter()
                .filter_map(|s| s.working_directory.as_deref())
                .collect();
            if !workdirs.is_empty() && workdirs.iter().all(|w| *w == workdirs[0]) {
                out.push_str(&format!("    directory: {}\n", yaml_quote(workdirs[0])));
            }

            // Combine top-level env + job env + step env
            let mut combined_env = ir.env.clone();
            for (k, v) in &job.env {
                combined_env.insert(k.clone(), v.clone());
            }
            for step in &job.steps {
                for (k, v) in &step.env {
                    combined_env.insert(k.clone(), v.clone());
                }
            }
            emit_wp_env_map(
                &mut out,
                4,
                "environment",
                &combined_env,
                source,
                &mut diags,
                &format!("jobs.{}.environment", job.id),
                job.source_line,
            );

            // Build commands list
            let mut cmds: Vec<String> = Vec::new();
            for (s_idx, step) in job.steps.iter().enumerate() {
                let step_path = format!("jobs.{}.steps[{}]", job.id, s_idx);
                match &step.kind {
                    StepKind::Checkout { .. }
                    | StepKind::Cache(_)
                    | StepKind::ArtifactUpload(_)
                    | StepKind::ArtifactDownload(_) => {}
                    StepKind::Action { reference, .. } => {
                        cmds.push(format!(
                            "echo \"Manual adaptation required for Actions step {}\"",
                            reference
                        ));
                    }
                    StepKind::Plugin { image, .. } => {
                        cmds.push(format!(
                            "echo \"Manual adaptation required for plugin {}\"",
                            image
                        ));
                    }
                    StepKind::Run { commands, .. } => {
                        let need_subshell_dir = step.working_directory.is_some()
                            && !(workdirs.len() > 0 && workdirs.iter().all(|w| *w == workdirs[0]));
                        for c in commands {
                            let tr = translate_shell_command(c, source, Platform::WoodpeckerCi);
                            if tr.partial {
                                if let Some(r) = tr.reason {
                                    diags.push(make_expr_diagnostic(
                                        &r,
                                        format!("{}.run", step_path),
                                        step.source_line,
                                    ));
                                }
                            }
                            if need_subshell_dir {
                                let dir = step.working_directory.as_deref().unwrap_or(".");
                                cmds.push(format!("(cd '{}' && {})", dir.replace('\'', "'\"'\"'"), tr.value));
                            } else {
                                cmds.push(tr.value);
                            }
                        }
                    }
                }
            }
            if cmds.is_empty() {
                cmds.push(format!("echo \"Step {} ready for review\"", job.id));
            }
            out.push_str("    commands:\n");
            for c in cmds {
                out.push_str(&format!("      - {}\n", yaml_quote(&c)));
            }
        }

        // depends_on (in Woodpecker DAG mode)
        if any_explicit_needs {
            let clean_deps: Vec<&String> = job
                .needs
                .iter()
                .filter(|d| d.as_str() != job.id.as_str() && valid_job_ids.contains(d.as_str()))
                .collect();
            if !clean_deps.is_empty() {
                out.push_str("    depends_on:\n");
                for dep in clean_deps {
                    out.push_str(&format!("      - {}\n", yaml_quote(dep)));
                }
            }
        }

        if job.continue_on_error {
            out.push_str("    failure: ignore\n");
        }

        // Step-level when filter for manual/deployment gates
        if job.manual_approval || job.environment.is_some() {
            out.push_str("    when:\n");
            out.push_str("      - event:\n");
            out.push_str("          - deployment\n");
            out.push_str("          - manual\n");
        }
    }

    ExportOutput {
        yaml: out,
        diagnostics: diags,
    }
}
