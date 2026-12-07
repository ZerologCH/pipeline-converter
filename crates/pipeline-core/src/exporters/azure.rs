use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

use crate::exporters::{yaml_key, yaml_quote, ExportOutput};
use crate::expressions::{
    make_expr_diagnostic, translate_condition, translate_inline_expressions,
    translate_shell_command,
};
use crate::ir::{
    ArtifactConfig, ArtifactDownload, CacheConfig, EnvValue, Job, MatrixStrategy, PipelineIr,
    Service, Step, StepKind, Trigger,
};
use crate::model::{ConvertOptions, Diagnostic, FeatureStatus, Platform, Severity};
use crate::secrets::canonical_secret_name;

const MAX_MATRIX_LEGS: usize = 16;

/// Sanitize an identifier for Azure Pipelines stage, job, or matrix leg IDs (`[A-Za-z_][A-Za-z0-9_]*`).
fn sanitize_ado_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let clean = out.trim_matches('_').to_string();
    if clean.is_empty() {
        return "job".to_string();
    }
    let first = clean.chars().next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_') {
        format!("job_{}", clean)
    } else {
        clean
    }
}

fn allocate_unique_id(base: &str, used: &mut HashSet<String>) -> String {
    let clean = sanitize_ado_id(base);
    if used.insert(clean.clone()) {
        return clean;
    }
    let mut counter = 2usize;
    loop {
        let candidate = format!("{}_{}", clean, counter);
        if used.insert(candidate.clone()) {
            return candidate;
        }
        counter += 1;
    }
}

fn map_runner_to_vm_image(runs_on: &[String], default_runner: &str) -> String {
    let candidate = runs_on
        .first()
        .map(|s| s.as_str())
        .unwrap_or(default_runner);
    let lower = candidate.trim().to_ascii_lowercase();
    if lower.contains("macos") || lower.contains("darwin") || lower.contains("osx") {
        if lower.starts_with("macos-") {
            candidate.trim().to_string()
        } else {
            "macOS-latest".to_string()
        }
    } else if lower.contains("windows") || lower.contains("win") {
        if lower.starts_with("windows-") {
            candidate.trim().to_string()
        } else {
            "windows-latest".to_string()
        }
    } else if lower.starts_with("ubuntu-") {
        candidate.trim().to_string()
    } else {
        "ubuntu-latest".to_string()
    }
}

fn collect_unique_services(ir: &PipelineIr) -> Vec<(String, Service)> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for svc in &ir.default_services {
        let alias = sanitize_ado_id(&svc.name);
        if seen.insert(alias.clone()) {
            out.push((alias, svc.clone()));
        }
    }
    for job in &ir.jobs {
        for svc in &job.services {
            let alias = sanitize_ado_id(&svc.name);
            if seen.insert(alias.clone()) {
                out.push((alias, svc.clone()));
            }
        }
    }
    out
}

fn format_ado_env_value(
    val: &EnvValue,
    source: Platform,
    diags: &mut Vec<Diagnostic>,
    path: &str,
    line: Option<usize>,
) -> String {
    match val {
        EnvValue::SecretRef(sec) => format!("$({})", canonical_secret_name(sec)),
        EnvValue::Expression(expr) => {
            let tr = translate_inline_expressions(expr, source, Platform::AzurePipelines);
            if tr.partial {
                if let Some(reason) = tr.reason {
                    diags.push(make_expr_diagnostic(&reason, path.to_string(), line));
                }
            }
            tr.value
        }
        EnvValue::Literal(lit) => lit.clone(),
    }
}

