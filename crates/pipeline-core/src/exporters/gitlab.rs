use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

use crate::exporters::{yaml_key, yaml_quote, ExportOutput};
use crate::expressions::{
    make_expr_diagnostic, translate_condition, translate_inline_expressions,
    translate_shell_command,
};
use crate::ir::{EnvValue, Job, PipelineIr, StepKind, Trigger};
use crate::model::{ConvertOptions, Diagnostic, Platform};
use crate::secrets::canonical_secret_name;

fn compute_job_stages(ir: &PipelineIr) -> (Vec<String>, HashMap<String, String>) {
    let mut job_stage_map: HashMap<String, String> = HashMap::new();
    let mut stages: Vec<String> = Vec::new();

    // If IR already carries stages on all jobs, preserve them
    if !ir.stages.is_empty() && ir.jobs.iter().all(|j| j.stage.is_some()) {
        stages = ir.stages.clone();
        for job in &ir.jobs {
            if let Some(ref st) = job.stage {
                job_stage_map.insert(job.id.clone(), st.clone());
                if !stages.contains(st) {
                    stages.push(st.clone());
                }
            }
        }
        return (stages, job_stage_map);
    }

    // Otherwise infer stage levels from DAG depth + job semantics
    let job_ids: HashSet<&str> = ir.jobs.iter().map(|j| j.id.as_str()).collect();
    let mut depths: HashMap<String, usize> = HashMap::new();

    for _ in 0..=ir.jobs.len() {
        for job in &ir.jobs {
            let max_dep = job
                .needs
                .iter()
                .filter(|d| d.as_str() != job.id.as_str() && job_ids.contains(d.as_str()))
                .filter_map(|d| depths.get(d))
                .copied()
                .max()
                .map(|m| m + 1)
                .unwrap_or(0);
            let entry = depths.entry(job.id.clone()).or_insert(0);
            if max_dep > *entry {
                *entry = max_dep.min(ir.jobs.len());
            }
        }
    }

    let max_depth = depths.values().copied().max().unwrap_or(0);
    let stage_names: Vec<String> = match max_depth {
        0 => vec!["build".to_string()],
        1 => vec!["build".to_string(), "deploy".to_string()],
        2 => vec!["build".to_string(), "test".to_string(), "deploy".to_string()],
        n => (0..=n)
            .map(|i| match i {
                0 => "build".to_string(),
                1 => "test".to_string(),
                k if k == n => "deploy".to_string(),
                k => format!("stage_{}", k + 1),
            })
            .collect(),
    };

    for job in &ir.jobs {
        let d = depths.get(&job.id).copied().unwrap_or(0);
        let st = job
            .stage
            .clone()
            .unwrap_or_else(|| stage_names[d.min(stage_names.len() - 1)].clone());
        if !stages.contains(&st) {
            stages.push(st.clone());
        }
        job_stage_map.insert(job.id.clone(), st);
    }

    // Preserve logical order from stage_names
    let mut ordered_stages: Vec<String> = stage_names
        .into_iter()
        .filter(|s| stages.contains(s))
        .collect();
    for s in stages {
        if !ordered_stages.contains(&s) {
            ordered_stages.push(s);
        }
    }
    if ordered_stages.is_empty() {
        ordered_stages.push("test".to_string());
    }

    (ordered_stages, job_stage_map)
}

fn emit_gitlab_variables(
    out: &mut String,
    indent: usize,
    env: &IndexMap<String, EnvValue>,
    source: Platform,
    options: &ConvertOptions,
    diags: &mut Vec<Diagnostic>,
    path_prefix: &str,
    line: Option<usize>,
) {
    let pad = " ".repeat(indent);
    let mut concrete: Vec<(String, String)> = Vec::new();
    let mut secret_comments: Vec<String> = Vec::new();

    for (k, v) in env {
        match v {
            EnvValue::SecretRef(sec_name) => {
                let canon = canonical_secret_name(sec_name);
                if k == &canon {
                    secret_comments.push(canon);
                } else {
                    concrete.push((k.clone(), format!("${{{}}}", canon)));
                }
            }
            EnvValue::Expression(expr) | EnvValue::Literal(expr) => {
                let tr = translate_inline_expressions(expr, source, Platform::GitlabCi);
                if tr.partial {
                    if let Some(r) = tr.reason {
                        diags.push(make_expr_diagnostic(
                            &r,
                            format!("{}.{}", path_prefix, k),
                            line,
                        ));
                    }
                }
                concrete.push((k.clone(), tr.value));
            }
        }
    }

    if options.annotate_yaml {
        for sec in secret_comments {
            out.push_str(&format!(
                "{}# Secret required in GitLab CI/CD Variables (Masked): ${}\n",
                pad, sec
            ));
        }
    }

    if !concrete.is_empty() {
        out.push_str(&format!("{}variables:\n", pad));
        for (k, v) in concrete {
            out.push_str(&format!("{}  {}: {}\n", pad, yaml_key(&k), yaml_quote(&v)));
        }
    }
}

