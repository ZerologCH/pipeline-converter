use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

use crate::exporters::{yaml_key, yaml_quote, ExportOutput};
use crate::expressions::{
    make_expr_diagnostic, translate_condition, translate_inline_expressions,
    translate_shell_command,
};
use crate::ir::{EnvValue, Job, MatrixStrategy, PipelineIr, Service, StepKind, Trigger};
use crate::model::{ConvertOptions, Diagnostic, FeatureStatus, Platform, Severity};

const MAX_MATRIX_EXPANSION: usize = 16;

fn drone_secret_slug(name: &str) -> String {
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

fn sanitize_drone_step_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('-');
        }
    }
    let clean = out.trim_matches(['-', '_']).to_string();
    if clean.is_empty() {
        "step".to_string()
    } else {
        clean
    }
}

fn allocate_unique_name(base: &str, used: &mut HashSet<String>) -> String {
    let clean = sanitize_drone_step_name(base);
    if used.insert(clean.clone()) {
        return clean;
    }
    let mut counter = 2usize;
    loop {
        let candidate = format!("{}-{}", clean, counter);
        if used.insert(candidate.clone()) {
            return candidate;
        }
        counter += 1;
    }
}

fn emit_drone_trigger(out: &mut String, ir: &PipelineIr) {
    let mut events: Vec<String> = Vec::new();
    let mut branches_include: Vec<String> = Vec::new();
    let mut branches_exclude: Vec<String> = Vec::new();
    let mut crons: Vec<String> = Vec::new();

    let push_unique = |vec: &mut Vec<String>, val: &str| {
        if !vec.iter().any(|x| x == val) {
            vec.push(val.to_string());
        }
    };

    for trig in &ir.triggers {
        match trig {
            Trigger::Push {
                branches,
                branches_ignore,
                tags,
                ..
            } => {
                push_unique(&mut events, "push");
                for b in branches {
                    push_unique(&mut branches_include, b);
                }
                for b in branches_ignore {
                    push_unique(&mut branches_exclude, b);
                }
                if !tags.is_empty() {
                    push_unique(&mut events, "tag");
                }
            }
            Trigger::PullRequest { branches, .. } => {
                push_unique(&mut events, "pull_request");
                for b in branches {
                    push_unique(&mut branches_include, b);
                }
            }
            Trigger::Tag { .. } => {
                push_unique(&mut events, "tag");
            }
            Trigger::Schedule { crons: c_list } => {
                push_unique(&mut events, "cron");
                for c in c_list {
                    push_unique(&mut crons, c);
                }
            }
            Trigger::Manual { .. } => {
                push_unique(&mut events, "custom");
            }
            Trigger::Deployment { .. } => {
                push_unique(&mut events, "promote");
            }
            Trigger::WorkflowCall | Trigger::Custom { .. } => {}
        }
    }

    let needs_promote = ir
        .jobs
        .iter()
        .any(|j| j.manual_approval || j.environment.is_some());
    if needs_promote {
        push_unique(&mut events, "promote");
    }

    if events.is_empty() {
        events.push("push".to_string());
    }

    out.push_str("trigger:\n");
    out.push_str("  event:\n");
    for ev in &events {
        out.push_str(&format!("    - {}\n", yaml_quote(ev)));
    }

    if !branches_include.is_empty() && !branches_exclude.is_empty() {
        out.push_str("  branch:\n");
        out.push_str("    include:\n");
        for b in &branches_include {
            out.push_str(&format!("      - {}\n", yaml_quote(b)));
        }
        out.push_str("    exclude:\n");
        for b in &branches_exclude {
            out.push_str(&format!("      - {}\n", yaml_quote(b)));
        }
    } else if !branches_include.is_empty() {
        out.push_str("  branch:\n");
        for b in &branches_include {
            out.push_str(&format!("    - {}\n", yaml_quote(b)));
        }
    } else if !branches_exclude.is_empty() {
        out.push_str("  branch:\n");
        out.push_str("    exclude:\n");
        for b in &branches_exclude {
            out.push_str(&format!("      - {}\n", yaml_quote(b)));
        }
    }

    if !crons.is_empty() {
        out.push_str("  cron:\n");
        for c in &crons {
            out.push_str(&format!("    - {}\n", yaml_quote(c)));
        }
    }

    out.push('\n');
}

