use indexmap::IndexMap;
use std::collections::HashSet;

use crate::exporters::{push_multiline_or_scalar, yaml_key, yaml_quote, ExportOutput};
use crate::expressions::{
    make_expr_diagnostic, translate_condition, translate_inline_expressions,
    translate_shell_command,
};
use crate::ir::{
    ArtifactConfig, CacheConfig, EnvValue, Job, Permissions, PipelineIr, Step, StepKind, Trigger,
};
use crate::model::{ConvertOptions, Diagnostic, FeatureStatus, Platform, Severity};
use crate::secrets::canonical_secret_name;

const VALID_GHA_PERMISSIONS: &[&str] = &[
    "actions",
    "attestations",
    "checks",
    "contents",
    "deployments",
    "id-token",
    "issues",
    "discussions",
    "packages",
    "pages",
    "pull-requests",
    "repository-projects",
    "security-events",
    "statuses",
];

fn is_valid_gha_runner_label(label: &str) -> bool {
    let lower = label.trim().to_ascii_lowercase();
    lower == "self-hosted"
        || lower.starts_with("ubuntu-")
        || lower.starts_with("macos-")
        || lower.starts_with("windows-")
}

/// Detect Forgejo/Gitea-specific full action URLs (e.g. `https://code.forgejo.org/actions/checkout@v4`),
/// emit a portability diagnostic, and normalize to `actionlint`-compatible `owner/repo@ref` format.
fn normalize_forge_action_url(
    reference: &str,
    source: Platform,
    target: Platform,
    step_path: &str,
    line: Option<usize>,
    diags: &mut Vec<Diagnostic>,
) -> (String, Option<String>) {
    let trimmed = reference.trim();
    let stripped_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"));
    let Some(without_scheme) = stripped_scheme else {
        return (trimmed.to_string(), None);
    };

    let (host, rest) = match without_scheme.split_once('/') {
        Some((h, r)) if !r.is_empty() => (h, r),
        _ => return (trimmed.to_string(), None),
    };

    diags.push(Diagnostic {
        code: "PL-ACTION-FORGE-URL".to_string(),
        severity: Severity::Warning,
        status: FeatureStatus::EquivalentWithConditions,
        feature: "steps_actions".to_string(),
        source_line: line,
        source_path: format!("{}.uses", step_path),
        message_en: format!(
            "Action reference '{}' uses a forge-specific URL on '{}' ({} -> {}); normalized to '{}' for portable {} / actionlint compatibility.",
            trimmed,
            host,
            source.display_name(),
            target.display_name(),
            rest,
            target.display_name()
        ),
        message_de: format!(
            "Die Action-Referenz '{}' nutzt eine Forge-spezifische URL auf '{}' ({} -> {}); für portables {}-YAML und actionlint-Kompatibilität auf '{}' normalisiert.",
            trimmed,
            host,
            source.display_name(),
            target.display_name(),
            target.display_name(),
            rest
        ),
        manual_step_en: format!(
            "Verify that '{}' is available on your {} default action registry or configure an explicit mirrored action URL/SHA pin.",
            rest,
            target.display_name()
        ),
        manual_step_de: format!(
            "Prüfen Sie, ob '{}' in der Standard-Action-Registry Ihrer {}-Instanz verfügbar ist, oder hinterlegen Sie eine explizit gespiegelte Action-URL mit SHA-Pin.",
            rest,
            target.display_name()
        ),
    });

    (rest.to_string(), Some(trimmed.to_string()))
}

fn format_env_value(
    val: &EnvValue,
    source: Platform,
    target: Platform,
    diags: &mut Vec<Diagnostic>,
    path: &str,
    line: Option<usize>,
) -> String {
    match val {
        EnvValue::SecretRef(name) => {
            let clean = canonical_secret_name(name);
            format!("${{{{ secrets.{} }}}}", clean)
        }
        EnvValue::Expression(expr) => {
            let tr = translate_inline_expressions(expr, source, target);
            if tr.partial {
                if let Some(reason) = tr.reason {
                    diags.push(make_expr_diagnostic(&reason, path.to_string(), line));
                }
            }
            tr.value
        }
        EnvValue::Literal(lit) => {
            let tr = translate_inline_expressions(lit, source, target);
            if tr.partial {
                if let Some(reason) = tr.reason {
                    diags.push(make_expr_diagnostic(&reason, path.to_string(), line));
                }
            }
            tr.value
        }
    }
}

