use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

use crate::exporters::ExportOutput;
use crate::expressions::{
    make_expr_diagnostic, translate_inline_expressions, translate_shell_command,
};
use crate::ir::{EnvValue, Job, MatrixStrategy, PipelineIr, Step, StepKind, Trigger};
use crate::model::{ConvertOptions, Diagnostic, Platform};
use crate::secrets::canonical_secret_name;

/// Safely single-quote a Groovy string literal (`'...'`), preventing GString interpolation.
fn groovy_sq(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// Safely triple-single-quote a multiline Groovy string (`'''...'''`), preventing GString interpolation.
fn groovy_triple_sq(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    out.push_str("'''\n");
    let normalized = s.replace('\r', "");
    // Escape backslashes first, then escape any triple single quotes
    let mut escaped = normalized.replace('\\', "\\\\").replace("'''", "\\'\\'\\'");
    if escaped.ends_with('\'') {
        escaped.pop();
        escaped.push_str("\\'");
    }
    out.push_str(&escaped);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("'''");
    out
}

fn sanitize_comment(s: &str) -> String {
    s.replace('\r', "").replace('\n', " ").trim().to_string()
}

/// Compute topological waves from `ir.jobs` (preserving declaration order within each wave).
/// Falls back to declaration order for remaining jobs if a cycle exists.
fn compute_topological_waves<'a>(jobs: &'a [Job]) -> Vec<Vec<&'a Job>> {
    if jobs.is_empty() {
        return Vec::new();
    }

    let id_set: HashSet<&str> = jobs.iter().map(|j| j.id.as_str()).collect();
    let mut in_degree: HashMap<&str, usize> = HashMap::new();
    let mut dependents: HashMap<&str, Vec<&str>> = HashMap::new();

    for job in jobs {
        let valid_deps: HashSet<&str> = job
            .needs
            .iter()
            .map(|d| d.as_str())
            .filter(|d| *d != job.id.as_str() && id_set.contains(d))
            .collect();
        in_degree.insert(job.id.as_str(), valid_deps.len());
        for dep in valid_deps {
            dependents.entry(dep).or_default().push(job.id.as_str());
        }
    }

    let mut scheduled: HashSet<&str> = HashSet::new();
    let mut waves: Vec<Vec<&'a Job>> = Vec::new();

    loop {
        let wave: Vec<&'a Job> = jobs
            .iter()
            .filter(|j| {
                !scheduled.contains(j.id.as_str())
                    && in_degree.get(j.id.as_str()).copied().unwrap_or(0) == 0
            })
            .collect();

        if wave.is_empty() {
            break;
        }

        for j in &wave {
            scheduled.insert(j.id.as_str());
        }
        for j in &wave {
            if let Some(children) = dependents.get(j.id.as_str()) {
                for &child in children {
                    if let Some(deg) = in_degree.get_mut(child) {
                        *deg = deg.saturating_sub(1);
                    }
                }
            }
        }
        waves.push(wave);
    }

    // Fallback for cyclic DAGs: emit remaining jobs in declaration order
    let remaining: Vec<&'a Job> = jobs
        .iter()
        .filter(|j| !scheduled.contains(j.id.as_str()))
        .collect();
    for j in remaining {
        waves.push(vec![j]);
    }

    waves
}

fn emit_env_block(
    out: &mut String,
    indent: usize,
    env: &IndexMap<String, EnvValue>,
    source: Platform,
    bound_secrets: &mut HashSet<String>,
    diags: &mut Vec<Diagnostic>,
    path_prefix: &str,
    line: Option<usize>,
) {
    if env.is_empty() {
        return;
    }
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 4);
    out.push_str(&format!("{}environment {{\n", pad));
    for (k, v) in env {
        let key_clean: String = k
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if key_clean.is_empty() {
            continue;
        }
        match v {
            EnvValue::SecretRef(sec) => {
                let canon = canonical_secret_name(sec);
                bound_secrets.insert(canon.clone());
                out.push_str(&format!(
                    "{}{} = credentials({})\n",
                    inner,
                    key_clean,
                    groovy_sq(&canon)
                ));
            }
            EnvValue::Literal(val) | EnvValue::Expression(val) => {
                let tr = translate_inline_expressions(val, source, Platform::JenkinsDeclarative);
                if tr.partial {
                    if let Some(reason) = tr.reason {
                        diags.push(make_expr_diagnostic(
                            &reason,
                            format!("{}.{}", path_prefix, k),
                            line,
                        ));
                    }
                }
                out.push_str(&format!(
                    "{}{} = {}\n",
                    inner,
                    key_clean,
                    groovy_sq(&tr.value)
                ));
            }
        }
    }
    out.push_str(&format!("{}}}\n", pad));
}