fn emit_drone_env_map(
    out: &mut String,
    indent: usize,
    key_name: &str,
    env: &IndexMap<String, EnvValue>,
    matrix_combo: &IndexMap<String, String>,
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
                    drone_secret_slug(sec)
                ));
            }
            EnvValue::Expression(expr) | EnvValue::Literal(expr) => {
                let substituted = substitute_matrix_vars(expr, matrix_combo);
                let tr = translate_inline_expressions(&substituted, source, Platform::DroneCi);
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
        let key = sanitize_drone_step_name(&svc.name);
        if seen.insert(key) {
            out.push(svc.clone());
        }
    }
    for job in &ir.jobs {
        for svc in &job.services {
            let key = sanitize_drone_step_name(&svc.name);
            if seen.insert(key) {
                out.push(svc.clone());
            }
        }
    }
    out
}

/// Expand a `MatrixStrategy` into concrete key-value combinations (capped at `MAX_MATRIX_EXPANSION`).
fn expand_matrix(strategy: &MatrixStrategy) -> (Vec<IndexMap<String, String>>, bool) {
    let mut combos: Vec<IndexMap<String, String>> = vec![IndexMap::new()];
    let mut truncated = false;

    for (dim_key, values) in &strategy.dimensions {
        if values.is_empty() {
            continue;
        }
        let mut next = Vec::new();
        for base in &combos {
            for val in values {
                if next.len() >= MAX_MATRIX_EXPANSION {
                    truncated = true;
                    break;
                }
                let mut item = base.clone();
                item.insert(dim_key.clone(), val.clone());
                next.push(item);
            }
            if truncated {
                break;
            }
        }
        combos = next;
    }

    // Remove excluded combinations
    if !strategy.exclude.is_empty() {
        combos.retain(|combo| {
            !strategy.exclude.iter().any(|ex| {
                ex.iter()
                    .all(|(ek, ev)| combo.get(ek).map(|v| v == ev).unwrap_or(false))
            })
        });
    }

    // Add include entries
    for inc in &strategy.include {
        if combos.len() >= MAX_MATRIX_EXPANSION {
            truncated = true;
            break;
        }
        combos.push(inc.clone());
    }

    combos.retain(|c| !c.is_empty());
    if combos.is_empty() {
        combos.push(IndexMap::new());
    }
    (combos, truncated)
}

fn substitute_matrix_vars(input: &str, combo: &IndexMap<String, String>) -> String {
    if combo.is_empty() {
        return input.to_string();
    }
    let mut out = input.to_string();
    for (k, v) in combo {
        let upper = k.to_ascii_uppercase().replace('-', "_");
        let patterns = [
            format!("${{{{ matrix.{} }}}}", k),
            format!("${{{{matrix.{}}}}}", k),
            format!("${{{}}}", k),
            format!("${{{}}}", upper),
            format!("${}", upper),
        ];
        for pat in &patterns {
            if out.contains(pat.as_str()) {
                out = out.replace(pat.as_str(), v);
            }
        }
    }
    out
}