fn emit_workflow_rules(out: &mut String, ir: &PipelineIr) {
    let mut rules: Vec<String> = Vec::new();
    for trig in &ir.triggers {
        match trig {
            Trigger::Push { branches, tags, .. } => {
                if branches.is_empty() && tags.is_empty() {
                    let r = "$CI_PIPELINE_SOURCE == \"push\"".to_string();
                    if !rules.contains(&r) {
                        rules.push(r);
                    }
                } else {
                    for b in branches {
                        let r = format!("$CI_COMMIT_BRANCH == \"{}\"", b);
                        if !rules.contains(&r) {
                            rules.push(r);
                        }
                    }
                    if !tags.is_empty() {
                        let r = "$CI_COMMIT_TAG".to_string();
                        if !rules.contains(&r) {
                            rules.push(r);
                        }
                    }
                }
            }
            Trigger::Tag { .. } => {
                let r = "$CI_COMMIT_TAG".to_string();
                if !rules.contains(&r) {
                    rules.push(r);
                }
            }
            Trigger::PullRequest { .. } => {
                let r = "$CI_PIPELINE_SOURCE == \"merge_request_event\"".to_string();
                if !rules.contains(&r) {
                    rules.push(r);
                }
            }
            Trigger::Schedule { .. } => {
                let r = "$CI_PIPELINE_SOURCE == \"schedule\"".to_string();
                if !rules.contains(&r) {
                    rules.push(r);
                }
            }
            Trigger::Manual { .. } | Trigger::Deployment { .. } => {
                let r = "$CI_PIPELINE_SOURCE == \"web\"".to_string();
                if !rules.contains(&r) {
                    rules.push(r);
                }
            }
            Trigger::WorkflowCall | Trigger::Custom { .. } => {}
        }
    }

    if !rules.is_empty() {
        out.push_str("workflow:\n");
        out.push_str("  rules:\n");
        for r in rules {
            out.push_str(&format!("    - if: {}\n", yaml_quote(&r)));
        }
        out.push('\n');
    }
}

fn format_job_scripts(
    job: &Job,
    source: Platform,
    diags: &mut Vec<Diagnostic>,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for (s_idx, step) in job.steps.iter().enumerate() {
        let step_path = format!("jobs.{}.steps[{}]", job.id, s_idx);
        match &step.kind {
            StepKind::Checkout { .. } => {
                // GitLab CI checks out the repository automatically
            }
            StepKind::Cache(_) | StepKind::ArtifactUpload(_) | StepKind::ArtifactDownload(_) => {
                // Handled declaratively via GitLab cache:/artifacts:/needs:
            }
            StepKind::Action { reference, .. } => {
                lines.push(format!(
                    "echo \"Manual adaptation required for Actions step {}\"",
                    reference
                ));
            }
            StepKind::Plugin { image, settings } => {
                for (sk, sv) in settings {
                    let env_key = format!("PLUGIN_{}", canonical_secret_name(sk));
                    match sv {
                        EnvValue::SecretRef(sec) => {
                            let canon = canonical_secret_name(sec);
                            lines.push(format!("export {}=\"${{{}}}\"", env_key, canon));
                        }
                        EnvValue::Literal(val) | EnvValue::Expression(val) => {
                            let tr = translate_inline_expressions(val, source, Platform::GitlabCi);
                            lines.push(format!("export {}={}", env_key, shell_single_quote(&tr.value)));
                        }
                    }
                }
                lines.push(format!(
                    "echo \"Manual adaptation required for Woodpecker plugin {}\"",
                    image
                ));
            }
            StepKind::Run { commands, .. } => {
                let wd = step.working_directory.as_deref();
                for cmd in commands {
                    let tr = translate_shell_command(cmd, source, Platform::GitlabCi);
                    if tr.partial {
                        if let Some(r) = tr.reason {
                            diags.push(make_expr_diagnostic(
                                &r,
                                format!("{}.run", step_path),
                                step.source_line,
                            ));
                        }
                    }
                    if let Some(dir) = wd {
                        lines.push(format!("(cd {} && {})", shell_single_quote(dir), tr.value));
                    } else {
                        lines.push(tr.value);
                    }
                }
            }
        }
    }
    if lines.is_empty() {
        lines.push("echo \"No runnable commands translated\"".to_string());
    }
    lines
}

fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