fn expand_matrix_legs(strategy: &MatrixStrategy) -> (Vec<IndexMap<String, String>>, bool) {
    let mut combos: Vec<IndexMap<String, String>> = vec![IndexMap::new()];
    let mut truncated = false;

    for (dim_key, values) in &strategy.dimensions {
        if values.is_empty() {
            continue;
        }
        let mut next = Vec::new();
        for base in &combos {
            for val in values {
                if next.len() >= MAX_MATRIX_LEGS {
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
        if combos.len() >= MAX_MATRIX_LEGS {
            truncated = true;
            break;
        }
        combos.push(inc.clone());
    }

    combos.retain(|c| !c.is_empty());
    (combos, truncated)
}

fn emit_triggers(out: &mut String, ir: &PipelineIr) {
    let mut push_seen = false;
    let mut push_branches: Vec<String> = Vec::new();
    let mut push_branches_ignore: Vec<String> = Vec::new();
    let mut push_paths: Vec<String> = Vec::new();
    let mut push_paths_ignore: Vec<String> = Vec::new();
    let mut push_tags: Vec<String> = Vec::new();

    let mut pr_seen = false;
    let mut pr_branches: Vec<String> = Vec::new();
    let mut pr_paths: Vec<String> = Vec::new();

    let mut crons: Vec<String> = Vec::new();
    let mut manual_inputs: IndexMap<String, (Option<String>, Option<String>)> = IndexMap::new();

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
                paths,
                paths_ignore,
            } => {
                push_seen = true;
                for b in branches {
                    push_unique(&mut push_branches, b);
                }
                for b in branches_ignore {
                    push_unique(&mut push_branches_ignore, b);
                }
                for t in tags {
                    push_unique(&mut push_tags, t);
                }
                for p in paths {
                    push_unique(&mut push_paths, p);
                }
                for p in paths_ignore {
                    push_unique(&mut push_paths_ignore, p);
                }
            }
            Trigger::Tag { tags } => {
                push_seen = true;
                if tags.is_empty() {
                    push_unique(&mut push_tags, "*");
                } else {
                    for t in tags {
                        push_unique(&mut push_tags, t);
                    }
                }
            }
            Trigger::PullRequest {
                branches, paths, ..
            } => {
                pr_seen = true;
                for b in branches {
                    push_unique(&mut pr_branches, b);
                }
                for p in paths {
                    push_unique(&mut pr_paths, p);
                }
            }
            Trigger::Schedule { crons: c_list } => {
                for c in c_list {
                    push_unique(&mut crons, c);
                }
            }
            Trigger::Manual { inputs } => {
                for (name, inp) in inputs {
                    manual_inputs
                        .entry(name.clone())
                        .or_insert((inp.description.clone(), inp.default_value.clone()));
                }
            }
            Trigger::Deployment { .. } | Trigger::WorkflowCall | Trigger::Custom { .. } => {}
        }
    }

    // trigger:
    if !push_seen && !pr_seen && crons.is_empty() {
        out.push_str("trigger:\n  branches:\n    include:\n      - main\n\n");
    } else if !push_seen {
        out.push_str("trigger: none\n\n");
    } else if push_branches.is_empty()
        && push_branches_ignore.is_empty()
        && push_paths.is_empty()
        && push_paths_ignore.is_empty()
        && push_tags.is_empty()
    {
        out.push_str("trigger:\n  branches:\n    include:\n      - \"*\"\n\n");
    } else {
        out.push_str("trigger:\n");
        if !push_branches.is_empty() || !push_branches_ignore.is_empty() {
            out.push_str("  branches:\n");
            if !push_branches.is_empty() {
                out.push_str("    include:\n");
                for b in &push_branches {
                    out.push_str(&format!("      - {}\n", yaml_quote(b)));
                }
            }
            if !push_branches_ignore.is_empty() {
                out.push_str("    exclude:\n");
                for b in &push_branches_ignore {
                    out.push_str(&format!("      - {}\n", yaml_quote(b)));
                }
            }
        }
        if !push_tags.is_empty() {
            out.push_str("  tags:\n");
            out.push_str("    include:\n");
            for t in &push_tags {
                out.push_str(&format!("      - {}\n", yaml_quote(t)));
            }
        }
        if !push_paths.is_empty() || !push_paths_ignore.is_empty() {
            out.push_str("  paths:\n");
            if !push_paths.is_empty() {
                out.push_str("    include:\n");
                for p in &push_paths {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
            if !push_paths_ignore.is_empty() {
                out.push_str("    exclude:\n");
                for p in &push_paths_ignore {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
        }
        out.push('\n');
    }

    // pr:
    if pr_seen {
        if pr_branches.is_empty() && pr_paths.is_empty() {
            out.push_str("pr:\n  branches:\n    include:\n      - \"*\"\n\n");
        } else {
            out.push_str("pr:\n");
            if !pr_branches.is_empty() {
                out.push_str("  branches:\n");
                out.push_str("    include:\n");
                for b in &pr_branches {
                    out.push_str(&format!("      - {}\n", yaml_quote(b)));
                }
            }
            if !pr_paths.is_empty() {
                out.push_str("  paths:\n");
                out.push_str("    include:\n");
                for p in &pr_paths {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
            out.push('\n');
        }
    } else {
        out.push_str("pr: none\n\n");
    }

    // schedules:
    if !crons.is_empty() {
        out.push_str("schedules:\n");
        for (idx, cron) in crons.iter().enumerate() {
            out.push_str(&format!("  - cron: {}\n", yaml_quote(cron)));
            out.push_str(&format!(
                "    displayName: {}\n",
                yaml_quote(&format!("Scheduled run {}", idx + 1))
            ));
            out.push_str("    branches:\n");
            out.push_str("      include:\n");
            out.push_str("        - main\n");
            out.push_str("    always: true\n");
        }
        out.push('\n');
    }

    // parameters: (for manual workflow_dispatch inputs)
    if !manual_inputs.is_empty() {
        out.push_str("parameters:\n");
        for (name, (desc, def)) in &manual_inputs {
            out.push_str(&format!("  - name: {}\n", sanitize_ado_id(name)));
            if let Some(d) = desc {
                out.push_str(&format!("    displayName: {}\n", yaml_quote(d)));
            }
            out.push_str("    type: string\n");
            out.push_str(&format!(
                "    default: {}\n",
                yaml_quote(def.as_deref().unwrap_or(""))
            ));
        }
        out.push('\n');
    }
}

fn emit_cache_step(out: &mut String, indent: usize, cache: &CacheConfig) {
    let pad = " ".repeat(indent);
    let key = if cache.key.trim().is_empty() {
        "cache | \"$(Agent.OS)\"".to_string()
    } else {
        cache.key.clone()
    };
    let path = cache
        .paths
        .first()
        .cloned()
        .unwrap_or_else(|| "$(Pipeline.Workspace)/.cache".to_string());

    out.push_str(&format!("{}- task: Cache@2\n", pad));
    out.push_str(&format!("{}  displayName: \"Restore and save cache\"\n", pad));
    out.push_str(&format!("{}  inputs:\n", pad));
    out.push_str(&format!("{}    key: {}\n", pad, yaml_quote(&key)));
    if !cache.restore_keys.is_empty() {
        out.push_str(&format!("{}    restoreKeys: |\n", pad));
        for rk in &cache.restore_keys {
            out.push_str(&format!("{}      {}\n", pad, rk));
        }
    }
    out.push_str(&format!("{}    path: {}\n", pad, yaml_quote(&path)));
}

fn emit_artifact_upload_step(out: &mut String, indent: usize, art: &ArtifactConfig) {
    let pad = " ".repeat(indent);
    let target_path = art
        .paths
        .first()
        .cloned()
        .unwrap_or_else(|| "$(Build.ArtifactStagingDirectory)".to_string());
    let art_name = if art.name.trim().is_empty() {
        "drop".to_string()
    } else {
        art.name.clone()
    };

    out.push_str(&format!("{}- task: PublishPipelineArtifact@1\n", pad));
    out.push_str(&format!(
        "{}  displayName: {}\n",
        pad,
        yaml_quote(&format!("Publish artifact {}", art_name))
    ));
    out.push_str(&format!("{}  inputs:\n", pad));
    out.push_str(&format!(
        "{}    targetPath: {}\n",
        pad,
        yaml_quote(&target_path)
    ));
    out.push_str(&format!("{}    artifact: {}\n", pad, yaml_quote(&art_name)));
}

fn emit_artifact_download_step(out: &mut String, indent: usize, dl: &ArtifactDownload) {
    let pad = " ".repeat(indent);
    out.push_str(&format!("{}- task: DownloadPipelineArtifact@2\n", pad));
    out.push_str(&format!(
        "{}  displayName: {}\n",
        pad,
        yaml_quote(
            dl.name
                .as_deref()
                .map(|n| format!("Download artifact {}", n))
                .as_deref()
                .unwrap_or("Download pipeline artifacts")
        )
    ));
    out.push_str(&format!("{}  inputs:\n", pad));
    if let Some(ref name) = dl.name {
        out.push_str(&format!("{}    artifact: {}\n", pad, yaml_quote(name)));
    }
    let path = dl
        .path
        .clone()
        .unwrap_or_else(|| "$(Pipeline.Workspace)".to_string());
    out.push_str(&format!("{}    path: {}\n", pad, yaml_quote(&path)));
}

fn reconstruct_azure_task_ref(plugin_image: &str) -> Option<String> {
    let rest = plugin_image.strip_prefix("azure-task/")?;
    if let Some((slug, ver)) = rest.rsplit_once(':') {
        Some(format!("{}@{}", slug, ver))
    } else {
        Some(format!("{}@1", rest))
    }
}

fn collect_step_env_for_ado(
    step: &Step,
    job: &Job,
    ir: &PipelineIr,
    translated_cmds: &[String],
) -> IndexMap<String, EnvValue> {
    let mut merged: IndexMap<String, EnvValue> = IndexMap::new();
    // Explicit secret mappings from pipeline & job env must be passed via step env in Azure DevOps.
    for (k, v) in &ir.env {
        if let EnvValue::SecretRef(sec) = v {
            merged.insert(k.clone(), EnvValue::SecretRef(sec.clone()));
        }
    }
    for (k, v) in &job.env {
        if let EnvValue::SecretRef(sec) = v {
            merged.insert(k.clone(), EnvValue::SecretRef(sec.clone()));
        }
    }
    for (k, v) in &step.env {
        merged.insert(k.clone(), v.clone());
    }
    // Also map any referenced secret that appears in the translated commands.
    for sec in &ir.secrets_referenced {
        let canon = canonical_secret_name(sec);
        let mentioned = translated_cmds.iter().any(|c| {
            c.contains(&canon)
                || c.contains(&format!("${}", canon))
                || c.contains(&format!("${{{}}}", canon))
                || c.contains(&format!("$({})", canon))
        });
        if mentioned && !merged.contains_key(&canon) {
            merged.insert(canon.clone(), EnvValue::SecretRef(canon));
        }
    }
    merged
}

#[allow(clippy::too_many_arguments)]
fn emit_step(
    out: &mut String,
    indent: usize,
    step: &Step,
    step_idx: usize,
    job: &Job,
    ir: &PipelineIr,
    diags: &mut Vec<Diagnostic>,
) {
    let pad = " ".repeat(indent);
    let step_path = format!("jobs.{}.steps[{}]", job.id, step_idx);

    match &step.kind {
        StepKind::Checkout { fetch_depth, .. } => {
            out.push_str(&format!("{}- checkout: self\n", pad));
            out.push_str(&format!("{}  persistCredentials: false\n", pad));
            if let Some(depth) = fetch_depth {
                if depth.trim().parse::<u32>().is_ok() {
                    out.push_str(&format!("{}  fetchDepth: {}\n", pad, depth.trim()));
                }
            }
        }
        StepKind::Cache(c) => emit_cache_step(out, indent, c),
        StepKind::ArtifactUpload(a) => emit_artifact_upload_step(out, indent, a),
        StepKind::ArtifactDownload(d) => emit_artifact_download_step(out, indent, d),
        StepKind::Run { commands, shell } => {
            let mut translated = Vec::new();
            for cmd in commands {
                let tr = translate_shell_command(cmd, ir.source_platform, Platform::AzurePipelines);
                if tr.partial {
                    if let Some(reason) = tr.reason {
                        diags.push(make_expr_diagnostic(
                            &reason,
                            format!("{}.run", step_path),
                            step.source_line,
                        ));
                    }
                }
                translated.push(tr.value);
            }

            let keyword = match shell.as_deref().map(|s| s.to_ascii_lowercase()).as_deref() {
                Some("pwsh") => "pwsh",
                Some("powershell") => "powershell",
                Some("cmd") | Some("batch") => "script",
                _ => "bash",
            };

            let list_prefix = format!("{}- ", pad);
            if translated.is_empty() {
                out.push_str(&format!("{}{}: \"echo noop\"\n", list_prefix, keyword));
            } else if translated.len() == 1 && !translated[0].contains('\n') {
                out.push_str(&format!(
                    "{}{}: {}\n",
                    list_prefix,
                    keyword,
                    yaml_quote(&translated[0])
                ));
            } else {
                out.push_str(&format!("{}{}: |\n", list_prefix, keyword));
                let body_pad = " ".repeat(indent + 4);
                for line in &translated {
                    for sub in line.split('\n') {
                        if sub.trim().is_empty() {
                            out.push('\n');
                        } else {
                            out.push_str(&format!("{}{}\n", body_pad, sub));
                        }
                    }
                }
            }

            if let Some(ref name) = step.name {
                out.push_str(&format!("{}  displayName: {}\n", pad, yaml_quote(name)));
            }
            if let Some(ref wd) = step.working_directory {
                out.push_str(&format!(
                    "{}  workingDirectory: {}\n",
                    pad,
                    yaml_quote(wd)
                ));
            }
            if step.continue_on_error {
                out.push_str(&format!("{}  continueOnError: true\n", pad));
            }
            if let Some(timeout) = step.timeout_minutes {
                out.push_str(&format!("{}  timeoutInMinutes: {}\n", pad, timeout));
            }
            if let Some(ref cond) = step.condition {
                let (mapped, partial, reason) =
                    translate_condition(cond, ir.source_platform, Platform::AzurePipelines);
                if partial {
                    if let Some(r) = reason {
                        diags.push(make_expr_diagnostic(
                            &r,
                            format!("{}.condition", step_path),
                            step.source_line,
                        ));
                    }
                }
                if let Some(c) = mapped {
                    out.push_str(&format!("{}  condition: {}\n", pad, yaml_quote(&c)));
                }
            }

            let env_map = collect_step_env_for_ado(step, job, ir, &translated);
            if !env_map.is_empty() {
                out.push_str(&format!("{}  env:\n", pad));
                for (k, v) in &env_map {
                    let rendered = format_ado_env_value(
                        v,
                        ir.source_platform,
                        diags,
                        &format!("{}.env.{}", step_path, k),
                        step.source_line,
                    );
                    out.push_str(&format!(
                        "{}    {}: {}\n",
                        pad,
                        yaml_key(k),
                        yaml_quote(&rendered)
                    ));
                }
            }
        }
        StepKind::Action {
            reference, with, ..
        } => {
            let label = step
                .name
                .clone()
                .unwrap_or_else(|| format!("Migrate action {}", reference));
            let lines = vec![format!(
                "echo \"TODO: replace {} action '{}' with an Azure Pipelines task or script\"",
                ir.source_platform.display_name(),
                reference
            )];
            out.push_str(&format!("{}- bash: |\n", pad));
            for l in &lines {
                out.push_str(&format!("{}    {}\n", pad, l));
            }
            out.push_str(&format!("{}  displayName: {}\n", pad, yaml_quote(&label)));

            let mut env_map = collect_step_env_for_ado(step, job, ir, &lines);
            for (k, v) in with {
                let env_k = format!("INPUT_{}", sanitize_ado_id(k).to_ascii_uppercase());
                env_map.entry(env_k).or_insert_with(|| v.clone());
            }
            if !env_map.is_empty() {
                out.push_str(&format!("{}  env:\n", pad));
                for (k, v) in &env_map {
                    let rendered = format_ado_env_value(
                        v,
                        ir.source_platform,
                        diags,
                        &format!("{}.with.{}", step_path, k),
                        step.source_line,
                    );
                    out.push_str(&format!(
                        "{}    {}: {}\n",
                        pad,
                        yaml_key(k),
                        yaml_quote(&rendered)
                    ));
                }
            }
        }
        StepKind::Plugin { image, settings } => {
            if let Some(task_ref) = reconstruct_azure_task_ref(image) {
                out.push_str(&format!("{}- task: {}\n", pad, yaml_quote(&task_ref)));
                if let Some(ref name) = step.name {
                    out.push_str(&format!("{}  displayName: {}\n", pad, yaml_quote(name)));
                }
                if !settings.is_empty() {
                    out.push_str(&format!("{}  inputs:\n", pad));
                    for (k, v) in settings {
                        let rendered = format_ado_env_value(
                            v,
                            ir.source_platform,
                            diags,
                            &format!("{}.inputs.{}", step_path, k),
                            step.source_line,
                        );
                        out.push_str(&format!(
                            "{}    {}: {}\n",
                            pad,
                            yaml_key(k),
                            yaml_quote(&rendered)
                        ));
                    }
                }
            } else {
                let label = step
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("Migrate plugin {}", image));
                out.push_str(&format!(
                    "{}- bash: {}\n",
                    pad,
                    yaml_quote(&format!(
                        "echo \"TODO: replace plugin '{}' with an Azure Pipelines task or container step\"",
                        image
                    ))
                ));
                out.push_str(&format!("{}  displayName: {}\n", pad, yaml_quote(&label)));
                if !settings.is_empty() {
                    out.push_str(&format!("{}  env:\n", pad));
                    for (k, v) in settings {
                        let env_k = format!("PLUGIN_{}", sanitize_ado_id(k).to_ascii_uppercase());
                        let rendered = format_ado_env_value(
                            v,
                            ir.source_platform,
                            diags,
                            &format!("{}.settings.{}", step_path, k),
                            step.source_line,
                        );
                        out.push_str(&format!(
                            "{}    {}: {}\n",
                            pad,
                            yaml_key(&env_k),
                            yaml_quote(&rendered)
                        ));
                    }
                }
            }
        }
    }
}

fn emit_job_steps(
    out: &mut String,
    indent: usize,
    job: &Job,
    ir: &PipelineIr,
    diags: &mut Vec<Diagnostic>,
) {
    let pad = " ".repeat(indent);
    out.push_str(&format!("{}steps:\n", pad));
    let item_indent = indent + 2;

    let has_explicit_checkout = job
        .steps
        .iter()
        .any(|s| matches!(s.kind, StepKind::Checkout { .. }));
    if !has_explicit_checkout {
        out.push_str(&format!(
            "{}- checkout: self\n",
            " ".repeat(item_indent)
        ));
        out.push_str(&format!(
            "{}  persistCredentials: false\n",
            " ".repeat(item_indent)
        ));
    }

    if let Some(ref def_cache) = ir.default_cache {
        emit_cache_step(out, item_indent, def_cache);
    }
    for cache in &job.caches {
        emit_cache_step(out, item_indent, cache);
    }

    let step_has_dl = job
        .steps
        .iter()
        .any(|s| matches!(s.kind, StepKind::ArtifactDownload(_)));
    if !step_has_dl {
        for dl in &job.artifacts_download {
            emit_artifact_download_step(out, item_indent, dl);
        }
    }

    if !ir.default_before_script.is_empty() {
        let translated: Vec<String> = ir
            .default_before_script
            .iter()
            .map(|c| translate_shell_command(c, ir.source_platform, Platform::AzurePipelines).value)
            .collect();
        let before_step = Step {
            name: Some("Before script".to_string()),
            ..Step::new(StepKind::Run {
                commands: translated,
                shell: Some("bash".to_string()),
            })
        };
        emit_step(out, item_indent, &before_step, 0, job, ir, diags);
    }

    if job.steps.is_empty() {
        out.push_str(&format!(
            "{}- bash: \"echo 'No steps defined in source job'\"\n",
            " ".repeat(item_indent)
        ));
        out.push_str(&format!(
            "{}  displayName: \"Placeholder step\"\n",
            " ".repeat(item_indent)
        ));
    } else {
        for (idx, step) in job.steps.iter().enumerate() {
            emit_step(out, item_indent, step, idx, job, ir, diags);
        }
    }

    let step_has_ul = job
        .steps
        .iter()
        .any(|s| matches!(s.kind, StepKind::ArtifactUpload(_)));
    if !step_has_ul {
        for art in &job.artifacts_upload {
            emit_artifact_upload_step(out, item_indent, art);
        }
    }

    if !ir.default_after_script.is_empty() {
        let translated: Vec<String> = ir
            .default_after_script
            .iter()
            .map(|c| translate_shell_command(c, ir.source_platform, Platform::AzurePipelines).value)
            .collect();
        let mut after_step = Step::new(StepKind::Run {
            commands: translated,
            shell: Some("bash".to_string()),
        });
        after_step.name = Some("After script".to_string());
        after_step.condition = Some("always()".to_string());
        emit_step(out, item_indent, &after_step, job.steps.len(), job, ir, diags);
    }
}

pub fn export(ir: &PipelineIr, options: &ConvertOptions) -> ExportOutput {
    let mut out = String::new();
    let mut diags: Vec<Diagnostic> = Vec::new();

    out.push_str(&format!(
        "# Converted from {} to Azure DevOps Pipelines by ZeroLog Pipeline Converter\n",
        ir.source_platform.display_name()
    ));
    if let Some(ref name) = ir.name {
        if !name.trim().is_empty() {
            out.push_str(&format!("name: {}\n", yaml_quote(name.trim())));
        }
    }
    out.push('\n');

    emit_triggers(&mut out, ir);

    // Default pool
    let default_vm = map_runner_to_vm_image(&[], options.resolved_runner());
    out.push_str("pool:\n");
    out.push_str(&format!("  vmImage: {}\n\n", yaml_quote(&default_vm)));

    // resources.containers for service containers
    let unique_services = collect_unique_services(ir);
    if !unique_services.is_empty() {
        out.push_str("resources:\n");
        out.push_str("  containers:\n");
        for (alias, svc) in &unique_services {
            out.push_str(&format!("    - container: {}\n", alias));
            out.push_str(&format!("      image: {}\n", yaml_quote(&svc.image)));
            if !svc.ports.is_empty() {
                out.push_str("      ports:\n");
                for p in &svc.ports {
                    out.push_str(&format!("        - {}\n", yaml_quote(p)));
                }
            }
            if !svc.env.is_empty() {
                out.push_str("      env:\n");
                for (k, v) in &svc.env {
                    let rendered = format_ado_env_value(
                        v,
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
        out.push('\n');
    }

    // Top-level non-secret variables (secrets are mapped in step env as $(SECRET))
    let non_secret_vars: Vec<(&String, &EnvValue)> = ir
        .env
        .iter()
        .filter(|(_, v)| !matches!(v, EnvValue::SecretRef(_)))
        .collect();
    if !non_secret_vars.is_empty() {
        out.push_str("variables:\n");
        for (k, v) in non_secret_vars {
            let rendered = format_ado_env_value(
                v,
                ir.source_platform,
                &mut diags,
                &format!("variables.{}", k),
                None,
            );
            out.push_str(&format!(
                "  {}: {}\n",
                yaml_key(k),
                yaml_quote(&rendered)
            ));
        }
        out.push('\n');
    } else if !ir.secrets_referenced.is_empty() {
        out.push_str(
            "# Configure referenced secrets in Azure DevOps Pipeline Variables or Variable Groups.\n\n",
        );
    }

    if ir.jobs.is_empty() {
        out.push_str("stages:\n");
        out.push_str("  - stage: ci\n");
        out.push_str("    displayName: \"CI\"\n");
        out.push_str("    jobs:\n");
        out.push_str("      - job: build\n");
        out.push_str("        displayName: \"Build\"\n");
        out.push_str("        steps:\n");
        out.push_str("          - checkout: self\n");
        out.push_str("            persistCredentials: false\n");
        out.push_str("          - bash: \"echo 'No jobs parsed from source pipeline'\"\n");
        return ExportOutput {
            yaml: out,
            diagnostics: diags,
        };
    }

    // Group jobs into ordered stages.
    let mut stage_order: Vec<String> = Vec::new();
    for s in &ir.stages {
        if !stage_order.iter().any(|x| x == s) {
            stage_order.push(s.clone());
        }
    }
    let mut job_stage_raw: Vec<String> = Vec::with_capacity(ir.jobs.len());
    for job in &ir.jobs {
        let s_name = job
            .stage
            .clone()
            .unwrap_or_else(|| {
                if job.manual_approval || job.environment.is_some() {
                    "deploy".to_string()
                } else {
                    "ci".to_string()
                }
            });
        if !stage_order.iter().any(|x| x == &s_name) {
            stage_order.push(s_name.clone());
        }
        job_stage_raw.push(s_name);
    }
    // Keep only non-empty stages.
    stage_order.retain(|s| job_stage_raw.iter().any(|js| js == s));

    // Allocate unique Azure Pipelines IDs for stages and jobs.
    let mut used_stage_ids: HashSet<String> = HashSet::new();
    let mut stage_raw_to_id: HashMap<String, String> = HashMap::new();
    for s in &stage_order {
        let id = allocate_unique_id(s, &mut used_stage_ids);
        stage_raw_to_id.insert(s.clone(), id);
    }

    let mut used_job_ids: HashSet<String> = HashSet::new();
    let mut job_id_map: HashMap<String, (String, String)> = HashMap::new(); // ir.job.id -> (stage_ado_id, job_ado_id)
    let mut job_ado_ids: Vec<String> = Vec::with_capacity(ir.jobs.len());
    for (idx, job) in ir.jobs.iter().enumerate() {
        let stage_ado_id = stage_raw_to_id
            .get(&job_stage_raw[idx])
            .cloned()
            .unwrap_or_else(|| "ci".to_string());
        let j_ado_id = allocate_unique_id(&job.id, &mut used_job_ids);
        job_id_map.insert(job.id.clone(), (stage_ado_id.clone(), j_ado_id.clone()));
        job_id_map.insert(
            job.original_id.clone(),
            (stage_ado_id, j_ado_id.clone()),
        );
        job_ado_ids.push(j_ado_id);
    }

    // Build stage dependencies from cross-stage job needs (avoiding backwards/cyclic edges).
    let stage_pos: HashMap<String, usize> = stage_order
        .iter()
        .enumerate()
        .map(|(i, s)| (stage_raw_to_id[s].clone(), i))
        .collect();

    out.push_str("stages:\n");
    for (s_idx, raw_stage) in stage_order.iter().enumerate() {
        let stage_ado_id = &stage_raw_to_id[raw_stage];
        let stage_jobs: Vec<(usize, &Job)> = ir
            .jobs
            .iter()
            .enumerate()
            .filter(|(idx, _)| &job_stage_raw[*idx] == raw_stage)
            .collect();

        let mut stage_deps: Vec<String> = Vec::new();
        for (_, job) in &stage_jobs {
            for need in &job.needs {
                if let Some((dep_stage_id, _)) = job_id_map.get(need) {
                    if dep_stage_id != stage_ado_id
                        && stage_pos.get(dep_stage_id).copied().unwrap_or(usize::MAX) < s_idx
                        && !stage_deps.contains(dep_stage_id)
                    {
                        stage_deps.push(dep_stage_id.clone());
                    }
                }
            }
        }
        // If no explicit cross-stage needs were specified but this is a later stage from ir.stages,
        // chain sequentially on the previous stage to preserve stage ordering.
        if stage_deps.is_empty() && s_idx > 0 {
            let prev_id = &stage_raw_to_id[&stage_order[s_idx - 1]];
            stage_deps.push(prev_id.clone());
        }

        out.push_str(&format!("  - stage: {}\n", stage_ado_id));
        out.push_str(&format!("    displayName: {}\n", yaml_quote(raw_stage)));
        if !stage_deps.is_empty() {
            if stage_deps.len() == 1 {
                out.push_str(&format!("    dependsOn: {}\n", stage_deps[0]));
            } else {
                out.push_str("    dependsOn:\n");
                for d in &stage_deps {
                    out.push_str(&format!("      - {}\n", d));
                }
            }
        }
        out.push_str("    jobs:\n");

        for (j_idx, job) in stage_jobs {
            let j_ado_id = &job_ado_ids[j_idx];
            let is_deployment = job.manual_approval || job.environment.is_some();

            if is_deployment {
                out.push_str(&format!("      - deployment: {}\n", j_ado_id));
            } else {
                out.push_str(&format!("      - job: {}\n", j_ado_id));
            }

            if let Some(ref display) = job.name {
                out.push_str(&format!("        displayName: {}\n", yaml_quote(display)));
            }

            // Same-stage dependsOn only
            let mut same_stage_deps: Vec<String> = Vec::new();
            for need in &job.needs {
                if let Some((dep_stage, dep_job)) = job_id_map.get(need) {
                    if dep_stage == stage_ado_id
                        && dep_job != j_ado_id
                        && !same_stage_deps.contains(dep_job)
                    {
                        same_stage_deps.push(dep_job.clone());
                    }
                }
            }
            if !same_stage_deps.is_empty() {
                if same_stage_deps.len() == 1 {
                    out.push_str(&format!("        dependsOn: {}\n", same_stage_deps[0]));
                } else {
                    out.push_str("        dependsOn:\n");
                    for d in &same_stage_deps {
                        out.push_str(&format!("          - {}\n", d));
                    }
                }
            }

            if let Some(ref cond) = job.condition {
                let (mapped, partial, reason) =
                    translate_condition(cond, ir.source_platform, Platform::AzurePipelines);
                if partial {
                    if let Some(r) = reason {
                        diags.push(make_expr_diagnostic(
                            &r,
                            format!("jobs.{}.condition", job.id),
                            job.source_line,
                        ));
                    }
                }
                if let Some(c) = mapped {
                    out.push_str(&format!("        condition: {}\n", yaml_quote(&c)));
                }
            }

            if let Some(timeout) = job.timeout_minutes {
                out.push_str(&format!("        timeoutInMinutes: {}\n", timeout));
            }
            if !is_deployment && job.continue_on_error {
                out.push_str("        continueOnError: true\n");
            }

            if !job.runs_on.is_empty() {
                let vm = map_runner_to_vm_image(&job.runs_on, options.resolved_runner());
                if vm != default_vm {
                    out.push_str("        pool:\n");
                    out.push_str(&format!("          vmImage: {}\n", yaml_quote(&vm)));
                }
            }

            let effective_image = job
                .container_image
                .as_deref()
                .or(ir.default_image.as_deref());
            if let Some(img) = effective_image {
                out.push_str(&format!("        container: {}\n", yaml_quote(img)));
            }

            let job_svc_aliases: Vec<String> = if !job.services.is_empty() {
                job.services
                    .iter()
                    .map(|s| sanitize_ado_id(&s.name))
                    .collect()
            } else {
                ir.default_services
                    .iter()
                    .map(|s| sanitize_ado_id(&s.name))
                    .collect()
            };
            if !job_svc_aliases.is_empty() {
                out.push_str("        services:\n");
                for alias in &job_svc_aliases {
                    out.push_str(&format!("          {}: {}\n", alias, alias));
                }
            }

            let job_non_secret_vars: Vec<(&String, &EnvValue)> = job
                .env
                .iter()
                .filter(|(_, v)| !matches!(v, EnvValue::SecretRef(_)))
                .collect();
            if !job_non_secret_vars.is_empty() {
                out.push_str("        variables:\n");
                for (k, v) in job_non_secret_vars {
                    let rendered = format_ado_env_value(
                        v,
                        ir.source_platform,
                        &mut diags,
                        &format!("jobs.{}.variables.{}", job.id, k),
                        job.source_line,
                    );
                    out.push_str(&format!(
                        "          {}: {}\n",
                        yaml_key(k),
                        yaml_quote(&rendered)
                    ));
                }
            }

            if is_deployment {
                let env_name = job
                    .environment
                    .as_ref()
                    .map(|e| e.name.as_str())
                    .unwrap_or("production");
                out.push_str(&format!(
                    "        environment: {}\n",
                    yaml_quote(env_name)
                ));
                out.push_str("        strategy:\n");
                out.push_str("          runOnce:\n");
                out.push_str("            deploy:\n");
                emit_job_steps(&mut out, 14, job, ir, &mut diags);
            } else {
                if let Some(ref matrix) = job.matrix {
                    let (legs, truncated) = expand_matrix_legs(matrix);
                    if !legs.is_empty() {
                        out.push_str("        strategy:\n");
                        if let Some(mp) = matrix.max_parallel {
                            out.push_str(&format!("          maxParallel: {}\n", mp));
                        }
                        out.push_str("          matrix:\n");
                        let mut used_leg_ids: HashSet<String> = HashSet::new();
                        for leg in &legs {
                            let raw_leg = leg
                                .iter()
                                .map(|(k, v)| format!("{}_{}", k, v))
                                .collect::<Vec<_>>()
                                .join("_");
                            let leg_id = allocate_unique_id(&raw_leg, &mut used_leg_ids);
                            out.push_str(&format!("            {}:\n", leg_id));
                            for (k, v) in leg {
                                out.push_str(&format!(
                                    "              {}: {}\n",
                                    yaml_key(k),
                                    yaml_quote(v)
                                ));
                            }
                        }
                        if truncated {
                            diags.push(Diagnostic {
                                code: "PL-FEAT-MATRIX-PARTIAL".to_string(),
                                severity: Severity::Warning,
                                status: FeatureStatus::Partial,
                                feature: "matrix".to_string(),
                                source_line: job.source_line,
                                source_path: format!("jobs.{}.matrix", job.id),
                                message_en: format!(
                                    "Matrix for job '{}' exceeded {} combinations and was truncated in Azure Pipelines strategy.matrix.",
                                    job.id, MAX_MATRIX_LEGS
                                ),
                                message_de: format!(
                                    "Die Matrix fuer Job '{}' ueberschreitet {} Kombinationen und wurde in Azure Pipelines strategy.matrix gekuerzt.",
                                    job.id, MAX_MATRIX_LEGS
                                ),
                                manual_step_en:
                                    "Add any omitted matrix combinations directly under strategy.matrix in azure-pipelines.yml."
                                        .to_string(),
                                manual_step_de:
                                    "Fuegen Sie ausgelassene Matrix-Kombinationen direkt unter strategy.matrix in azure-pipelines.yml hinzu."
                                        .to_string(),
                            });
                        }
                    }
                }
                emit_job_steps(&mut out, 8, job, ir, &mut diags);
            }
        }
    }

    ExportOutput {
        yaml: out,
        diagnostics: diags,
    }
}