fn emit_step_when_from_condition(
    out: &mut String,
    job: &Job,
    source: Platform,
    diags: &mut Vec<Diagnostic>,
) {
    if job.manual_approval || job.environment.is_some() {
        let env_name = job
            .environment
            .as_ref()
            .map(|e| e.name.as_str())
            .unwrap_or("production");
        out.push_str("    when:\n");
        out.push_str("      event:\n");
        out.push_str("        - promote\n");
        out.push_str("      target:\n");
        out.push_str(&format!("        - {}\n", yaml_quote(env_name)));
        return;
    }

    let Some(ref raw_cond) = job.condition else {
        return;
    };

    let (mapped, partial, reason) = translate_condition(raw_cond, source, Platform::DroneCi);
    if partial {
        if let Some(r) = reason {
            diags.push(make_expr_diagnostic(
                &r,
                format!("jobs.{}.when", job.id),
                job.source_line,
            ));
        }
    }
    let Some(cond) = mapped else {
        return;
    };

    let lower = cond.to_ascii_lowercase();
    let mut events: Vec<&str> = Vec::new();
    let mut branches: Vec<String> = Vec::new();
    let mut statuses: Vec<&str> = Vec::new();

    if lower.contains("ref_type == 'tag'")
        || lower.contains("ref_type == \"tag\"")
        || lower.contains("commit_tag")
        || lower.contains("drone_tag")
        || lower.contains("event == 'tag'")
    {
        events.push("tag");
    }
    if lower.contains("event_name == 'push'")
        || lower.contains("pipeline_source == 'push'")
        || lower.contains("pipeline_event == 'push'")
        || lower.contains("drone_build_event == 'push'")
    {
        events.push("push");
    }
    if lower.contains("event_name == 'pull_request'")
        || lower.contains("merge_request_event")
        || lower.contains("pipeline_event == 'pull_request'")
        || lower.contains("drone_build_event == 'pull_request'")
    {
        events.push("pull_request");
    }
    if lower.contains("failure()") {
        statuses.push("failure");
    }
    if lower.contains("always()") {
        statuses.push("success");
        statuses.push("failure");
    }

    // Extract simple branch equality like `== 'main'` or `== "main"`
    for marker in [
        "ref_name == '",
        "ref_name == \"",
        "commit_branch == '",
        "commit_branch == \"",
        "drone_branch == '",
        "drone_branch == \"",
        "refs/heads/",
    ] {
        if let Some(idx) = lower.find(marker) {
            let rest = &cond[idx + marker.len()..];
            let end = rest
                .find(|c: char| c == '\'' || c == '"' || c.is_whitespace() || c == ')')
                .unwrap_or(rest.len());
            let branch = rest[..end].trim();
            if !branch.is_empty() && !branches.iter().any(|b| b == branch) {
                branches.push(branch.to_string());
            }
        }
    }

    if !events.is_empty() || !branches.is_empty() || !statuses.is_empty() {
        out.push_str("    when:\n");
        if !events.is_empty() {
            out.push_str("      event:\n");
            for ev in events {
                out.push_str(&format!("        - {}\n", ev));
            }
        }
        if !branches.is_empty() {
            out.push_str("      branch:\n");
            for b in branches {
                out.push_str(&format!("        - {}\n", yaml_quote(&b)));
            }
        }
        if !statuses.is_empty() {
            out.push_str("      status:\n");
            for st in statuses {
                out.push_str(&format!("        - {}\n", st));
            }
        }
    }
}