fn extract_branch_from_condition(cond: &str) -> Option<String> {
    let trimmed = cond
        .trim()
        .strip_prefix("${{")
        .and_then(|s| s.strip_suffix("}}"))
        .map(|s| s.trim())
        .unwrap_or(cond.trim());

    let prefixes = [
        "github.ref == 'refs/heads/",
        "github.ref == \"refs/heads/",
        "github.ref_name == '",
        "github.ref_name == \"",
        "$CI_COMMIT_BRANCH == \"",
        "$CI_COMMIT_BRANCH == '",
        "$CI_COMMIT_REF_NAME == \"",
        "$CI_COMMIT_REF_NAME == '",
        "CI_COMMIT_BRANCH == '",
        "CI_COMMIT_BRANCH == \"",
    ];
    for p in prefixes {
        if let Some(rest) = trimmed.strip_prefix(p) {
            if let Some(end_q) = rest.find(['\'', '"']) {
                let branch = &rest[..end_q];
                if !branch.is_empty() && rest[end_q + 1..].trim().is_empty() {
                    return Some(branch.to_string());
                }
            }
        }
    }
    None
}

fn emit_when_block(
    out: &mut String,
    indent: usize,
    cond: &str,
    job_id: &str,
    line: Option<usize>,
    diags: &mut Vec<Diagnostic>,
) {
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 4);
    let trimmed = cond.trim();
    if trimmed.is_empty() {
        return;
    }

    if let Some(branch) = extract_branch_from_condition(trimmed) {
        out.push_str(&format!("{}when {{\n", pad));
        out.push_str(&format!("{}branch {}\n", inner, groovy_sq(&branch)));
        out.push_str(&format!("{}}}\n", pad));
        return;
    }

    if trimmed.contains("ref_type == 'tag'")
        || trimmed.contains("ref_type == \"tag\"")
        || trimmed == "$CI_COMMIT_TAG"
        || trimmed == "${CI_COMMIT_TAG}"
    {
        out.push_str(&format!("{}when {{\n", pad));
        out.push_str(&format!("{}buildingTag()\n", inner));
        out.push_str(&format!("{}}}\n", pad));
        return;
    }

    diags.push(make_expr_diagnostic(
        &format!(
            "Condition '{}' requires manual review in Jenkins 'when {{ expression {{ ... }} }}'",
            trimmed
        ),
        format!("jobs.{}.condition", job_id),
        line,
    ));
    let safe_comment = sanitize_comment(trimmed).replace("*/", "* /");
    out.push_str(&format!("{}when {{\n", pad));
    out.push_str(&format!(
        "{}expression {{ return true /* TODO: adapt condition: {} */ }}\n",
        inner, safe_comment
    ));
    out.push_str(&format!("{}}}\n", pad));
}

fn collect_unbound_step_secrets(
    steps: &[&Step],
    already_bound: &HashSet<String>,
) -> Vec<(String, String)> {
    // Returns Vec<(cred_id, env_var)>
    let mut out = Vec::new();
    let mut seen_vars = HashSet::new();

    let mut check_map = |map: &IndexMap<String, EnvValue>| {
        for (k, v) in map {
            if let EnvValue::SecretRef(sec) = v {
                let cred_id = canonical_secret_name(sec);
                let var_name = canonical_secret_name(k);
                if !already_bound.contains(&cred_id) && seen_vars.insert(var_name.clone()) {
                    out.push((cred_id, var_name));
                }
            }
        }
    };

    for step in steps {
        check_map(&step.env);
        match &step.kind {
            StepKind::Action { with, .. } => check_map(with),
            StepKind::Plugin { settings, .. } => check_map(settings),
            _ => {}
        }
    }

    out
}

