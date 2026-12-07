use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

use crate::exporters::{yaml_key, yaml_quote, ExportOutput};
use crate::expressions::{
    make_expr_diagnostic, translate_inline_expressions, translate_shell_command,
};
use crate::ir::{
    EnvValue, Job, MatrixStrategy, Permissions, PipelineIr, Service, StepKind, Trigger,
};
use crate::model::{ConvertOptions, Diagnostic, FeatureStatus, Platform, Severity};
use crate::secrets::canonical_secret_name;

const MAX_MATRIX_EXPANSION: usize = 16;

fn sanitize_bb_slug(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' {
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push('-');
        }
    }
    let clean = out.trim_matches('-').to_string();
    if clean.is_empty() {
        "item".to_string()
    } else {
        clean
    }
}

fn is_builtin_bb_cache(slug: &str) -> bool {
    matches!(
        slug,
        "node"
            | "pip"
            | "maven"
            | "gradle"
            | "bundler"
            | "composer"
            | "dotnetcore"
            | "sbt"
            | "ivy2"
            | "docker"
    )
}

fn has_oidc_permission(perms: Option<&Permissions>) -> bool {
    match perms {
        Some(Permissions::Scopes(map)) => map
            .iter()
            .any(|(k, v)| k.eq_ignore_ascii_case("id-token") && !v.eq_ignore_ascii_case("none")),
        _ => false,
    }
}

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

    if !strategy.exclude.is_empty() {
        combos.retain(|combo| {
            !strategy.exclude.iter().any(|ex| {
                ex.iter()
                    .all(|(ek, ev)| combo.get(ek).map(|v| v == ev).unwrap_or(false))
            })
        });
    }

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
            format!("$({})", k),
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

fn format_bb_env_val(
    val: &EnvValue,
    combo: &IndexMap<String, String>,
    source: Platform,
    diags: &mut Vec<Diagnostic>,
    path: &str,
    line: Option<usize>,
) -> String {
    match val {
        EnvValue::SecretRef(sec) => format!("${}", canonical_secret_name(sec)),
        EnvValue::Expression(expr) | EnvValue::Literal(expr) => {
            let sub = substitute_matrix_vars(expr, combo);
            let tr = translate_inline_expressions(&sub, source, Platform::BitbucketPipelines);
            if tr.partial {
                if let Some(reason) = tr.reason {
                    diags.push(make_expr_diagnostic(&reason, path.to_string(), line));
                }
            }
            tr.value
        }
    }
}