pub fn export(ir: &PipelineIr, options: &ConvertOptions) -> ExportOutput {
    let mut out = String::new();
    let mut diags = Vec::new();
    let source = ir.source_platform;

    if options.annotate_yaml {
        out.push_str(&format!(
            "# Converted by ZeroLog Pipeline Converter ({} -> Drone CI)\n",
            source.display_name()
        ));
        out.push_str("# Local-only conversion; review diagnostics before enabling in production.\n");
    }

    // 1. Drone CI 1.x header
    out.push_str("kind: pipeline\n");
    out.push_str("type: docker\n");
    let pipe_name = ir.name.as_deref().unwrap_or("default");
    out.push_str(&format!("name: {}\n\n", yaml_quote(pipe_name)));

    let os = ir
        .top_level_labels
        .get("os")
        .map(|s| s.as_str())
        .unwrap_or("linux");
    let arch = ir
        .top_level_labels
        .get("arch")
        .map(|s| s.as_str())
        .unwrap_or("amd64");
    out.push_str("platform:\n");
    out.push_str(&format!("  os: {}\n", yaml_quote(os)));
    out.push_str(&format!("  arch: {}\n\n", yaml_quote(arch)));

    // 2. Top-level trigger
    emit_drone_trigger(&mut out, ir);

    // 3. Top-level services (default_services + job sidecar services)
    let services = collect_services(ir);
    if !services.is_empty() {
        out.push_str("services:\n");
        let empty_combo = IndexMap::new();
        for svc in &services {
            let svc_name = sanitize_drone_step_name(&svc.name);
            let svc_img = if svc.image.trim().is_empty() {
                options.resolved_image()
            } else {
                svc.image.as_str()
            };
            out.push_str(&format!("  - name: {}\n", yaml_quote(&svc_name)));
            out.push_str(&format!("    image: {}\n", yaml_quote(svc_img)));
            if !svc.ports.is_empty() {
                out.push_str("    ports:\n");
                for p in &svc.ports {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
            emit_drone_env_map(
                &mut out,
                4,
                "environment",
                &svc.env,
                &empty_combo,
                source,
                &mut diags,
                &format!("services.{}.env", svc_name),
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

    // Cache & artifact informational diagnostics
    let has_caches = ir.jobs.iter().any(|j| !j.caches.is_empty());
    let has_artifacts = ir
        .jobs
        .iter()
        .any(|j| !j.artifacts_upload.is_empty() || !j.artifacts_download.is_empty());

    if has_caches {
        diags.push(Diagnostic {
            code: "PL-DRONE-CACHE".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "cache".to_string(),
            source_line: ir
                .jobs
                .iter()
                .find_map(|j| j.caches.first().and_then(|c| c.source_line)),
            source_path: "cache".to_string(),
            message_en:
                "Drone CI 1.x does not have a built-in YAML 'cache:' block; persistent caching requires a cache plugin step (e.g. meltwater/drone-cache) with object storage credentials."
                    .to_string(),
            message_de:
                "Drone CI 1.x besitzt keinen eingebauten YAML-'cache:'-Block; persistentes Caching erfordert einen Cache-Plugin-Schritt (z. B. meltwater/drone-cache) mit Object-Storage-Zugangsdaten."
                    .to_string(),
            manual_step_en:
                "Add restore-cache and rebuild-cache Drone plugin steps if cross-build caching is required."
                    .to_string(),
            manual_step_de:
                "Fügen Sie bei Bedarf restore-cache- und rebuild-cache-Drone-Plugin-Schritte hinzu."
                    .to_string(),
        });
    }
    if has_artifacts {
        diags.push(Diagnostic {
            code: "PL-DRONE-ARTIFACTS".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "artifacts".to_string(),
            source_line: ir
                .jobs
                .iter()
                .find_map(|j| j.artifacts_upload.first().and_then(|a| a.source_line)),
            source_path: "artifacts".to_string(),
            message_en:
                "Drone CI shares the pipeline workspace automatically across steps in the same pipeline; external artifact retention requires an S3/release upload plugin (e.g. plugins/s3)."
                    .to_string(),
            message_de:
                "Drone CI teilt den Pipeline-Workspace automatisch zwischen Schritten derselben Pipeline; externe Artefakt-Aufbewahrung erfordert ein S3-/Release-Upload-Plugin (z. B. plugins/s3)."
                    .to_string(),
            manual_step_en:
                "Add a Drone upload plugin step if build artifacts must be retained outside the pipeline run."
                    .to_string(),
            manual_step_de:
                "Fügen Sie einen Drone-Upload-Plugin-Schritt hinzu, falls Build-Artefakte über den Pipeline-Lauf hinaus gespeichert werden sollen."
                    .to_string(),
        });
    }

    // 4. Pre-plan expanded step names for every job (handling matrix expansion & DAG mapping)
    let valid_job_ids: HashSet<&str> = ir.jobs.iter().map(|j| j.id.as_str()).collect();
    let any_explicit_needs = ir.jobs.iter().any(|j| {
        j.needs
            .iter()
            .any(|d| d.as_str() != j.id.as_str() && valid_job_ids.contains(d.as_str()))
    });

    let mut used_step_names: HashSet<String> = HashSet::new();
    let mut job_expanded_names: HashMap<String, Vec<String>> = HashMap::new();
    let mut planned_steps: Vec<(&Job, String, IndexMap<String, String>)> = Vec::new();
    let mut emitted_top_matrix_diag = false;

    for job in &ir.jobs {
        let effective_matrix = job.matrix.as_ref().or(ir.top_level_matrix.as_ref());
        if let Some(matrix) = effective_matrix {
            let (combos, truncated) = expand_matrix(matrix);
            let should_emit_diag = job.matrix.is_some() || !emitted_top_matrix_diag;
            if should_emit_diag {
                if job.matrix.is_none() {
                    emitted_top_matrix_diag = true;
                }
                let trunc_en = if truncated {
                    format!(" (capped at {} combinations)", MAX_MATRIX_EXPANSION)
                } else {
                    String::new()
                };
                let trunc_de = if truncated {
                    format!(" (begrenzt auf {} Kombinationen)", MAX_MATRIX_EXPANSION)
                } else {
                    String::new()
                };
                diags.push(Diagnostic {
                    code: "PL-FEAT-MATRIX-PARTIAL".to_string(),
                    severity: Severity::Warning,
                    status: FeatureStatus::Partial,
                    feature: "matrix".to_string(),
                    source_line: job.source_line,
                    source_path: format!("jobs.{}.matrix", job.id),
                    message_en: format!(
                        "Drone CI 1.x does not support native 'matrix:' strategies; expanded {} matrix combination(s) for job '{}' into explicit Drone steps{}.",
                        combos.len(),
                        job.id,
                        trunc_en
                    ),
                    message_de: format!(
                        "Drone CI 1.x unterstützt keine native 'matrix:'-Strategie; {} Matrix-Kombination(en) für Job '{}' wurden in explizite Drone-Schritte expandiert{}.",
                        combos.len(),
                        job.id,
                        trunc_de
                    ),
                    manual_step_en:
                        "Review the expanded Drone steps and consider Drone Starlark or Jsonnet pipelines if the matrix grows."
                            .to_string(),
                    manual_step_de:
                        "Prüfen Sie die expandierten Drone-Schritte und ziehen Sie Drone Starlark oder Jsonnet in Betracht, falls die Matrix grösser wird."
                            .to_string(),
                });
            }

            let mut names_for_job = Vec::new();
            for combo in combos {
                let suffix = combo
                    .values()
                    .map(|v| sanitize_drone_step_name(v))
                    .collect::<Vec<_>>()
                    .join("-");
                let base = if suffix.is_empty() {
                    job.id.clone()
                } else {
                    format!("{}-{}", job.id, suffix)
                };
                let step_name = allocate_unique_name(&base, &mut used_step_names);
                names_for_job.push(step_name.clone());
                planned_steps.push((job, step_name, combo));
            }
            job_expanded_names.insert(job.id.clone(), names_for_job);
        } else {
            let step_name = allocate_unique_name(&job.id, &mut used_step_names);
            job_expanded_names.insert(job.id.clone(), vec![step_name.clone()]);
            planned_steps.push((job, step_name, IndexMap::new()));
        }
    }

    // 5. Emit steps
    out.push_str("steps:\n");
    for (job, step_name, matrix_combo) in planned_steps {
        let raw_image = job
            .container_image
            .as_deref()
            .or_else(|| job.steps.iter().find_map(|s| s.image.as_deref()))
            .or(ir.default_image.as_deref())
            .unwrap_or_else(|| options.resolved_image());
        let sub_image = substitute_matrix_vars(raw_image, &matrix_combo);
        let adapted_image_raw =
            translate_inline_expressions(&sub_image, source, Platform::DroneCi).value;
        let adapted_image = if adapted_image_raw.trim().is_empty() {
            options.resolved_image().to_string()
        } else {
            adapted_image_raw
        };

        let is_pure_plugin =
            job.steps.len() == 1 && matches!(job.steps[0].kind, StepKind::Plugin { .. });

        if options.annotate_yaml && (job.environment.is_some() || job.manual_approval) {
            let env_name = job
                .environment
                .as_ref()
                .map(|e| e.name.as_str())
                .unwrap_or("production");
            out.push_str(&format!(
                "  # SECURITY: Restrict Drone promotion permissions and repository secrets for '{}'.\n",
                env_name
            ));
        }

        out.push_str(&format!("  - name: {}\n", yaml_quote(&step_name)));

        if is_pure_plugin {
            if let StepKind::Plugin {
                ref image,
                ref settings,
            } = job.steps[0].kind
            {
                let plugin_img = if image.trim().is_empty() {
                    options.resolved_image()
                } else {
                    image.as_str()
                };
                out.push_str(&format!("    image: {}\n", yaml_quote(plugin_img)));
                emit_drone_env_map(
                    &mut out,
                    4,
                    "settings",
                    settings,
                    &matrix_combo,
                    source,
                    &mut diags,
                    &format!("jobs.{}.settings", job.id),
                    job.source_line,
                );
            }
        } else {
            out.push_str(&format!("    image: {}\n", yaml_quote(&adapted_image)));

            // Combine top-level env + job env + step env + matrix dimension env vars
            let mut combined_env = ir.env.clone();
            for (k, v) in &job.env {
                combined_env.insert(k.clone(), v.clone());
            }
            for step in &job.steps {
                for (k, v) in &step.env {
                    combined_env.insert(k.clone(), v.clone());
                }
            }
            for (mk, mv) in &matrix_combo {
                let env_key = mk.to_ascii_uppercase().replace('-', "_");
                combined_env.insert(env_key, EnvValue::Literal(mv.clone()));
            }
            emit_drone_env_map(
                &mut out,
                4,
                "environment",
                &combined_env,
                &matrix_combo,
                source,
                &mut diags,
                &format!("jobs.{}.environment", job.id),
                job.source_line,
            );

            // Build commands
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
                        for c in commands {
                            let substituted = substitute_matrix_vars(c, &matrix_combo);
                            let tr = translate_shell_command(
                                &substituted,
                                source,
                                Platform::DroneCi,
                            );
                            if tr.partial {
                                if let Some(r) = tr.reason {
                                    diags.push(make_expr_diagnostic(
                                        &r,
                                        format!("{}.run", step_path),
                                        step.source_line,
                                    ));
                                }
                            }
                            if let Some(ref dir) = step.working_directory {
                                cmds.push(format!(
                                    "(cd '{}' && {})",
                                    dir.replace('\'', "'\"'\"'"),
                                    tr.value
                                ));
                            } else {
                                cmds.push(tr.value);
                            }
                        }
                    }
                }
            }
            if cmds.is_empty() {
                cmds.push(format!("echo \"Step {} ready for review\"", step_name));
            }
            out.push_str("    commands:\n");
            for c in cmds {
                out.push_str(&format!("      - {}\n", yaml_quote(&c)));
            }
        }

        // depends_on (preserving DAG edges, including expanded matrix upstream steps)
        if any_explicit_needs {
            let mut resolved_deps: Vec<String> = Vec::new();
            for dep in &job.needs {
                if dep.as_str() == job.id.as_str() || !valid_job_ids.contains(dep.as_str()) {
                    continue;
                }
                if let Some(expanded) = job_expanded_names.get(dep) {
                    for exp_name in expanded {
                        if exp_name != &step_name && !resolved_deps.contains(exp_name) {
                            resolved_deps.push(exp_name.clone());
                        }
                    }
                }
            }
            if !resolved_deps.is_empty() {
                out.push_str("    depends_on:\n");
                for dep in resolved_deps {
                    out.push_str(&format!("      - {}\n", yaml_quote(&dep)));
                }
            }
        }

        if job.continue_on_error {
            out.push_str("    failure: ignore\n");
        }

        emit_step_when_from_condition(&mut out, job, source, &mut diags);
    }

    ExportOutput {
        yaml: out,
        diagnostics: diags,
    }
}