fn emit_single_step(
    out: &mut String,
    indent: usize,
    step: &Step,
    source: Platform,
    options: &ConvertOptions,
    diags: &mut Vec<Diagnostic>,
    job_id: &str,
    step_idx: usize,
) -> bool {
    let pad = " ".repeat(indent);

    let emit_body = |out: &mut String, body_indent: usize, diags: &mut Vec<Diagnostic>| -> bool {
        let bpad = " ".repeat(body_indent);
        match &step.kind {
            StepKind::Checkout { .. } => {
                out.push_str(&format!("{}checkout scm\n", bpad));
                true
            }
            StepKind::Run { commands, .. } => {
                let mut translated_lines: Vec<String> = Vec::new();
                for cmd in commands {
                    let tr = translate_shell_command(cmd, source, Platform::JenkinsDeclarative);
                    if tr.partial {
                        if let Some(reason) = tr.reason {
                            diags.push(make_expr_diagnostic(
                                &reason,
                                format!("jobs.{}.steps[{}].run", job_id, step_idx),
                                step.source_line,
                            ));
                        }
                    }
                    translated_lines.push(tr.value);
                }
                let joined = translated_lines.join("\n");
                let trimmed = joined.trim();
                if trimmed.is_empty() {
                    out.push_str(&format!("{}sh 'echo \"noop\"'\n", bpad));
                } else if !trimmed.contains('\n') {
                    out.push_str(&format!("{}sh {}\n", bpad, groovy_sq(trimmed)));
                } else {
                    out.push_str(&format!("{}sh {}\n", bpad, groovy_triple_sq(trimmed)));
                }
                true
            }
            StepKind::ArtifactUpload(cfg) => {
                let pattern = if cfg.paths.is_empty() {
                    "*".to_string()
                } else {
                    cfg.paths.join(", ")
                };
                out.push_str(&format!(
                    "{}archiveArtifacts artifacts: {}, allowEmptyArchive: true\n",
                    bpad,
                    groovy_sq(&pattern)
                ));
                true
            }
            StepKind::ArtifactDownload(dl) => {
                let name = dl.name.as_deref().unwrap_or("artifact");
                if options.annotate_yaml {
                    out.push_str(&format!(
                        "{}// TODO: configure Jenkins copyArtifacts or unstash for '{}'\n",
                        bpad,
                        sanitize_comment(name)
                    ));
                }
                let msg = format!("TODO: download artifact {}", name);
                out.push_str(&format!(
                    "{}sh {}\n",
                    bpad,
                    groovy_sq(&format!("echo {}", shell_dq(&msg)))
                ));
                true
            }
            StepKind::Cache(cache) => {
                if options.annotate_yaml {
                    out.push_str(&format!(
                        "{}// TODO: configure Jenkins cache/stash for key '{}' (paths: {})\n",
                        bpad,
                        sanitize_comment(&cache.key),
                        sanitize_comment(&cache.paths.join(", "))
                    ));
                }
                let msg = format!("TODO: configure cache {}", cache.key);
                out.push_str(&format!(
                    "{}sh {}\n",
                    bpad,
                    groovy_sq(&format!("echo {}", shell_dq(&msg)))
                ));
                true
            }
            StepKind::Action { reference, .. } => {
                if options.annotate_yaml {
                    out.push_str(&format!(
                        "{}// TODO: replace Action '{}' with native Jenkins step or CLI tool\n",
                        bpad,
                        sanitize_comment(reference)
                    ));
                }
                let msg = format!("TODO: replace Action {}", reference);
                out.push_str(&format!(
                    "{}sh {}\n",
                    bpad,
                    groovy_sq(&format!("echo {}", shell_dq(&msg)))
                ));
                true
            }
            StepKind::Plugin { image, .. } => {
                if options.annotate_yaml {
                    out.push_str(&format!(
                        "{}// TODO: replace Woodpecker plugin '{}' with Jenkins container/CLI step\n",
                        bpad,
                        sanitize_comment(image)
                    ));
                }
                let msg = format!("TODO: replace plugin {}", image);
                out.push_str(&format!(
                    "{}sh {}\n",
                    bpad,
                    groovy_sq(&format!("echo {}", shell_dq(&msg)))
                ));
                true
            }
        }
    };

    if let Some(ref wd) = step.working_directory {
        if !wd.trim().is_empty() {
            out.push_str(&format!("{}dir({}) {{\n", pad, groovy_sq(wd)));
            let emitted = emit_body(out, indent + 4, diags);
            out.push_str(&format!("{}}}\n", pad));
            return emitted;
        }
    }

    emit_body(out, indent, diags)
}