fn collect_definitions(
    ir: &PipelineIr,
) -> (
    IndexMap<String, Service>,
    IndexMap<String, String>,
    HashMap<usize, Vec<String>>,
) {
    let mut services: IndexMap<String, Service> = IndexMap::new();
    for svc in &ir.default_services {
        let slug = sanitize_bb_slug(&svc.name);
        services.entry(slug).or_insert_with(|| svc.clone());
    }
    for job in &ir.jobs {
        for svc in &job.services {
            let slug = sanitize_bb_slug(&svc.name);
            services.entry(slug).or_insert_with(|| svc.clone());
        }
    }

    // Collect custom caches and map each job index to its cache slugs.
    let mut custom_caches: IndexMap<String, String> = IndexMap::new();
    let mut path_to_slug: HashMap<String, String> = HashMap::new();
    let mut job_cache_slugs: HashMap<usize, Vec<String>> = HashMap::new();

    let mut register_cache = |raw_key: &str, paths: &[String]| -> Option<String> {
        let path = paths.first()?.trim().to_string();
        if path.is_empty() {
            return None;
        }
        if let Some(existing) = path_to_slug.get(&path) {
            return Some(existing.clone());
        }
        let lower_key = raw_key.to_ascii_lowercase();
        let candidate = if lower_key.contains("npm") || path.contains("node_modules") {
            "node".to_string()
        } else if lower_key.contains("pip") || path.contains("pip") {
            "pip".to_string()
        } else if lower_key.contains("maven") || path.contains(".m2") {
            "maven".to_string()
        } else if lower_key.contains("gradle") {
            "gradle".to_string()
        } else if lower_key.contains("cargo") || path.contains("target") {
            "cargo".to_string()
        } else {
            let base = sanitize_bb_slug(
                path.trim_start_matches(['.', '/', '~'])
                    .split('/')
                    .next_back()
                    .unwrap_or("cache"),
            );
            if base.is_empty() {
                format!("cache-{}", custom_caches.len() + 1)
            } else {
                base
            }
        };

        let mut slug = candidate;
        if !is_builtin_bb_cache(&slug) {
            let mut n = 2usize;
            while custom_caches.contains_key(&slug) && custom_caches.get(&slug) != Some(&path) {
                slug = format!("{}-{}", slug, n);
                n += 1;
            }
            custom_caches.insert(slug.clone(), path.clone());
        }
        path_to_slug.insert(path, slug.clone());
        Some(slug)
    };

    let mut default_cache_slug: Option<String> = None;
    if let Some(ref dc) = ir.default_cache {
        default_cache_slug = register_cache(&dc.key, &dc.paths);
    }

    for (j_idx, job) in ir.jobs.iter().enumerate() {
        let mut slugs: Vec<String> = Vec::new();
        if let Some(ref s) = default_cache_slug {
            slugs.push(s.clone());
        }
        for c in &job.caches {
            if let Some(s) = register_cache(&c.key, &c.paths) {
                if !slugs.contains(&s) {
                    slugs.push(s);
                }
            }
        }
        for st in &job.steps {
            if let StepKind::Cache(c) = &st.kind {
                if let Some(s) = register_cache(&c.key, &c.paths) {
                    if !slugs.contains(&s) {
                        slugs.push(s);
                    }
                }
            }
        }
        if !slugs.is_empty() {
            job_cache_slugs.insert(j_idx, slugs);
        }
    }

    (services, custom_caches, job_cache_slugs)
}