pub fn export(ir: &PipelineIr, options: &ConvertOptions) -> ExportOutput {
    let mut out = String::new();
    let mut diags = Vec::new();
    let source = ir.source_platform;

    if options.annotate_yaml {
        out.push_str(&format!(
            "# Converted by ZeroLog Pipeline Converter ({} -> GitLab CI/CD)\n",
            source.display_name()
        ));
        out.push_str("# Local-only conversion; review diagnostics before enabling in production.\n");
    }

    let (stages, job_stages) = compute_job_stages(ir);

    out.push_str("stages:\n");
    for st in &stages {
        out.push_str(&format!("  - {}\n", yaml_quote(st)));
    }
    out.push('\n');

    emit_workflow_rules(&mut out, ir);

    // Default image
    let def_image = ir
        .default_image
        .as_deref()
        .unwrap_or_else(|| options.resolved_image());
    out.push_str("default:\n");
    out.push_str(&format!("  image: {}\n\n", yaml_quote(def_image)));

    // Top-level variables
    if !ir.env.is_empty() {
        emit_gitlab_variables(&mut out, 0, &ir.env, source, options, &mut diags, "env", Some(1));
        out.push('\n');
    }

    let valid_job_ids: HashSet<&str> = ir.jobs.iter().map(|j| j.id.as_str()).collect();
    let stage_index: HashMap<&str, usize> = stages
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();

    for job in &ir.jobs {
        out.push_str(&format!("{}:\n", yaml_key(&job.id)));

        let stage_name = job_stages
            .get(&job.id)
            .map(|s| s.as_str())
            .unwrap_or("test");
        out.push_str(&format!("  stage: {}\n", yaml_quote(stage_name)));

        if let Some(ref img) = job.container_image {
            let adapted = translate_inline_expressions(img, source, Platform::GitlabCi).value;
            out.push_str(&format!("  image: {}\n", yaml_quote(&adapted)));
        }

        // Services
        if !job.services.is_empty() {
            out.push_str("  services:\n");
            for svc in &job.services {
                if svc.env.is_empty() && svc.command.is_empty() {
                    out.push_str(&format!("    - name: {}\n", yaml_quote(&svc.image)));
                    out.push_str(&format!("      alias: {}\n", yaml_quote(&svc.name)));
                } else {
                    out.push_str(&format!("    - name: {}\n", yaml_quote(&svc.image)));
                    out.push_str(&format!("      alias: {}\n", yaml_quote(&svc.name)));
                    if !svc.command.is_empty() {
                        out.push_str("      command:\n");
                        for c in &svc.command {
                            out.push_str(&format!("        - {}\n", yaml_quote(c)));
                        }
                    }
                    emit_gitlab_variables(
                        &mut out,
                        6,
                        &svc.env,
                        source,
                        options,
                        &mut diags,
                        &format!("jobs.{}.services.{}.env", job.id, svc.name),
                        job.source_line,
                    );
                }
            }
        }

        // Needs (only valid upstream jobs in earlier stages to stay valid in GitLab CI)
        let my_stage_idx = stage_index.get(stage_name).copied().unwrap_or(0);
        let clean_needs: Vec<&String> = job
            .needs
            .iter()
            .filter(|d| {
                if d.as_str() == job.id.as_str() || !valid_job_ids.contains(d.as_str()) {
                    return false;
                }
                let dep_stage = job_stages.get(d.as_str()).map(|s| s.as_str()).unwrap_or("");
                let dep_idx = stage_index.get(dep_stage).copied().unwrap_or(0);
                dep_idx <= my_stage_idx
            })
            .collect();
        if !clean_needs.is_empty() {
            out.push_str("  needs:\n");
            for dep in clean_needs {
                out.push_str(&format!("    - {}\n", yaml_quote(dep)));
            }
        }

        // Runner tags (skip standard GHA labels like ubuntu-latest)
        let custom_tags: Vec<&String> = job
            .runs_on
            .iter()
            .filter(|t| {
                let l = t.to_ascii_lowercase();
                !l.starts_with("ubuntu-")
                    && !l.starts_with("macos-")
                    && !l.starts_with("windows-")
                    && l != "self-hosted"
            })
            .collect();
        if !custom_tags.is_empty() {
            out.push_str("  tags:\n");
            for t in custom_tags {
                out.push_str(&format!("    - {}\n", yaml_quote(t)));
            }
        }

        // Combine job env + step-level env
        let mut combined_env = job.env.clone();
        for step in &job.steps {
            for (ek, ev) in &step.env {
                combined_env.entry(ek.clone()).or_insert_with(|| ev.clone());
            }
        }
        emit_gitlab_variables(
            &mut out,
            2,
            &combined_env,
            source,
            options,
            &mut diags,
            &format!("jobs.{}.env", job.id),
            job.source_line,
        );

        // Cache
        if let Some(cache) = job.caches.first() {
            let key = translate_inline_expressions(&cache.key, source, Platform::GitlabCi).value;
            let clean_key = if key.trim().is_empty() {
                format!("{}-cache", job.id)
            } else {
                key
            };
            out.push_str("  cache:\n");
            out.push_str(&format!("    key: {}\n", yaml_quote(&clean_key)));
            if !cache.paths.is_empty() {
                out.push_str("    paths:\n");
                for p in &cache.paths {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
            if let Some(ref pol) = cache.policy {
                if matches!(pol.as_str(), "pull" | "push" | "pull-push") {
                    out.push_str(&format!("    policy: {}\n", pol));
                }
            }
        }

        // Artifacts
        if let Some(art) = job.artifacts_upload.first() {
            let art_name =
                translate_inline_expressions(&art.name, source, Platform::GitlabCi).value;
            out.push_str("  artifacts:\n");
            out.push_str(&format!("    name: {}\n", yaml_quote(&art_name)));
            if !art.paths.is_empty() {
                out.push_str("    paths:\n");
                for p in &art.paths {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
            if let Some(ref exp) = art.expire_in {
                out.push_str(&format!("    expire_in: {}\n", yaml_quote(exp)));
            } else if let Some(days) = art.retention_days {
                out.push_str(&format!("    expire_in: \"{} days\"\n", days));
            }
            if !art.reports.is_empty() {
                out.push_str("    reports:\n");
                for (rk, rpaths) in &art.reports {
                    if rpaths.len() == 1 {
                        out.push_str(&format!("      {}: {}\n", yaml_key(rk), yaml_quote(&rpaths[0])));
                    } else {
                        out.push_str(&format!("      {}:\n", yaml_key(rk)));
                        for rp in rpaths {
                            out.push_str(&format!("        - {}\n", yaml_quote(rp)));
                        }
                    }
                }
            }
        }

        // Parallel matrix
        if let Some(ref m) = job.matrix {
            if !m.dimensions.is_empty() {
                out.push_str("  parallel:\n");
                out.push_str("    matrix:\n");
                let mut first = true;
                for (dk, dvals) in &m.dimensions {
                    let upper = dk.to_ascii_uppercase().replace('-', "_");
                    if first {
                        out.push_str(&format!("      - {}:\n", yaml_key(&upper)));
                        first = false;
                    } else {
                        out.push_str(&format!("        {}:\n", yaml_key(&upper)));
                    }
                    for v in dvals {
                        out.push_str(&format!("          - {}\n", yaml_quote(v)));
                    }
                }
            }
        }

        // Environment
        if let Some(ref env_cfg) = job.environment {
            if options.annotate_yaml {
                out.push_str(&format!(
                    "  # SECURITY: Protect environment '{}' in GitLab Settings > CI/CD > Protected Environments.\n",
                    env_cfg.name
                ));
            }
            out.push_str("  environment:\n");
            out.push_str(&format!("    name: {}\n", yaml_quote(&env_cfg.name)));
            if let Some(ref url) = env_cfg.url {
                out.push_str(&format!("    url: {}\n", yaml_quote(url)));
            }
        }

        // Rules / manual approval (never emit both rules and top-level when!)
        let translated_cond = job.condition.as_deref().and_then(|c| {
            let (mapped, partial, reason) = translate_condition(c, source, Platform::GitlabCi);
            if partial {
                if let Some(r) = reason {
                    diags.push(make_expr_diagnostic(
                        &r,
                        format!("jobs.{}.if", job.id),
                        job.source_line,
                    ));
                }
            }
            mapped
        });

        if let Some(cond_str) = translated_cond {
            out.push_str("  rules:\n");
            out.push_str(&format!("    - if: {}\n", yaml_quote(&cond_str)));
            if job.manual_approval {
                out.push_str("      when: manual\n");
            }
        } else if job.manual_approval {
            out.push_str("  when: manual\n");
        }

        // Concurrency -> resource_group + interruptible
        let conc = job.concurrency.as_ref().or(ir.concurrency.as_ref());
        if let Some(c) = conc {
            let rg = translate_inline_expressions(&c.group, source, Platform::GitlabCi).value;
            out.push_str(&format!("  resource_group: {}\n", yaml_quote(&rg)));
            if c.cancel_in_progress {
                out.push_str("  interruptible: true\n");
            }
        }

        if job.continue_on_error {
            out.push_str("  allow_failure: true\n");
        }
        if let Some(t) = job.timeout_minutes {
            out.push_str(&format!("  timeout: \"{}m\"\n", t));
        }

        // Script
        let scripts = format_job_scripts(job, source, &mut diags);
        out.push_str("  script:\n");
        for cmd in scripts {
            out.push_str(&format!("    - {}\n", yaml_quote(&cmd)));
        }

        out.push('\n');
    }

    ExportOutput {
        yaml: out,
        diagnostics: diags,
    }
}