fn shell_dq(s: &str) -> String {
    let cleaned = s.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$");
    format!("\"{}\"", cleaned)
}

#[allow(clippy::too_many_arguments)]
fn emit_steps_list(
    out: &mut String,
    indent: usize,
    steps: &[&Step],
    extra_artifacts: &[&crate::ir::ArtifactConfig],
    already_bound_secrets: &HashSet<String>,
    source: Platform,
    options: &ConvertOptions,
    diags: &mut Vec<Diagnostic>,
    job_id: &str,
) {
    let pad = " ".repeat(indent);
    let unbound = collect_unbound_step_secrets(steps, already_bound_secrets);

    let (body_indent, wrapped) = if !unbound.is_empty() {
        let bindings: Vec<String> = unbound
            .iter()
            .map(|(cred, var)| {
                format!(
                    "string(credentialsId: {}, variable: {})",
                    groovy_sq(cred),
                    groovy_sq(var)
                )
            })
            .collect();
        out.push_str(&format!(
            "{}withCredentials([{}]) {{\n",
            pad,
            bindings.join(", ")
        ));
        (indent + 4, true)
    } else {
        (indent, false)
    };

    let mut emitted_any = false;
    for (idx, step) in steps.iter().enumerate() {
        if emit_single_step(out, body_indent, step, source, options, diags, job_id, idx) {
            emitted_any = true;
        }
    }

    // Emit job-level artifacts (e.g. from GitLab CI) that weren't emitted as StepKind::ArtifactUpload
    let bpad = " ".repeat(body_indent);
    for cfg in extra_artifacts {
        let pattern = if cfg.paths.is_empty() {
            "*".to_string()
        } else {
            cfg.paths.join(", ")
        };
        out.push_str(&format!(
            "{}archiveArtifacts artifacts: {}, allowEmptyArchive: true\n",
            bpad,
            groovy_sq(&pattern)
        ));
        emitted_any = true;
    }

    if !emitted_any {
        out.push_str(&format!("{}sh 'echo \"noop\"'\n", bpad));
    }

    if wrapped {
        out.push_str(&format!("{}}}\n", pad));
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_matrix_block(
    out: &mut String,
    indent: usize,
    matrix: &MatrixStrategy,
    normal_steps: &[&Step],
    extra_artifacts: &[&crate::ir::ArtifactConfig],
    bound_secrets: &HashSet<String>,
    source: Platform,
    options: &ConvertOptions,
    diags: &mut Vec<Diagnostic>,
    job_id: &str,
) {
    let pad = " ".repeat(indent);
    let p1 = " ".repeat(indent + 4);
    let p2 = " ".repeat(indent + 8);
    let p3 = " ".repeat(indent + 12);

    out.push_str(&format!("{}matrix {{\n", pad));
    out.push_str(&format!("{}axes {{\n", p1));
    for (dim_name, values) in &matrix.dimensions {
        if values.is_empty() {
            continue;
        }
        out.push_str(&format!("{}axis {{\n", p2));
        out.push_str(&format!("{}name {}\n", p3, groovy_sq(dim_name)));
        let vals: Vec<String> = values.iter().map(|v| groovy_sq(v)).collect();
        out.push_str(&format!("{}values {}\n", p3, vals.join(", ")));
        out.push_str(&format!("{}}}\n", p2));
    }
    out.push_str(&format!("{}}}\n", p1));

    if !matrix.exclude.is_empty() {
        out.push_str(&format!("{}excludes {{\n", p1));
        for combo in &matrix.exclude {
            if combo.is_empty() {
                continue;
            }
            out.push_str(&format!("{}exclude {{\n", p2));
            for (k, v) in combo {
                out.push_str(&format!("{}axis {{\n", p3));
                out.push_str(&format!("{}    name {}\n", p3, groovy_sq(k)));
                out.push_str(&format!("{}    values {}\n", p3, groovy_sq(v)));
                out.push_str(&format!("{}}}\n", p3));
            }
            out.push_str(&format!("{}}}\n", p2));
        }
        out.push_str(&format!("{}}}\n", p1));
    }

    out.push_str(&format!("{}stages {{\n", p1));
    out.push_str(&format!("{}stage('Matrix Run') {{\n", p2));
    out.push_str(&format!("{}steps {{\n", p3));
    emit_steps_list(
        out,
        indent + 16,
        normal_steps,
        extra_artifacts,
        bound_secrets,
        source,
        options,
        diags,
        job_id,
    );
    out.push_str(&format!("{}}}\n", p3));
    out.push_str(&format!("{}}}\n", p2));
    out.push_str(&format!("{}}}\n", p1));
    out.push_str(&format!("{}}}\n", pad));
}

#[allow(clippy::too_many_arguments)]
fn emit_job_stage(
    out: &mut String,
    indent: usize,
    job: &Job,
    top_bound_secrets: &HashSet<String>,
    source: Platform,
    options: &ConvertOptions,
    diags: &mut Vec<Diagnostic>,
) {
    let pad = " ".repeat(indent);
    let inner = " ".repeat(indent + 4);
    let stage_title = job.name.as_deref().unwrap_or(&job.id);
    out.push_str(&format!("{}stage({}) {{\n", pad, groovy_sq(stage_title)));

    // Stage agent (container image or runner label)
    if let Some(ref img) = job.container_image {
        out.push_str(&format!("{}agent {{\n", inner));
        out.push_str(&format!("{}    docker {{\n", inner));
        out.push_str(&format!("{}        image {}\n", inner, groovy_sq(img)));
        out.push_str(&format!("{}    }}\n", inner));
        out.push_str(&format!("{}}}\n", inner));
    } else if let Some(first_lbl) = job.runs_on.first() {
        out.push_str(&format!("{}agent {{\n", inner));
        out.push_str(&format!("{}    label {}\n", inner, groovy_sq(first_lbl)));
        out.push_str(&format!("{}}}\n", inner));
    }

    // Stage timeout option
    if let Some(mins) = job.timeout_minutes {
        out.push_str(&format!("{}options {{\n", inner));
        out.push_str(&format!(
            "{}    timeout(time: {}, unit: 'MINUTES')\n",
            inner,
            mins.max(1)
        ));
        out.push_str(&format!("{}}}\n", inner));
    }

    // Stage when
    if let Some(ref cond) = job.condition {
        emit_when_block(out, indent + 4, cond, &job.id, job.source_line, diags);
    }

    // Stage input (manual approval / protected environment)
    if job.manual_approval || job.environment.is_some() {
        let env_label = job
            .environment
            .as_ref()
            .map(|e| e.name.as_str())
            .unwrap_or(&job.id);
        let msg = format!("Approve deployment to {}", env_label);
        out.push_str(&format!("{}input {{\n", inner));
        out.push_str(&format!("{}    message {}\n", inner, groovy_sq(&msg)));
        out.push_str(&format!("{}}}\n", inner));
    }

    // Stage environment (include job env + any secret references from sidecar services)
    let mut stage_env = job.env.clone();
    for svc in &job.services {
        if options.annotate_yaml {
            out.push_str(&format!(
                "{}// Sidecar service '{}' ({}) requires Docker/Kubernetes podTemplate in Jenkins\n",
                inner,
                sanitize_comment(&svc.name),
                sanitize_comment(&svc.image)
            ));
        }
        for (k, v) in &svc.env {
            if let EnvValue::SecretRef(_) = v {
                stage_env.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }
    let mut stage_bound_secrets = top_bound_secrets.clone();
    emit_env_block(
        out,
        indent + 4,
        &stage_env,
        source,
        &mut stage_bound_secrets,
        diags,
        &format!("jobs.{}.env", job.id),
        job.source_line,
    );

    // Partition steps into normal steps vs post steps
    let mut normal_steps: Vec<&Step> = Vec::new();
    let mut post_always: Vec<&Step> = Vec::new();
    let mut post_failure: Vec<&Step> = Vec::new();
    let mut post_success: Vec<&Step> = Vec::new();

    for step in &job.steps {
        match step.condition.as_deref().map(|c| c.trim()) {
            Some("always()") => post_always.push(step),
            Some("failure()") => post_failure.push(step),
            Some("success()") => post_success.push(step),
            _ => normal_steps.push(step),
        }
    }

    // Determine job-level artifacts not already represented by a StepKind::ArtifactUpload step
    let has_artifact_step = normal_steps
        .iter()
        .any(|s| matches!(s.kind, StepKind::ArtifactUpload(_)));
    let extra_artifacts: Vec<&crate::ir::ArtifactConfig> = if has_artifact_step {
        Vec::new()
    } else {
        job.artifacts_upload.iter().collect()
    };

    // Matrix or direct steps
    if let Some(ref matrix) = job.matrix {
        if !matrix.dimensions.is_empty() {
            emit_matrix_block(
                out,
                indent + 4,
                matrix,
                &normal_steps,
                &extra_artifacts,
                &stage_bound_secrets,
                source,
                options,
                diags,
                &job.id,
            );
        } else {
            out.push_str(&format!("{}steps {{\n", inner));
            emit_steps_list(
                out,
                indent + 8,
                &normal_steps,
                &extra_artifacts,
                &stage_bound_secrets,
                source,
                options,
                diags,
                &job.id,
            );
            out.push_str(&format!("{}}}\n", inner));
        }
    } else {
        out.push_str(&format!("{}steps {{\n", inner));
        emit_steps_list(
            out,
            indent + 8,
            &normal_steps,
            &extra_artifacts,
            &stage_bound_secrets,
            source,
            options,
            diags,
            &job.id,
        );
        out.push_str(&format!("{}}}\n", inner));
    }

    // Optional stage post { always / failure / success }
    if !post_always.is_empty() || !post_failure.is_empty() || !post_success.is_empty() {
        out.push_str(&format!("{}post {{\n", inner));
        let post_inner = " ".repeat(indent + 8);
        if !post_always.is_empty() {
            out.push_str(&format!("{}always {{\n", post_inner));
            emit_steps_list(
                out,
                indent + 12,
                &post_always,
                &[],
                &stage_bound_secrets,
                source,
                options,
                diags,
                &job.id,
            );
            out.push_str(&format!("{}}}\n", post_inner));
        }
        if !post_failure.is_empty() {
            out.push_str(&format!("{}failure {{\n", post_inner));
            emit_steps_list(
                out,
                indent + 12,
                &post_failure,
                &[],
                &stage_bound_secrets,
                source,
                options,
                diags,
                &job.id,
            );
            out.push_str(&format!("{}}}\n", post_inner));
        }
        if !post_success.is_empty() {
            out.push_str(&format!("{}success {{\n", post_inner));
            emit_steps_list(
                out,
                indent + 12,
                &post_success,
                &[],
                &stage_bound_secrets,
                source,
                options,
                diags,
                &job.id,
            );
            out.push_str(&format!("{}}}\n", post_inner));
        }
        out.push_str(&format!("{}}}\n", inner));
    }

    out.push_str(&format!("{}}}\n", pad));
}

/// Export Pipeline IR v1 to a valid, deterministic Declarative `Jenkinsfile`.
pub fn export(ir: &PipelineIr, options: &ConvertOptions) -> ExportOutput {
    let mut out = String::new();
    let mut diags = Vec::new();

    if options.annotate_yaml {
        out.push_str("// Generated by ZeroLog Pipeline Converter (local-only, deterministic)\n");
        out.push_str(&format!(
            "// Source: {} -> Target: jenkins-declarative\n",
            ir.source_platform.id()
        ));
    }

    out.push_str("pipeline {\n");

    // 1. Top-level agent
    let chosen_image = ir.default_image.as_deref().or_else(|| {
        options
            .default_image
            .as_deref()
            .filter(|s| !s.trim().is_empty())
    });
    if let Some(img) = chosen_image {
        out.push_str("    agent {\n");
        out.push_str("        docker {\n");
        out.push_str(&format!("            image {}\n", groovy_sq(img)));
        out.push_str("        }\n");
        out.push_str("    }\n");
    } else {
        out.push_str("    agent any\n");
    }

    // 2. Top-level options
    if let Some(ref conc) = ir.concurrency {
        out.push_str("    options {\n");
        if conc.cancel_in_progress {
            out.push_str("        disableConcurrentBuilds(abortPrevious: true)\n");
        } else {
            out.push_str("        disableConcurrentBuilds()\n");
        }
        out.push_str("    }\n");
    }

    // 3. Top-level triggers (cron schedules)
    let mut crons: Vec<&str> = Vec::new();
    for trig in &ir.triggers {
        if let Trigger::Schedule { crons: cs } = trig {
            for c in cs {
                if !c.trim().is_empty() {
                    crons.push(c.as_str());
                }
            }
        }
    }
    if !crons.is_empty() {
        out.push_str("    triggers {\n");
        for c in crons {
            out.push_str(&format!("        cron({})\n", groovy_sq(c)));
        }
        out.push_str("    }\n");
    }

    // 4. Top-level parameters (Manual trigger inputs)
    let mut manual_params: Vec<(&String, &crate::ir::ManualInput)> = Vec::new();
    for trig in &ir.triggers {
        if let Trigger::Manual { inputs } = trig {
            for (k, v) in inputs {
                manual_params.push((k, v));
            }
        }
    }
    if !manual_params.is_empty() {
        out.push_str("    parameters {\n");
        for (k, inp) in manual_params {
            let desc = inp.description.as_deref().unwrap_or("");
            let is_bool = inp
                .input_type
                .as_deref()
                .map(|t| t.eq_ignore_ascii_case("boolean"))
                .unwrap_or(false);
            if is_bool {
                let def_bool = inp
                    .default_value
                    .as_deref()
                    .map(|v| v.eq_ignore_ascii_case("true"))
                    .unwrap_or(false);
                out.push_str(&format!(
                    "        booleanParam(name: {}, defaultValue: {}, description: {})\n",
                    groovy_sq(k),
                    def_bool,
                    groovy_sq(desc)
                ));
            } else {
                let def_val = inp.default_value.as_deref().unwrap_or("");
                out.push_str(&format!(
                    "        string(name: {}, defaultValue: {}, description: {})\n",
                    groovy_sq(k),
                    groovy_sq(def_val),
                    groovy_sq(desc)
                ));
            }
        }
        out.push_str("    }\n");
    }

    // 5. Top-level environment (include ir.env + any secret references from default_services)
    let mut top_env = ir.env.clone();
    for svc in &ir.default_services {
        for (k, v) in &svc.env {
            if let EnvValue::SecretRef(_) = v {
                top_env.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
    }
    let mut top_bound_secrets: HashSet<String> = HashSet::new();
    emit_env_block(
        &mut out,
        4,
        &top_env,
        ir.source_platform,
        &mut top_bound_secrets,
        &mut diags,
        "env",
        Some(1),
    );

    // 6. Top-level stages (topological waves)
    out.push_str("    stages {\n");
    let waves = compute_topological_waves(&ir.jobs);
    if waves.is_empty() {
        out.push_str("        stage('Default') {\n");
        out.push_str("            steps {\n");
        out.push_str("                sh 'echo \"noop\"'\n");
        out.push_str("            }\n");
        out.push_str("        }\n");
    } else {
        for (wave_idx, wave) in waves.iter().enumerate() {
            if wave.len() == 1 {
                emit_job_stage(
                    &mut out,
                    8,
                    wave[0],
                    &top_bound_secrets,
                    ir.source_platform,
                    options,
                    &mut diags,
                );
            } else {
                out.push_str(&format!("        stage('Wave {}') {{\n", wave_idx + 1));
                out.push_str("            parallel {\n");
                for job in wave {
                    emit_job_stage(
                        &mut out,
                        16,
                        job,
                        &top_bound_secrets,
                        ir.source_platform,
                        options,
                        &mut diags,
                    );
                }
                out.push_str("            }\n");
                out.push_str("        }\n");
            }
        }
    }
    out.push_str("    }\n");
    out.push_str("}\n");

    ExportOutput {
        yaml: out,
        diagnostics: diags,
    }
}