fn emit_permissions(out: &mut String, indent: usize, perms: &Permissions) {
    let pad = " ".repeat(indent);
    match perms {
        Permissions::ReadAll => out.push_str(&format!("{}permissions: read-all\n", pad)),
        Permissions::WriteAll => out.push_str(&format!("{}permissions: write-all\n", pad)),
        Permissions::None => out.push_str(&format!("{}permissions: {{}}\n", pad)),
        Permissions::Scopes(map) => {
            let valid_entries: Vec<(&String, &String)> = map
                .iter()
                .filter(|(k, v)| {
                    VALID_GHA_PERMISSIONS.contains(&k.as_str())
                        && matches!(v.as_str(), "read" | "write" | "none")
                })
                .collect();
            if valid_entries.is_empty() {
                out.push_str(&format!("{}permissions: {{}}\n", pad));
            } else {
                out.push_str(&format!("{}permissions:\n", pad));
                for (k, v) in valid_entries {
                    out.push_str(&format!("{}  {}: {}\n", pad, k, v));
                }
            }
        }
    }
}

fn emit_env_block(
    out: &mut String,
    indent: usize,
    env: &IndexMap<String, EnvValue>,
    source: Platform,
    target: Platform,
    diags: &mut Vec<Diagnostic>,
    path_prefix: &str,
    line: Option<usize>,
) {
    if env.is_empty() {
        return;
    }
    let pad = " ".repeat(indent);
    out.push_str(&format!("{}env:\n", pad));
    for (k, v) in env {
        let formatted = format_env_value(
            v,
            source,
            target,
            diags,
            &format!("{}.{}", path_prefix, k),
            line,
        );
        out.push_str(&format!("{}  {}: {}\n", pad, yaml_key(k), yaml_quote(&formatted)));
    }
}