/// Partition `ir.jobs` into topological waves so independent jobs can run inside `- parallel:`.
fn compute_job_waves(ir: &PipelineIr) -> Vec<Vec<usize>> {
    let n = ir.jobs.len();
    if n == 0 {
        return Vec::new();
    }

    let mut id_to_idx: HashMap<&str, usize> = HashMap::new();
    for (i, j) in ir.jobs.iter().enumerate() {
        id_to_idx.insert(j.id.as_str(), i);
        id_to_idx.insert(j.original_id.as_str(), i);
    }

    // Build effective dependency index sets, combining explicit `needs` and stage order.
    let stage_rank: HashMap<&str, usize> = ir
        .stages
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();

    let mut deps: Vec<HashSet<usize>> = vec![HashSet::new(); n];
    for (i, j) in ir.jobs.iter().enumerate() {
        for need in &j.needs {
            if let Some(&dep_idx) = id_to_idx.get(need.as_str()) {
                if dep_idx != i {
                    deps[i].insert(dep_idx);
                }
            }
        }
        // If no explicit needs, respect stage ordering when stages are defined.
        if deps[i].is_empty() {
            if let Some(ref st) = j.stage {
                if let Some(&my_rank) = stage_rank.get(st.as_str()) {
                    if my_rank > 0 {
                        for (other_idx, other_job) in ir.jobs.iter().enumerate() {
                            if let Some(ref ost) = other_job.stage {
                                if stage_rank.get(ost.as_str()).copied() == Some(my_rank - 1) {
                                    deps[i].insert(other_idx);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut completed: HashSet<usize> = HashSet::new();
    let mut waves: Vec<Vec<usize>> = Vec::new();

    while completed.len() < n {
        let mut wave: Vec<usize> = Vec::new();
        for (i, dep_set) in deps.iter().enumerate() {
            if completed.contains(&i) {
                continue;
            }
            if dep_set.iter().all(|d| completed.contains(d)) {
                wave.push(i);
            }
        }
        if wave.is_empty() {
            // Cycle fallback: emit remaining jobs in original order.
            for i in 0..n {
                if !completed.contains(&i) {
                    wave.push(i);
                }
            }
        }
        for &i in &wave {
            completed.insert(i);
        }
        waves.push(wave);
    }

    waves
}

#[allow(clippy::too_many_arguments)]
fn emit_bb_step(
    out: &mut String,
    indent: usize,
    job: &Job,
    job_idx: usize,
    step_display_name: &str,
    matrix_combo: &IndexMap<String, String>,
    default_image: &str,
    ir: &PipelineIr,
    job_cache_slugs: &HashMap<usize, Vec<String>>,
    diags: &mut Vec<Diagnostic>,
) {
    let pad = " ".repeat(indent);
    out.push_str(&format!("{}- step:\n", pad));
    let kpad = " ".repeat(indent + 4);

    out.push_str(&format!(
        "{}name: {}\n",
        kpad,
        yaml_quote(step_display_name)
    ));

    if let Some(ref img) = job.container_image {
        let sub_img = substitute_matrix_vars(img, matrix_combo);
        if sub_img != default_image {
            out.push_str(&format!("{}image: {}\n", kpad, yaml_quote(&sub_img)));
        }
    }

    if has_oidc_permission(job.permissions.as_ref()) || has_oidc_permission(ir.permissions.as_ref())
    {
        out.push_str(&format!("{}oidc: true\n", kpad));
    }

    if let Some(ref env_cfg) = job.environment {
        out.push_str(&format!(
            "{}deployment: {}\n",
            kpad,
            yaml_quote(&env_cfg.name)
        ));
    }

    if job.manual_approval {
        out.push_str(&format!("{}trigger: manual\n", kpad));
    }

    if let Some(timeout) = job.timeout_minutes {
        let clamped = timeout.clamp(1, 120);
        out.push_str(&format!("{}max-time: {}\n", kpad, clamped));
    }

    if let Some(caches) = job_cache_slugs.get(&job_idx) {
        if !caches.is_empty() {
            out.push_str(&format!("{}caches:\n", kpad));
            for c in caches {
                out.push_str(&format!("{}  - {}\n", kpad, yaml_quote(c)));
            }
        }
    }

    let svc_slugs: Vec<String> = if !job.services.is_empty() {
        job.services
            .iter()
            .map(|s| sanitize_bb_slug(&s.name))
            .collect()
    } else {
        ir.default_services
            .iter()
            .map(|s| sanitize_bb_slug(&s.name))
            .collect()
    };
    if !svc_slugs.is_empty() {
        out.push_str(&format!("{}services:\n", kpad));
        for s in &svc_slugs {
            out.push_str(&format!("{}  - {}\n", kpad, yaml_quote(s)));
        }
    }

    // Build script entries and after-script commands.
    enum ScriptEntry {
        Cmd(String),
        Pipe {
            image: String,
            vars: IndexMap<String, String>,
        },
    }

    let mut script_entries: Vec<ScriptEntry> = Vec::new();
    let mut after_cmds: Vec<String> = Vec::new();

    // Export matrix variables
    for (mk, mv) in matrix_combo {
        let var_name = mk.to_ascii_uppercase().replace('-', "_");
        script_entries.push(ScriptEntry::Cmd(format!(
            "export {}={}",
            var_name,
            yaml_quote(mv)
        )));
    }

    // Export non-secret global & job env vars (and remap renamed secret aliases only)
    let mut merged_env: IndexMap<String, EnvValue> = ir.env.clone();
    for (k, v) in &job.env {
        merged_env.insert(k.clone(), v.clone());
    }
    for (k, v) in &merged_env {
        match v {
            EnvValue::SecretRef(sec) => {
                let canon = canonical_secret_name(sec);
                if k != &canon {
                    script_entries.push(ScriptEntry::Cmd(format!("export {}=\"${}\"", k, canon)));
                }
            }
            EnvValue::Literal(_) | EnvValue::Expression(_) => {
                let rendered = format_bb_env_val(
                    v,
                    matrix_combo,
                    ir.source_platform,
                    diags,
                    &format!("jobs.{}.env.{}", job.id, k),
                    job.source_line,
                );
                script_entries.push(ScriptEntry::Cmd(format!(
                    "export {}={}",
                    k,
                    yaml_quote(&rendered)
                )));
            }
        }
    }

    // Default before_script
    for cmd in &ir.default_before_script {
        let sub = substitute_matrix_vars(cmd, matrix_combo);
        let tr = translate_shell_command(&sub, ir.source_platform, Platform::BitbucketPipelines);
        script_entries.push(ScriptEntry::Cmd(tr.value));
    }

    // Collect artifacts across job & steps
    let mut artifact_paths: Vec<String> = Vec::new();
    for art in &job.artifacts_upload {
        for p in &art.paths {
            let sub = substitute_matrix_vars(p, matrix_combo);
            if !artifact_paths.contains(&sub) {
                artifact_paths.push(sub);
            }
        }
    }

    for (s_idx, step) in job.steps.iter().enumerate() {
        let is_always_after = step
            .condition
            .as_deref()
            .map(|c| c.trim().eq_ignore_ascii_case("always()"))
            .unwrap_or(false)
            && step
                .name
                .as_deref()
                .map(|n| n.to_ascii_lowercase().contains("after"))
                .unwrap_or(false);

        match &step.kind {
            StepKind::Checkout { .. }
            | StepKind::Cache(_)
            | StepKind::ArtifactDownload(_) => {
                // Handled automatically by Bitbucket Pipelines clone / caches / artifact sharing.
            }
            StepKind::ArtifactUpload(art) => {
                for p in &art.paths {
                    let sub = substitute_matrix_vars(p, matrix_combo);
                    if !artifact_paths.contains(&sub) {
                        artifact_paths.push(sub);
                    }
                }
            }
            StepKind::Run { commands, .. } => {
                // Emit step-specific env exports
                if !is_always_after {
                    for (ek, ev) in &step.env {
                        match ev {
                            EnvValue::SecretRef(sec) => {
                                let canon = canonical_secret_name(sec);
                                if ek != &canon {
                                    script_entries.push(ScriptEntry::Cmd(format!(
                                        "export {}=\"${}\"",
                                        ek, canon
                                    )));
                                }
                            }
                            EnvValue::Literal(_) | EnvValue::Expression(_) => {
                                let rendered = format_bb_env_val(
                                    ev,
                                    matrix_combo,
                                    ir.source_platform,
                                    diags,
                                    &format!("jobs.{}.steps[{}].env.{}", job.id, s_idx, ek),
                                    step.source_line,
                                );
                                script_entries.push(ScriptEntry::Cmd(format!(
                                    "export {}={}",
                                    ek,
                                    yaml_quote(&rendered)
                                )));
                            }
                        }
                    }
                }

                for cmd in commands {
                    for line in cmd.lines() {
                        let trimmed = line.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let sub = substitute_matrix_vars(trimmed, matrix_combo);
                        let tr = translate_shell_command(
                            &sub,
                            ir.source_platform,
                            Platform::BitbucketPipelines,
                        );
                        if tr.partial {
                            if let Some(reason) = tr.reason {
                                diags.push(make_expr_diagnostic(
                                    &reason,
                                    format!("jobs.{}.steps[{}].run", job.id, s_idx),
                                    step.source_line,
                                ));
                            }
                        }
                        let final_cmd = if let Some(ref wd) = step.working_directory {
                            format!("(cd {} && {})", wd, tr.value)
                        } else {
                            tr.value
                        };
                        if is_always_after {
                            after_cmds.push(final_cmd);
                        } else {
                            script_entries.push(ScriptEntry::Cmd(final_cmd));
                        }
                    }
                }
            }
            StepKind::Action { reference, .. } => {
                script_entries.push(ScriptEntry::Cmd(format!(
                    "echo \"TODO: replace {} action '{}' with a Bitbucket Pipe or shell command\"",
                    ir.source_platform.display_name(),
                    reference
                )));
            }
            StepKind::Plugin { image, settings } => {
                if image.starts_with("atlassian/") {
                    let mut vars = IndexMap::new();
                    for (k, v) in settings {
                        let rendered = format_bb_env_val(
                            v,
                            matrix_combo,
                            ir.source_platform,
                            diags,
                            &format!("jobs.{}.steps[{}].settings.{}", job.id, s_idx, k),
                            step.source_line,
                        );
                        vars.insert(k.clone(), rendered);
                    }
                    script_entries.push(ScriptEntry::Pipe {
                        image: image.clone(),
                        vars,
                    });
                } else {
                    script_entries.push(ScriptEntry::Cmd(format!(
                        "echo \"TODO: replace plugin '{}' with a Bitbucket Pipe or shell command\"",
                        image
                    )));
                }
            }
        }
    }

    for cmd in &ir.default_after_script {
        let sub = substitute_matrix_vars(cmd, matrix_combo);
        let tr = translate_shell_command(&sub, ir.source_platform, Platform::BitbucketPipelines);
        after_cmds.push(tr.value);
    }

    if script_entries.is_empty() {
        script_entries.push(ScriptEntry::Cmd("echo \"No shell commands defined\"".to_string()));
    }

    out.push_str(&format!("{}script:\n", kpad));
    for entry in &script_entries {
        match entry {
            ScriptEntry::Cmd(cmd) => {
                out.push_str(&format!("{}  - {}\n", kpad, yaml_quote(cmd)));
            }
            ScriptEntry::Pipe { image, vars } => {
                out.push_str(&format!("{}  - pipe: {}\n", kpad, yaml_quote(image)));
                if !vars.is_empty() {
                    out.push_str(&format!("{}    variables:\n", kpad));
                    for (k, v) in vars {
                        out.push_str(&format!(
                            "{}      {}: {}\n",
                            kpad,
                            yaml_key(k),
                            yaml_quote(v)
                        ));
                    }
                }
            }
        }
    }

    if !after_cmds.is_empty() {
        out.push_str(&format!("{}after-script:\n", kpad));
        for cmd in &after_cmds {
            out.push_str(&format!("{}  - {}\n", kpad, yaml_quote(cmd)));
        }
    }

    if !artifact_paths.is_empty() {
        out.push_str(&format!("{}artifacts:\n", kpad));
        for p in &artifact_paths {
            out.push_str(&format!("{}  - {}\n", kpad, yaml_quote(p)));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_waves(
    out: &mut String,
    indent: usize,
    waves: &[Vec<usize>],
    include_deployments: bool,
    default_image: &str,
    ir: &PipelineIr,
    job_cache_slugs: &HashMap<usize, Vec<String>>,
    matrix_diag_emitted: &mut HashSet<usize>,
    diags: &mut Vec<Diagnostic>,
) {
    let pad = " ".repeat(indent);
    let empty_combo: IndexMap<String, String> = IndexMap::new();

    for wave in waves {
        let mut regular_jobs: Vec<usize> = Vec::new();
        let mut deploy_jobs: Vec<usize> = Vec::new();

        for &j_idx in wave {
            let job = &ir.jobs[j_idx];
            if job.manual_approval || job.environment.is_some() {
                if include_deployments {
                    deploy_jobs.push(j_idx);
                }
            } else {
                regular_jobs.push(j_idx);
            }
        }

        // Expand any matrix jobs in `regular_jobs` into concrete (job_idx, label, combo) items.
        let mut expanded_regular: Vec<(usize, String, IndexMap<String, String>)> = Vec::new();
        for &j_idx in &regular_jobs {
            let job = &ir.jobs[j_idx];
            let base_name = job.name.as_deref().unwrap_or(&job.id);
            if let Some(ref matrix) = job.matrix {
                let (combos, truncated) = expand_matrix(matrix);
                if combos.len() > 1 && matrix_diag_emitted.insert(j_idx) {
                    diags.push(Diagnostic {
                        code: "PL-FEAT-MATRIX-PARTIAL".to_string(),
                        severity: Severity::Warning,
                        status: FeatureStatus::Partial,
                        feature: "matrix".to_string(),
                        source_line: job.source_line,
                        source_path: format!("jobs.{}.matrix", job.id),
                        message_en: format!(
                            "Bitbucket Pipelines has no native matrix syntax; expanded job '{}' into {} explicit parallel steps{}.",
                            job.id,
                            combos.len(),
                            if truncated {
                                format!(" (capped at {})", MAX_MATRIX_EXPANSION)
                            } else {
                                String::new()
                            }
                        ),
                        message_de: format!(
                            "Bitbucket Pipelines besitzt keine native Matrix-Syntax; Job '{}' wurde in {} explizite Parallel-Steps expandiert{}.",
                            job.id,
                            combos.len(),
                            if truncated {
                                format!(" (begrenzt auf {})", MAX_MATRIX_EXPANSION)
                            } else {
                                String::new()
                            }
                        ),
                        manual_step_en: "Review the expanded parallel steps in bitbucket-pipelines.yml and adjust or prune combinations as needed."
                            .to_string(),
                        manual_step_de: "Pruefen Sie die expandierten Parallel-Steps in bitbucket-pipelines.yml und passen Sie die Kombinationen bei Bedarf an."
                            .to_string(),
                    });
                }
                for combo in combos {
                    let suffix = combo
                        .iter()
                        .map(|(k, v)| format!("{}={}", k, v))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let label = if suffix.is_empty() {
                        base_name.to_string()
                    } else {
                        format!("{} ({})", base_name, suffix)
                    };
                    expanded_regular.push((j_idx, label, combo));
                }
            } else {
                expanded_regular.push((j_idx, base_name.to_string(), empty_combo.clone()));
            }
        }

        if expanded_regular.len() > 1 {
            out.push_str(&format!("{}- parallel:\n", pad));
            for (j_idx, label, combo) in &expanded_regular {
                emit_bb_step(
                    out,
                    indent + 4,
                    &ir.jobs[*j_idx],
                    *j_idx,
                    label,
                    combo,
                    default_image,
                    ir,
                    job_cache_slugs,
                    diags,
                );
            }
        } else if let Some((j_idx, label, combo)) = expanded_regular.first() {
            emit_bb_step(
                out,
                indent,
                &ir.jobs[*j_idx],
                *j_idx,
                label,
                combo,
                default_image,
                ir,
                job_cache_slugs,
                diags,
            );
        }

        // Bitbucket requires deployment steps outside `- parallel:` blocks.
        for j_idx in deploy_jobs {
            let job = &ir.jobs[j_idx];
            let label = job.name.as_deref().unwrap_or(&job.id);
            emit_bb_step(
                out,
                indent,
                job,
                j_idx,
                label,
                &empty_combo,
                default_image,
                ir,
                job_cache_slugs,
                diags,
            );
        }
    }
}

pub fn export(ir: &PipelineIr, options: &ConvertOptions) -> ExportOutput {
    let mut out = String::new();
    let mut diags: Vec<Diagnostic> = Vec::new();

    out.push_str(&format!(
        "# Converted from {} to Bitbucket Pipelines by ZeroLog Pipeline Converter\n",
        ir.source_platform.display_name()
    ));

    let default_image = ir
        .default_image
        .clone()
        .unwrap_or_else(|| options.resolved_image().to_string());
    out.push_str(&format!("image: {}\n\n", yaml_quote(&default_image)));

    let (services, custom_caches, job_cache_slugs) = collect_definitions(ir);
    let empty_combo: IndexMap<String, String> = IndexMap::new();

    if !services.is_empty() || !custom_caches.is_empty() {
        out.push_str("definitions:\n");
        if !services.is_empty() {
            out.push_str("  services:\n");
            for (slug, svc) in &services {
                out.push_str(&format!("    {}:\n", yaml_key(slug)));
                if slug == "docker" && svc.image == "docker:dind" {
                    out.push_str("      memory: 2048\n");
                } else {
                    out.push_str(&format!("      image: {}\n", yaml_quote(&svc.image)));
                    if !svc.env.is_empty() {
                        out.push_str("      variables:\n");
                        for (k, v) in &svc.env {
                            let rendered = format_bb_env_val(
                                v,
                                &empty_combo,
                                ir.source_platform,
                                &mut diags,
                                &format!("services.{}.env.{}", svc.name, k),
                                None,
                            );
                            out.push_str(&format!(
                                "        {}: {}\n",
                                yaml_key(k),
                                yaml_quote(&rendered)
                            ));
                        }
                    }
                }
            }
        }
        if !custom_caches.is_empty() {
            out.push_str("  caches:\n");
            for (slug, path) in &custom_caches {
                out.push_str(&format!("    {}: {}\n", yaml_key(slug), yaml_quote(path)));
            }
        }
        out.push('\n');
    }

    if !ir.secrets_referenced.is_empty() {
        let names: Vec<String> = ir
            .secrets_referenced
            .iter()
            .map(|s| canonical_secret_name(s))
            .collect();
        out.push_str(&format!(
            "# Required Bitbucket Repository or Deployment Variables (secured): {}\n",
            names.join(", ")
        ));
    }

    out.push_str("pipelines:\n");

    if ir.jobs.is_empty() {
        out.push_str("  default:\n");
        out.push_str("    - step:\n");
        out.push_str("        name: \"Placeholder\"\n");
        out.push_str("        script:\n");
        out.push_str("          - \"echo 'No jobs parsed from source pipeline'\"\n");
        return ExportOutput {
            yaml: out,
            diagnostics: diags,
        };
    }

    let waves = compute_job_waves(ir);
    let mut matrix_diag_emitted: HashSet<usize> = HashSet::new();

    // Determine Bitbucket pipeline trigger sections from ir.triggers.
    let mut push_branches: Vec<String> = Vec::new();
    let mut pr_seen = false;
    let mut tag_patterns: Vec<String> = Vec::new();

    for trig in &ir.triggers {
        match trig {
            Trigger::Push { branches, tags, .. } => {
                for b in branches {
                    if !push_branches.contains(b) {
                        push_branches.push(b.clone());
                    }
                }
                for t in tags {
                    if !tag_patterns.contains(t) {
                        tag_patterns.push(t.clone());
                    }
                }
            }
            Trigger::PullRequest { .. } => {
                pr_seen = true;
            }
            Trigger::Tag { tags } => {
                if tags.is_empty() {
                    if !tag_patterns.contains(&"*".to_string()) {
                        tag_patterns.push("*".to_string());
                    }
                } else {
                    for t in tags {
                        if !tag_patterns.contains(t) {
                            tag_patterns.push(t.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let has_non_deploy_jobs = ir
        .jobs
        .iter()
        .any(|j| !j.manual_approval && j.environment.is_none());

    if push_branches.len() == 1 {
        out.push_str("  branches:\n");
        out.push_str(&format!("    {}:\n", yaml_key(&push_branches[0])));
        emit_waves(
            &mut out,
            6,
            &waves,
            true,
            &default_image,
            ir,
            &job_cache_slugs,
            &mut matrix_diag_emitted,
            &mut diags,
        );
        if pr_seen && has_non_deploy_jobs {
            out.push_str("  pull-requests:\n");
            out.push_str("    \"**\":\n");
            emit_waves(
                &mut out,
                6,
                &waves,
                false,
                &default_image,
                ir,
                &job_cache_slugs,
                &mut matrix_diag_emitted,
                &mut diags,
            );
        }
    } else {
        out.push_str("  default:\n");
        emit_waves(
            &mut out,
            4,
            &waves,
            true,
            &default_image,
            ir,
            &job_cache_slugs,
            &mut matrix_diag_emitted,
            &mut diags,
        );
        if pr_seen && has_non_deploy_jobs {
            out.push_str("  pull-requests:\n");
            out.push_str("    \"**\":\n");
            emit_waves(
                &mut out,
                6,
                &waves,
                false,
                &default_image,
                ir,
                &job_cache_slugs,
                &mut matrix_diag_emitted,
                &mut diags,
            );
        }
    }

    if !tag_patterns.is_empty() && push_branches.is_empty() && !pr_seen {
        out.push_str("  tags:\n");
        out.push_str(&format!("    {}:\n", yaml_key(&tag_patterns[0])));
        emit_waves(
            &mut out,
            6,
            &waves,
            true,
            &default_image,
            ir,
            &job_cache_slugs,
            &mut matrix_diag_emitted,
            &mut diags,
        );
    }

    ExportOutput {
        yaml: out,
        diagnostics: diags,
    }
}