fn emit_triggers(out: &mut String, ir: &PipelineIr) {
    out.push_str("on:\n");
    let mut emitted_push = false;
    let mut emitted_pr = false;
    let mut emitted_schedule = false;
    let mut emitted_dispatch = false;
    let mut emitted_call = false;

    let mut push_branches: Vec<String> = Vec::new();
    let mut push_branches_ignore: Vec<String> = Vec::new();
    let mut push_tags: Vec<String> = Vec::new();
    let mut push_paths: Vec<String> = Vec::new();
    let mut push_paths_ignore: Vec<String> = Vec::new();
    let mut pr_branches: Vec<String> = Vec::new();
    let mut pr_paths: Vec<String> = Vec::new();
    let mut pr_types: Vec<String> = Vec::new();
    let mut crons: Vec<String> = Vec::new();
    let mut manual_inputs = IndexMap::new();

    for trig in &ir.triggers {
        match trig {
            Trigger::Push {
                branches,
                branches_ignore,
                tags,
                paths,
                paths_ignore,
            } => {
                emitted_push = true;
                for b in branches {
                    if !push_branches.contains(b) {
                        push_branches.push(b.clone());
                    }
                }
                for b in branches_ignore {
                    if !push_branches_ignore.contains(b) {
                        push_branches_ignore.push(b.clone());
                    }
                }
                for t in tags {
                    if !push_tags.contains(t) {
                        push_tags.push(t.clone());
                    }
                }
                for p in paths {
                    if !push_paths.contains(p) {
                        push_paths.push(p.clone());
                    }
                }
                for p in paths_ignore {
                    if !push_paths_ignore.contains(p) {
                        push_paths_ignore.push(p.clone());
                    }
                }
            }
            Trigger::Tag { tags } => {
                emitted_push = true;
                for t in tags {
                    if !push_tags.contains(t) {
                        push_tags.push(t.clone());
                    }
                }
            }
            Trigger::PullRequest {
                branches,
                paths,
                types,
            } => {
                emitted_pr = true;
                for b in branches {
                    if !pr_branches.contains(b) {
                        pr_branches.push(b.clone());
                    }
                }
                for p in paths {
                    if !pr_paths.contains(p) {
                        pr_paths.push(p.clone());
                    }
                }
                for t in types {
                    if !pr_types.contains(t) {
                        pr_types.push(t.clone());
                    }
                }
            }
            Trigger::Schedule { crons: c_list } => {
                emitted_schedule = true;
                for c in c_list {
                    if !crons.contains(c) {
                        crons.push(c.clone());
                    }
                }
            }
            Trigger::Manual { inputs } => {
                emitted_dispatch = true;
                for (k, v) in inputs {
                    manual_inputs.insert(k.clone(), v.clone());
                }
            }
            Trigger::Deployment { .. } => {
                emitted_dispatch = true;
            }
            Trigger::WorkflowCall => {
                emitted_call = true;
            }
            Trigger::Custom { .. } => {}
        }
    }

    // If any job has manual_approval, ensure workflow_dispatch is available
    if ir.jobs.iter().any(|j| j.manual_approval) {
        emitted_dispatch = true;
    }

    if !emitted_push && !emitted_pr && !emitted_schedule && !emitted_dispatch && !emitted_call {
        emitted_push = true;
    }

    if emitted_push {
        if push_branches.is_empty()
            && push_branches_ignore.is_empty()
            && push_tags.is_empty()
            && push_paths.is_empty()
            && push_paths_ignore.is_empty()
        {
            out.push_str("  push: {}\n");
        } else {
            out.push_str("  push:\n");
            if !push_branches.is_empty() {
                out.push_str("    branches:\n");
                for b in &push_branches {
                    out.push_str(&format!("      - {}\n", yaml_quote(b)));
                }
            } else if !push_branches_ignore.is_empty() {
                out.push_str("    branches-ignore:\n");
                for b in &push_branches_ignore {
                    out.push_str(&format!("      - {}\n", yaml_quote(b)));
                }
            }
            if !push_tags.is_empty() {
                out.push_str("    tags:\n");
                for t in &push_tags {
                    out.push_str(&format!("      - {}\n", yaml_quote(t)));
                }
            }
            if !push_paths.is_empty() {
                out.push_str("    paths:\n");
                for p in &push_paths {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            } else if !push_paths_ignore.is_empty() {
                out.push_str("    paths-ignore:\n");
                for p in &push_paths_ignore {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
        }
    }

    if emitted_pr {
        if pr_branches.is_empty() && pr_paths.is_empty() && pr_types.is_empty() {
            out.push_str("  pull_request: {}\n");
        } else {
            out.push_str("  pull_request:\n");
            if !pr_branches.is_empty() {
                out.push_str("    branches:\n");
                for b in &pr_branches {
                    out.push_str(&format!("      - {}\n", yaml_quote(b)));
                }
            }
            if !pr_paths.is_empty() {
                out.push_str("    paths:\n");
                for p in &pr_paths {
                    out.push_str(&format!("      - {}\n", yaml_quote(p)));
                }
            }
            if !pr_types.is_empty() {
                out.push_str("    types:\n");
                for t in &pr_types {
                    out.push_str(&format!("      - {}\n", yaml_quote(t)));
                }
            }
        }
    }

    if emitted_schedule {
        out.push_str("  schedule:\n");
        if crons.is_empty() {
            out.push_str("    - cron: \"0 2 * * *\"\n");
        } else {
            for c in &crons {
                out.push_str(&format!("    - cron: {}\n", yaml_quote(c)));
            }
        }
    }

    if emitted_dispatch {
        if manual_inputs.is_empty() {
            out.push_str("  workflow_dispatch: {}\n");
        } else {
            out.push_str("  workflow_dispatch:\n");
            out.push_str("    inputs:\n");
            for (k, inp) in &manual_inputs {
                out.push_str(&format!("      {}:\n", yaml_key(k)));
                if let Some(ref desc) = inp.description {
                    out.push_str(&format!("        description: {}\n", yaml_quote(desc)));
                }
                out.push_str(&format!("        required: {}\n", inp.required));
                if let Some(ref def) = inp.default_value {
                    out.push_str(&format!("        default: {}\n", yaml_quote(def)));
                }
                if let Some(ref t) = inp.input_type {
                    if matches!(t.as_str(), "string" | "boolean" | "choice" | "environment" | "number") {
                        out.push_str(&format!("        type: {}\n", t));
                    }
                }
            }
        }
    }

    if emitted_call {
        out.push_str("  workflow_call: {}\n");
    }
}

fn emit_cache_step(
    out: &mut String,
    cache: &CacheConfig,
    source: Platform,
    target: Platform,
    diags: &mut Vec<Diagnostic>,
    path_prefix: &str,
) {
    let key_tr = translate_inline_expressions(&cache.key, source, target);
    if key_tr.partial {
        if let Some(r) = key_tr.reason {
            diags.push(make_expr_diagnostic(
                &r,
                format!("{}.cache.key", path_prefix),
                cache.source_line,
            ));
        }
    }
    let clean_key = if key_tr.value.trim().is_empty() {
        "default-cache".to_string()
    } else {
        key_tr.value
    };
    let paths = if cache.paths.is_empty() {
        vec![".cache".to_string()]
    } else {
        cache.paths.clone()
    };

    out.push_str("      - name: Restore and save cache\n");
    out.push_str("        uses: actions/cache@v4\n");
    out.push_str("        with:\n");
    push_multiline_or_scalar(out, 10, "path", &paths);
    out.push_str(&format!("          key: {}\n", yaml_quote(&clean_key)));
    if !cache.restore_keys.is_empty() {
        push_multiline_or_scalar(out, 10, "restore-keys", &cache.restore_keys);
    }
}

fn emit_artifact_upload_step(out: &mut String, art: &ArtifactConfig) {
    let mut all_paths = art.paths.clone();
    for r_paths in art.reports.values() {
        for p in r_paths {
            if !all_paths.contains(p) {
                all_paths.push(p.clone());
            }
        }
    }
    if all_paths.is_empty() {
        all_paths.push("dist/".to_string());
    }
    out.push_str(&format!(
        "      - name: {}\n",
        yaml_quote(&format!("Upload artifact {}", art.name))
    ));
    out.push_str("        uses: actions/upload-artifact@v4\n");
    out.push_str("        with:\n");
    out.push_str(&format!("          name: {}\n", yaml_quote(&art.name)));
    push_multiline_or_scalar(out, 10, "path", &all_paths);
    if let Some(days) = art.retention_days {
        let clamped = days.clamp(1, 90);
        out.push_str(&format!("          retention-days: {}\n", clamped));
    }
}

fn adapt_container_image(img: &str, job: &Job) -> Option<String> {
    let mut s = img.trim().to_string();
    if s.is_empty() {
        return None;
    }
    // Replace ${VAR} or $VAR with ${{ matrix.VAR }} if VAR is a matrix dimension
    if let Some(ref m) = job.matrix {
        for dim_key in m.dimensions.keys() {
            let pat_braced = format!("${{{}}}", dim_key);
            let pat_plain = format!("${}", dim_key);
            let replacement = format!("${{{{ matrix.{} }}}}", dim_key);
            if s.contains(&pat_braced) {
                s = s.replace(&pat_braced, &replacement);
            } else if s.contains(&pat_plain) {
                s = s.replace(&pat_plain, &replacement);
            }
        }
    }
    // If image still has unmapped `$` variables, actionlint won't fail on plain string,
    // wait: actionlint accepts container image string, just avoid broken ${{ }}
    Some(s)
}

fn emit_step(
    out: &mut String,
    step: &Step,
    job: &Job,
    s_idx: usize,
    source: Platform,
    target: Platform,
    options: &ConvertOptions,
    diags: &mut Vec<Diagnostic>,
) {
    let step_path = format!("jobs.{}.steps[{}]", job.id, s_idx);
    match &step.kind {
        StepKind::Checkout {
            fetch_depth,
            raw_ref,
            ..
        } => {
            let name = step.name.as_deref().unwrap_or("Checkout repository");
            let raw_uses = if source.supports_actions_syntax() {
                raw_ref.as_deref().unwrap_or("actions/checkout@v4")
            } else {
                "actions/checkout@v4"
            };
            let (uses_ref, orig_url) = normalize_forge_action_url(
                raw_uses,
                source,
                target,
                &step_path,
                step.source_line,
                diags,
            );
            if options.annotate_yaml {
                if let Some(ref orig) = orig_url {
                    out.push_str(&format!("      # Original forge action URL: {}\n", orig));
                }
            }
            out.push_str(&format!("      - name: {}\n", yaml_quote(name)));
            if let Some(ref id) = step.id {
                out.push_str(&format!("        id: {}\n", yaml_quote(id)));
            }
            out.push_str(&format!("        uses: {}\n", uses_ref));
            if let Some(ref fd) = fetch_depth {
                out.push_str("        with:\n");
                out.push_str(&format!("          fetch-depth: {}\n", fd));
            }
        }
        StepKind::Cache(cache) => {
            emit_cache_step(out, cache, source, target, diags, &step_path);
        }
        StepKind::ArtifactUpload(art) => {
            emit_artifact_upload_step(out, art);
        }
        StepKind::ArtifactDownload(dl) => {
            let name = step.name.as_deref().unwrap_or("Download artifact");
            out.push_str(&format!("      - name: {}\n", yaml_quote(name)));
            out.push_str("        uses: actions/download-artifact@v4\n");
            if dl.name.is_some() || dl.path.is_some() {
                out.push_str("        with:\n");
                if let Some(ref n) = dl.name {
                    out.push_str(&format!("          name: {}\n", yaml_quote(n)));
                }
                if let Some(ref p) = dl.path {
                    out.push_str(&format!("          path: {}\n", yaml_quote(p)));
                }
            }
        }
        StepKind::Action {
            reference, with, ..
        } => {
            let (uses_ref, orig_url) = normalize_forge_action_url(
                reference,
                source,
                target,
                &step_path,
                step.source_line,
                diags,
            );
            let name = step.name.as_deref().unwrap_or(uses_ref.as_str());
            if options.annotate_yaml {
                if let Some(ref orig) = orig_url {
                    out.push_str(&format!("      # Original forge action URL: {}\n", orig));
                }
            }
            out.push_str(&format!("      - name: {}\n", yaml_quote(name)));
            if let Some(ref id) = step.id {
                out.push_str(&format!("        id: {}\n", yaml_quote(id)));
            }
            if let Some(ref cond) = step.condition {
                let (mapped, partial, reason) = translate_condition(cond, source, target);
                if partial {
                    if let Some(r) = reason {
                        diags.push(make_expr_diagnostic(
                            &r,
                            format!("{}.if", step_path),
                            step.source_line,
                        ));
                    }
                }
                if let Some(m) = mapped {
                    out.push_str(&format!("        if: {}\n", yaml_quote(&m)));
                }
            }
            out.push_str(&format!("        uses: {}\n", uses_ref));
            if !with.is_empty() {
                out.push_str("        with:\n");
                for (wk, wv) in with {
                    let formatted = format_env_value(
                        wv,
                        source,
                        target,
                        diags,
                        &format!("{}.with.{}", step_path, wk),
                        step.source_line,
                    );
                    out.push_str(&format!(
                        "          {}: {}\n",
                        yaml_key(wk),
                        yaml_quote(&formatted)
                    ));
                }
            }
            emit_env_block(
                out,
                8,
                &step.env,
                source,
                target,
                diags,
                &format!("{}.env", step_path),
                step.source_line,
            );
            if step.continue_on_error {
                out.push_str("        continue-on-error: true\n");
            }
            if let Some(t) = step.timeout_minutes {
                out.push_str(&format!("        timeout-minutes: {}\n", t));
            }
        }
        StepKind::Plugin { image, settings } => {
            let name = step.name.as_deref().unwrap_or("Run converted plugin");
            if options.annotate_yaml {
                out.push_str(&format!(
                    "      # Converted from {} plugin container: {}\n",
                    source.display_name(),
                    image
                ));
            }
            out.push_str(&format!("      - name: {}\n", yaml_quote(name)));
            let mut plugin_env = step.env.clone();
            for (sk, sv) in settings {
                let env_key = format!("PLUGIN_{}", canonical_secret_name(sk));
                plugin_env.insert(env_key, sv.clone());
            }
            emit_env_block(
                out,
                8,
                &plugin_env,
                source,
                target,
                diags,
                &format!("{}.env", step_path),
                step.source_line,
            );
            out.push_str(&format!(
                "        run: {}\n",
                yaml_quote(&format!(
                    "echo \"Manual adaptation required for {} plugin {}\"",
                    source.display_name(),
                    image
                ))
            ));
        }
        StepKind::Run { commands, shell } => {
            let name = step.name.as_deref().unwrap_or("Run commands");
            out.push_str(&format!("      - name: {}\n", yaml_quote(name)));
            if let Some(ref id) = step.id {
                out.push_str(&format!("        id: {}\n", yaml_quote(id)));
            }
            if let Some(ref cond) = step.condition {
                let (mapped, partial, reason) = translate_condition(cond, source, target);
                if partial {
                    if let Some(r) = reason {
                        diags.push(make_expr_diagnostic(
                            &r,
                            format!("{}.if", step_path),
                            step.source_line,
                        ));
                    }
                }
                if let Some(m) = mapped {
                    out.push_str(&format!("        if: {}\n", yaml_quote(&m)));
                }
            }
            if let Some(ref sh) = shell {
                if matches!(sh.as_str(), "bash" | "pwsh" | "python" | "sh" | "cmd" | "powershell") {
                    out.push_str(&format!("        shell: {}\n", sh));
                }
            }
            if let Some(ref wd) = step.working_directory {
                out.push_str(&format!("        working-directory: {}\n", yaml_quote(wd)));
            }
            emit_env_block(
                out,
                8,
                &step.env,
                source,
                target,
                diags,
                &format!("{}.env", step_path),
                step.source_line,
            );
            let translated_cmds: Vec<String> = commands
                .iter()
                .map(|c| {
                    let tr = translate_shell_command(c, source, target);
                    if tr.partial {
                        if let Some(r) = tr.reason {
                            diags.push(make_expr_diagnostic(
                                &r,
                                format!("{}.run", step_path),
                                step.source_line,
                            ));
                        }
                    }
                    tr.value
                })
                .collect();
            push_multiline_or_scalar(out, 8, "run", &translated_cmds);
            if step.continue_on_error {
                out.push_str("        continue-on-error: true\n");
            }
            if let Some(t) = step.timeout_minutes {
                out.push_str(&format!("        timeout-minutes: {}\n", t));
            }
        }
    }
}

pub fn export(ir: &PipelineIr, target: Platform, options: &ConvertOptions) -> ExportOutput {
    let mut out = String::new();
    let mut diags = Vec::new();
    let source = ir.source_platform;

    if options.annotate_yaml {
        out.push_str(&format!(
            "# Converted by ZeroLog Pipeline Converter ({} -> {})\n",
            source.display_name(),
            target.display_name()
        ));
        out.push_str("# Local-only conversion; review diagnostics before enabling in production.\n");
    }

    let wf_name = ir
        .name
        .as_deref()
        .unwrap_or("Converted CI Pipeline");
    out.push_str(&format!("name: {}\n\n", yaml_quote(wf_name)));

    emit_triggers(&mut out, ir);
    out.push('\n');

    if let Some(ref perms) = ir.permissions {
        emit_permissions(&mut out, 0, perms);
        out.push('\n');
    }

    if let Some(ref conc) = ir.concurrency {
        out.push_str("concurrency:\n");
        let g = translate_inline_expressions(&conc.group, source, target).value;
        out.push_str(&format!("  group: {}\n", yaml_quote(&g)));
        out.push_str(&format!(
            "  cancel-in-progress: {}\n\n",
            conc.cancel_in_progress
        ));
    }

    if !ir.env.is_empty() {
        emit_env_block(&mut out, 0, &ir.env, source, target, &mut diags, "env", Some(1));
        out.push('\n');
    }

    let valid_job_ids: HashSet<&str> = ir.jobs.iter().map(|j| j.id.as_str()).collect();

    out.push_str("jobs:\n");
    for job in &ir.jobs {
        out.push_str(&format!("  {}:\n", job.id));

        if let Some(ref jname) = job.name {
            out.push_str(&format!("    name: {}\n", yaml_quote(jname)));
        }

        // Needs (only valid upstream jobs, no self-edge)
        let clean_needs: Vec<&String> = job
            .needs
            .iter()
            .filter(|d| d.as_str() != job.id.as_str() && valid_job_ids.contains(d.as_str()))
            .collect();
        if clean_needs.len() == 1 {
            out.push_str(&format!("    needs: {}\n", clean_needs[0]));
        } else if clean_needs.len() > 1 {
            out.push_str("    needs:\n");
            for dep in clean_needs {
                out.push_str(&format!("      - {}\n", dep));
            }
        }

        // Job condition
        if let Some(ref cond) = job.condition {
            let (mapped, partial, reason) = translate_condition(cond, source, target);
            if partial {
                if let Some(r) = reason {
                    diags.push(make_expr_diagnostic(
                        &r,
                        format!("jobs.{}.if", job.id),
                        job.source_line,
                    ));
                }
            }
            if let Some(m) = mapped {
                out.push_str(&format!("    if: {}\n", yaml_quote(&m)));
            }
        }

        if let Some(ref perms) = job.permissions {
            emit_permissions(&mut out, 4, perms);
        }

        if let Some(ref conc) = job.concurrency {
            out.push_str("    concurrency:\n");
            let g = translate_inline_expressions(&conc.group, source, target).value;
            out.push_str(&format!("      group: {}\n", yaml_quote(&g)));
            out.push_str(&format!(
                "      cancel-in-progress: {}\n",
                conc.cancel_in_progress
            ));
        }

        // Reusable workflow caller job (`jobs.<id>.uses`)
        if let Some(ref reusable) = job.uses_reusable_workflow {
            out.push_str(&format!("    uses: {}\n", reusable));
            out.push('\n');
            continue;
        }

        // Runner label (ensure actionlint compatibility!)
        let valid_runners: Vec<&String> = job
            .runs_on
            .iter()
            .filter(|r| is_valid_gha_runner_label(r))
            .collect();
        if !valid_runners.is_empty() {
            if valid_runners.len() == 1 {
                out.push_str(&format!("    runs-on: {}\n", valid_runners[0]));
            } else {
                out.push_str("    runs-on:\n");
                for r in valid_runners {
                    out.push_str(&format!("      - {}\n", yaml_quote(r)));
                }
            }
        } else {
            if options.annotate_yaml && !job.runs_on.is_empty() {
                out.push_str(&format!(
                    "    # Original runner tags/labels: {}\n",
                    job.runs_on.join(", ")
                ));
            }
            out.push_str(&format!("    runs-on: {}\n", options.resolved_runner()));
        }

        // Container image
        if let Some(ref img) = job.container_image {
            if let Some(adapted) = adapt_container_image(img, job) {
                out.push_str("    container:\n");
                out.push_str(&format!("      image: {}\n", yaml_quote(&adapted)));
            }
        }

        // Environment (approval gate)
        if let Some(ref env_cfg) = job.environment {
            if options.annotate_yaml {
                out.push_str(&format!(
                    "    # SECURITY: Configure Required Reviewers for environment '{}' in repository settings.\n",
                    env_cfg.name
                ));
            }
            if let Some(ref url) = env_cfg.url {
                if url.starts_with("http://") || url.starts_with("https://") {
                    out.push_str("    environment:\n");
                    out.push_str(&format!("      name: {}\n", yaml_quote(&env_cfg.name)));
                    out.push_str(&format!("      url: {}\n", yaml_quote(url)));
                } else {
                    out.push_str(&format!("    environment: {}\n", yaml_quote(&env_cfg.name)));
                }
            } else {
                out.push_str(&format!("    environment: {}\n", yaml_quote(&env_cfg.name)));
            }
        } else if job.manual_approval {
            if options.annotate_yaml {
                out.push_str("    # SECURITY: Manual approval gate converted; protect environment in repository settings.\n");
            }
            out.push_str("    environment: manual-approval\n");
        }

        // Services
        if !job.services.is_empty() {
            out.push_str("    services:\n");
            for svc in &job.services {
                out.push_str(&format!("      {}:\n", svc.name));
                out.push_str(&format!("        image: {}\n", yaml_quote(&svc.image)));
                if !svc.ports.is_empty() {
                    out.push_str("        ports:\n");
                    for p in &svc.ports {
                        out.push_str(&format!("          - {}\n", yaml_quote(p)));
                    }
                }
                emit_env_block(
                    &mut out,
                    8,
                    &svc.env,
                    source,
                    target,
                    &mut diags,
                    &format!("jobs.{}.services.{}.env", job.id, svc.name),
                    job.source_line,
                );
            }
        }

        // Strategy matrix
        if let Some(ref m) = job.matrix {
            out.push_str("    strategy:\n");
            if let Some(ff) = m.fail_fast {
                out.push_str(&format!("      fail-fast: {}\n", ff));
            }
            if let Some(mp) = m.max_parallel {
                out.push_str(&format!("      max-parallel: {}\n", mp));
            }
            out.push_str("      matrix:\n");
            for (dk, dvals) in &m.dimensions {
                out.push_str(&format!("        {}:\n", yaml_key(dk)));
                for v in dvals {
                    out.push_str(&format!("          - {}\n", yaml_quote(v)));
                }
            }
            if !m.include.is_empty() {
                out.push_str("        include:\n");
                for entry in &m.include {
                    let mut first = true;
                    for (ik, iv) in entry {
                        if first {
                            out.push_str(&format!(
                                "          - {}: {}\n",
                                yaml_key(ik),
                                yaml_quote(iv)
                            ));
                            first = false;
                        } else {
                            out.push_str(&format!(
                                "            {}: {}\n",
                                yaml_key(ik),
                                yaml_quote(iv)
                            ));
                        }
                    }
                }
            }
            if !m.exclude.is_empty() {
                out.push_str("        exclude:\n");
                for entry in &m.exclude {
                    let mut first = true;
                    for (ek, ev) in entry {
                        if first {
                            out.push_str(&format!(
                                "          - {}: {}\n",
                                yaml_key(ek),
                                yaml_quote(ev)
                            ));
                            first = false;
                        } else {
                            out.push_str(&format!(
                                "            {}: {}\n",
                                yaml_key(ek),
                                yaml_quote(ev)
                            ));
                        }
                    }
                }
            }
        }

        if job.continue_on_error {
            out.push_str("    continue-on-error: true\n");
        }
        if let Some(t) = job.timeout_minutes {
            out.push_str(&format!("    timeout-minutes: {}\n", t));
        }

        emit_env_block(
            &mut out,
            4,
            &job.env,
            source,
            target,
            &mut diags,
            &format!("jobs.{}.env", job.id),
            job.source_line,
        );

        // Steps
        out.push_str("    steps:\n");
        let has_checkout_step = job
            .steps
            .iter()
            .any(|s| matches!(s.kind, StepKind::Checkout { .. }));
        if !source.supports_actions_syntax() && !has_checkout_step {
            out.push_str("      - name: Checkout repository\n");
            out.push_str("        uses: actions/checkout@v4\n");
        }

        let has_cache_step = job
            .steps
            .iter()
            .any(|s| matches!(s.kind, StepKind::Cache(_)));
        if !has_cache_step {
            for cache in &job.caches {
                emit_cache_step(
                    &mut out,
                    cache,
                    source,
                    target,
                    &mut diags,
                    &format!("jobs.{}", job.id),
                );
            }
        }

        if job.steps.is_empty() {
            out.push_str("      - name: Placeholder step\n");
            out.push_str("        run: echo \"No steps defined in source job\"\n");
        } else {
            for (s_idx, step) in job.steps.iter().enumerate() {
                emit_step(&mut out, step, job, s_idx, source, target, options, &mut diags);
            }
        }

        let has_upload_step = job
            .steps
            .iter()
            .any(|s| matches!(s.kind, StepKind::ArtifactUpload(_)));
        if !has_upload_step {
            for art in &job.artifacts_upload {
                emit_artifact_upload_step(&mut out, art);
            }
        }

        out.push('\n');
    }

    ExportOutput {
        yaml: out,
        diagnostics: diags,
    }
}
