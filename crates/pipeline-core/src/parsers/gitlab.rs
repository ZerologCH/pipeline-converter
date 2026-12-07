use indexmap::IndexMap;
use std::collections::HashMap;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, ArtifactConfig, CacheConfig, Concurrency, ConditionRule, EnvironmentConfig,
    EnvValue, IncludeRef, Job, MatrixStrategy, PipelineIr, Service, Step, StepKind, Trigger,
};
use crate::model::{Diagnostic, Platform};
use crate::parsers::ParseOutput;
use crate::secrets::is_sensitive_key;
use crate::yaml_safe::{
    yaml_array, yaml_bool, yaml_get, yaml_hash, yaml_scalar_to_string, yaml_string_list,
    LineIndex, ParsedYaml,
};

const GITLAB_RESERVED_KEYS: &[&str] = &[
    "stages",
    "variables",
    "default",
    "workflow",
    "include",
    "image",
    "services",
    "cache",
    "before_script",
    "after_script",
    "spec",
];

fn parse_gitlab_image(node: &Yaml) -> Option<String> {
    if let Some(s) = yaml_scalar_to_string(node) {
        return Some(s);
    }
    yaml_get(node, "name").and_then(yaml_scalar_to_string)
}

fn parse_gitlab_vars(node: Option<&Yaml>, ir: &mut PipelineIr) -> IndexMap<String, EnvValue> {
    let mut map = IndexMap::new();
    let Some(h) = node.and_then(yaml_hash) else {
        return map;
    };
    for (k, v) in h {
        let Some(key) = yaml_scalar_to_string(k) else {
            continue;
        };
        let raw_val = if let Some(s) = yaml_scalar_to_string(v) {
            s
        } else if let Some(val_field) = yaml_get(v, "value").and_then(yaml_scalar_to_string) {
            val_field
        } else {
            continue;
        };
        let trimmed = raw_val.trim();
        if trimmed.starts_with('$') && !trimmed.contains(' ') {
            let var_name = trimmed
                .trim_start_matches('$')
                .trim_matches(|c| c == '{' || c == '}');
            if is_sensitive_key(&key) || is_sensitive_key(var_name) {
                ir.secrets_referenced.insert(var_name.to_string());
                map.insert(key, EnvValue::SecretRef(var_name.to_string()));
            } else {
                map.insert(key, EnvValue::Expression(raw_val));
            }
        } else {
            map.insert(key, EnvValue::Literal(raw_val));
        }
    }
    map
}

fn parse_gitlab_services(node: Option<&Yaml>, ir: &mut PipelineIr) -> Vec<Service> {
    let mut out = Vec::new();
    let Some(arr) = node.and_then(yaml_array) else {
        return out;
    };
    for (idx, item) in arr.iter().enumerate() {
        if let Some(img) = yaml_scalar_to_string(item) {
            let svc_name = derive_service_name(&img, idx);
            out.push(Service {
                name: svc_name,
                image: img,
                ports: Vec::new(),
                env: IndexMap::new(),
                command: Vec::new(),
            });
        } else if let Some(img) = yaml_get(item, "name").and_then(yaml_scalar_to_string) {
            let svc_name = yaml_get(item, "alias")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| derive_service_name(&img, idx));
            let env = parse_gitlab_vars(yaml_get(item, "variables"), ir);
            let command = yaml_get(item, "command")
                .map(yaml_string_list)
                .unwrap_or_default();
            out.push(Service {
                name: sanitize_id(&svc_name),
                image: img,
                ports: Vec::new(),
                env,
                command,
            });
        }
    }
    out
}

fn derive_service_name(image: &str, idx: usize) -> String {
    let base = image
        .split('@')
        .next()
        .unwrap_or(image)
        .split(':')
        .next()
        .unwrap_or(image)
        .rsplit('/')
        .next()
        .unwrap_or("service");
    let clean = sanitize_id(base);
    if clean.is_empty() {
        format!("service_{}", idx)
    } else {
        clean
    }
}

fn parse_gitlab_cache(node: &Yaml, line: Option<usize>) -> Vec<CacheConfig> {
    let mut out = Vec::new();
    let items: Vec<&Yaml> = match node {
        Yaml::Array(arr) => arr.iter().collect(),
        Yaml::Hash(_) => vec![node],
        _ => return out,
    };
    for item in items {
        let key = if let Some(k_node) = yaml_get(item, "key") {
            if let Some(s) = yaml_scalar_to_string(k_node) {
                s
            } else if let Some(files) = yaml_get(k_node, "files").map(yaml_string_list) {
                let prefix = yaml_get(k_node, "prefix")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "cache".to_string());
                format!("{}-{}", prefix, files.join("-"))
            } else {
                "default-cache".to_string()
            }
        } else {
            "default-cache".to_string()
        };
        let paths = yaml_get(item, "paths")
            .map(yaml_string_list)
            .unwrap_or_default();
        let policy = yaml_get(item, "policy").and_then(yaml_scalar_to_string);
        if !paths.is_empty() {
            out.push(CacheConfig {
                key,
                restore_keys: Vec::new(),
                paths,
                policy,
                source_line: line,
            });
        }
    }
    out
}

fn parse_gitlab_artifacts(node: &Yaml, job_id: &str, line: Option<usize>) -> Option<ArtifactConfig> {
    let name = yaml_get(node, "name")
        .and_then(yaml_scalar_to_string)
        .unwrap_or_else(|| format!("{}-artifacts", job_id));
    let paths = yaml_get(node, "paths")
        .map(yaml_string_list)
        .unwrap_or_default();
    let expire_in = yaml_get(node, "expire_in").and_then(yaml_scalar_to_string);
    let retention_days = expire_in.as_deref().and_then(parse_expire_in_days);
    let mut reports = IndexMap::new();
    if let Some(rep_hash) = yaml_get(node, "reports").and_then(yaml_hash) {
        for (rk, rv) in rep_hash {
            if let Some(rk_s) = yaml_scalar_to_string(rk) {
                let r_paths = yaml_string_list(rv);
                if !r_paths.is_empty() {
                    reports.insert(rk_s, r_paths);
                }
            }
        }
    }
    if paths.is_empty() && reports.is_empty() {
        return None;
    }
    Some(ArtifactConfig {
        name,
        paths,
        retention_days,
        expire_in,
        reports,
        source_line: line,
    })
}

fn parse_expire_in_days(s: &str) -> Option<u32> {
    let lower = s.trim().to_ascii_lowercase();
    let parts: Vec<&str> = lower.split_whitespace().collect();
    if parts.len() == 2 {
        let num = parts[0].parse::<u32>().ok()?;
        return match parts[1] {
            "day" | "days" | "d" => Some(num),
            "week" | "weeks" | "w" => Some(num.saturating_mul(7)),
            "month" | "months" => Some(num.saturating_mul(30)),
            "hour" | "hours" | "h" => Some((num / 24).max(1)),
            _ => None,
        };
    }
    if let Some(d) = lower.strip_suffix('d') {
        return d.parse::<u32>().ok();
    }
    if let Some(w) = lower.strip_suffix('w') {
        return w.parse::<u32>().ok().map(|n| n.saturating_mul(7));
    }
    None
}

fn parse_timeout_minutes(s: &str) -> Option<u32> {
    let lower = s.trim().to_ascii_lowercase();
    if let Ok(n) = lower.parse::<u32>() {
        return Some(n);
    }
    let mut total = 0u32;
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    let mut i = 0;
    while i < tokens.len() {
        let tok = tokens[i];
        if let Some(h) = tok.strip_suffix('h') {
            if let Ok(n) = h.parse::<u32>() {
                total = total.saturating_add(n.saturating_mul(60));
                i += 1;
                continue;
            }
        }
        if let Some(m) = tok.strip_suffix('m') {
            if let Ok(n) = m.parse::<u32>() {
                total = total.saturating_add(n);
                i += 1;
                continue;
            }
        }
        if let Ok(n) = tok.parse::<u32>() {
            if i + 1 < tokens.len() {
                let unit = tokens[i + 1];
                if unit.starts_with("hour") || unit == "h" {
                    total = total.saturating_add(n.saturating_mul(60));
                    i += 2;
                    continue;
                }
                if unit.starts_with("min") || unit == "m" {
                    total = total.saturating_add(n);
                    i += 2;
                    continue;
                }
            }
        }
        i += 1;
    }
    if total > 0 {
        Some(total)
    } else {
        None
    }
}

fn parse_gitlab_includes(node: &Yaml, line_index: &LineIndex, ir: &mut PipelineIr) {
    let items: Vec<&Yaml> = match node {
        Yaml::Array(arr) => arr.iter().collect(),
        other => vec![other],
    };
    for (idx, item) in items.iter().enumerate() {
        if let Some(s) = yaml_scalar_to_string(item) {
            let line = line_index
                .find_substring(&s, 1)
                .or_else(|| line_index.find_key("include", 1));
            let kind = if s.starts_with("http://") || s.starts_with("https://") {
                "remote"
            } else {
                "local"
            };
            ir.includes.push(IncludeRef {
                kind: kind.to_string(),
                reference: s,
                source_line: line,
                source_path: format!("include[{}]", idx),
            });
        } else if let Some(h) = yaml_hash(item) {
            for kind_key in ["local", "remote", "template", "component", "project"] {
                if let Some(val) = h
                    .get(&Yaml::String(kind_key.to_string()))
                    .and_then(yaml_scalar_to_string)
                {
                    let line = line_index
                        .find_substring(&val, 1)
                        .or_else(|| line_index.find_key("include", 1));
                    ir.includes.push(IncludeRef {
                        kind: kind_key.to_string(),
                        reference: val,
                        source_line: line,
                        source_path: format!("include[{}].{}", idx, kind_key),
                    });
                    break;
                }
            }
        }
    }
}

fn parse_gitlab_workflow_triggers(doc: &Yaml, ir: &mut PipelineIr) {
    let mut saw_push = false;
    let mut saw_mr = false;
    let mut saw_schedule = false;
    let mut saw_manual = false;
    let mut push_branches = Vec::new();

    if let Some(rules) = yaml_get(doc, "workflow")
        .and_then(|w| yaml_get(w, "rules"))
        .and_then(yaml_array)
    {
        for rule in rules {
            let when = yaml_get(rule, "when").and_then(yaml_scalar_to_string);
            if when.as_deref() == Some("never") {
                continue;
            }
            if let Some(cond) = yaml_get(rule, "if").and_then(yaml_scalar_to_string) {
                if cond.contains("merge_request_event") {
                    saw_mr = true;
                }
                if cond.contains("schedule") {
                    saw_schedule = true;
                }
                if cond.contains("\"web\"") || cond.contains("'web'") {
                    saw_manual = true;
                }
                if cond.contains("CI_COMMIT_BRANCH") || cond.contains("push") {
                    saw_push = true;
                    if cond.contains("\"main\"") || cond.contains("'main'") || cond.contains("CI_DEFAULT_BRANCH") {
                        if !push_branches.contains(&"main".to_string()) {
                            push_branches.push("main".to_string());
                        }
                    }
                }
            }
        }
    }

    if !saw_push && !saw_mr && !saw_schedule && !saw_manual {
        // Default GitLab pipeline runs on push and merge requests
        ir.triggers.push(Trigger::Push {
            branches: Vec::new(),
            branches_ignore: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            paths_ignore: Vec::new(),
        });
        ir.triggers.push(Trigger::PullRequest {
            branches: Vec::new(),
            paths: Vec::new(),
            types: Vec::new(),
        });
    } else {
        if saw_push {
            ir.triggers.push(Trigger::Push {
                branches: push_branches,
                branches_ignore: Vec::new(),
                tags: Vec::new(),
                paths: Vec::new(),
                paths_ignore: Vec::new(),
            });
        }
        if saw_mr {
            ir.triggers.push(Trigger::PullRequest {
                branches: Vec::new(),
                paths: Vec::new(),
                types: Vec::new(),
            });
        }
        if saw_schedule {
            ir.triggers.push(Trigger::Schedule {
                crons: vec!["0 2 * * *".to_string()],
            });
        }
        if saw_manual {
            ir.triggers.push(Trigger::Manual {
                inputs: IndexMap::new(),
            });
        }
    }
}

fn parse_parallel_matrix(job_node: &Yaml) -> Option<MatrixStrategy> {
    let parallel = yaml_get(job_node, "parallel")?;
    let matrix_arr = yaml_get(parallel, "matrix").and_then(yaml_array)?;
    let mut strategy = MatrixStrategy::default();
    for item in matrix_arr {
        let Some(h) = yaml_hash(item) else {
            continue;
        };
        for (k, v) in h {
            let Some(key) = yaml_scalar_to_string(k) else {
                continue;
            };
            let vals = yaml_string_list(v);
            if !vals.is_empty() {
                let entry = strategy.dimensions.entry(key).or_default();
                for val in vals {
                    if !entry.contains(&val) {
                        entry.push(val);
                    }
                }
            }
        }
    }
    if strategy.dimensions.is_empty() {
        None
    } else {
        Some(strategy)
    }
}

/// Merge hidden template hashes referenced via `extends:`.
fn resolve_extends<'a>(
    job_node: &'a Yaml,
    templates: &HashMap<String, &'a Yaml>,
) -> yaml_rust2::yaml::Hash {
    let mut merged = yaml_rust2::yaml::Hash::new();
    if let Some(ext_node) = yaml_get(job_node, "extends") {
        let ext_names = yaml_string_list(ext_node);
        for name in ext_names {
            if let Some(tpl) = templates.get(&name) {
                if let Some(tpl_hash) = yaml_hash(tpl) {
                    for (k, v) in tpl_hash {
                        merged.insert(k.clone(), v.clone());
                    }
                }
            }
        }
    }
    if let Some(jh) = yaml_hash(job_node) {
        for (k, v) in jh {
            merged.insert(k.clone(), v.clone());
        }
    }
    merged
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let doc = &parsed.doc;
    let line_index = &parsed.line_index;
    let root = yaml_hash(doc)
        .ok_or_else(|| "Expected top-level YAML mapping for GitLab CI configuration".to_string())?;

    let mut ir = PipelineIr::new(Platform::GitlabCi);
    let diagnostics: Vec<Diagnostic> = Vec::new();

    // Top-level stages
    if let Some(stages_node) = yaml_get(doc, "stages") {
        ir.stages = yaml_string_list(stages_node);
    }

    // Default block or top-level defaults
    let default_node = yaml_get(doc, "default");
    ir.default_image = default_node
        .and_then(|d| yaml_get(d, "image"))
        .or_else(|| yaml_get(doc, "image"))
        .and_then(parse_gitlab_image);

    ir.default_services = parse_gitlab_services(
        default_node
            .and_then(|d| yaml_get(d, "services"))
            .or_else(|| yaml_get(doc, "services")),
        &mut ir,
    );

    ir.default_before_script = default_node
        .and_then(|d| yaml_get(d, "before_script"))
        .or_else(|| yaml_get(doc, "before_script"))
        .map(yaml_string_list)
        .unwrap_or_default();

    ir.default_after_script = default_node
        .and_then(|d| yaml_get(d, "after_script"))
        .or_else(|| yaml_get(doc, "after_script"))
        .map(yaml_string_list)
        .unwrap_or_default();

    if let Some(cache_node) = default_node
        .and_then(|d| yaml_get(d, "cache"))
        .or_else(|| yaml_get(doc, "cache"))
    {
        let caches = parse_gitlab_cache(cache_node, line_index.find_key("cache", 1));
        ir.default_cache = caches.into_iter().next();
    }

    // Top-level variables
    ir.env = parse_gitlab_vars(yaml_get(doc, "variables"), &mut ir);

    // Top-level includes
    if let Some(inc_node) = yaml_get(doc, "include") {
        parse_gitlab_includes(inc_node, line_index, &mut ir);
    }

    // Workflow triggers
    parse_gitlab_workflow_triggers(doc, &mut ir);

    // Collect hidden templates (`.foo`)
    let mut templates: HashMap<String, &Yaml> = HashMap::new();
    for (k, v) in root {
        if let Some(key) = yaml_scalar_to_string(k) {
            if key.starts_with('.') && yaml_hash(v).is_some() {
                templates.insert(key, v);
            }
        }
    }

    // Parse real jobs
    let mut job_explicit_needs: HashMap<String, bool> = HashMap::new();
    for (k, v) in root {
        let Some(orig_name) = yaml_scalar_to_string(k) else {
            continue;
        };
        if orig_name.starts_with('.') || GITLAB_RESERVED_KEYS.contains(&orig_name.as_str()) {
            continue;
        }
        if yaml_hash(v).is_none() {
            continue;
        }

        let merged_hash = resolve_extends(v, &templates);
        let job_node = Yaml::Hash(merged_hash);

        let job_id = sanitize_id(&orig_name);
        let job_line = line_index.find_key(&orig_name, 1);
        let mut job = Job::new(job_id.clone(), orig_name.clone());
        job.source_line = job_line;
        job.name = Some(orig_name.clone());

        let stage = yaml_get(&job_node, "stage")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_else(|| "test".to_string());
        job.stage = Some(stage.clone());
        if !ir.stages.contains(&stage) {
            ir.stages.push(stage);
        }

        // Explicit needs
        if let Some(needs_node) = yaml_get(&job_node, "needs") {
            let mut needs = Vec::new();
            match needs_node {
                Yaml::Array(arr) => {
                    for item in arr {
                        if let Some(s) = yaml_scalar_to_string(item) {
                            needs.push(sanitize_id(&s));
                        } else if let Some(j) =
                            yaml_get(item, "job").and_then(yaml_scalar_to_string)
                        {
                            needs.push(sanitize_id(&j));
                        }
                    }
                }
                other => {
                    if let Some(s) = yaml_scalar_to_string(other) {
                        needs.push(sanitize_id(&s));
                    }
                }
            }
            job.needs = needs;
            job_explicit_needs.insert(job_id.clone(), true);
        } else {
            job_explicit_needs.insert(job_id.clone(), false);
        }

        // Image & services
        job.container_image = yaml_get(&job_node, "image")
            .and_then(parse_gitlab_image)
            .or_else(|| ir.default_image.clone());

        let job_svcs = parse_gitlab_services(yaml_get(&job_node, "services"), &mut ir);
        job.services = if !job_svcs.is_empty() {
            job_svcs
        } else {
            ir.default_services.clone()
        };

        // Runner tags
        job.runs_on = yaml_get(&job_node, "tags")
            .map(yaml_string_list)
            .unwrap_or_default();

        // Job variables
        job.env = parse_gitlab_vars(yaml_get(&job_node, "variables"), &mut ir);

        // Resource group -> concurrency
        if let Some(rg) = yaml_get(&job_node, "resource_group").and_then(yaml_scalar_to_string) {
            job.concurrency = Some(Concurrency {
                group: rg,
                cancel_in_progress: false,
            });
        }

        // Allow failure & timeout
        job.continue_on_error = yaml_get(&job_node, "allow_failure")
            .and_then(yaml_bool)
            .unwrap_or(false);
        job.timeout_minutes = yaml_get(&job_node, "timeout")
            .and_then(yaml_scalar_to_string)
            .and_then(|t| parse_timeout_minutes(&t));

        // When: manual
        if let Some(when_str) = yaml_get(&job_node, "when").and_then(yaml_scalar_to_string) {
            if when_str.trim().eq_ignore_ascii_case("manual") {
                job.manual_approval = true;
            }
        }

        // Rules
        if let Some(rules_arr) = yaml_get(&job_node, "rules").and_then(yaml_array) {
            for r in rules_arr {
                let expr = yaml_get(r, "if").and_then(yaml_scalar_to_string);
                let when = yaml_get(r, "when").and_then(yaml_scalar_to_string);
                let allow_failure = yaml_get(r, "allow_failure").and_then(yaml_bool);
                if when.as_deref() == Some("manual") {
                    job.manual_approval = true;
                }
                if job.condition.is_none() && when.as_deref() != Some("never") {
                    if let Some(ref e) = expr {
                        job.condition = Some(e.clone());
                    }
                }
                job.condition_rules.push(ConditionRule {
                    expr,
                    when,
                    allow_failure,
                });
            }
        } else if let Some(only_node) = yaml_get(&job_node, "only") {
            let refs = yaml_string_list(only_node);
            if let Some(first) = refs.first() {
                if first == "tags" {
                    job.condition = Some("$CI_COMMIT_TAG".to_string());
                } else if first == "merge_requests" {
                    job.condition =
                        Some("$CI_PIPELINE_SOURCE == \"merge_request_event\"".to_string());
                } else if first == "schedules" {
                    job.condition = Some("$CI_PIPELINE_SOURCE == \"schedule\"".to_string());
                } else {
                    job.condition = Some(format!("$CI_COMMIT_BRANCH == \"{}\"", first));
                }
            }
        }

        // Environment
        if let Some(env_node) = yaml_get(&job_node, "environment") {
            let env_line = line_index.find_key("environment", job_line.unwrap_or(1));
            if let Some(name) = yaml_scalar_to_string(env_node) {
                job.environment = Some(EnvironmentConfig {
                    name,
                    url: None,
                    source_line: env_line,
                });
            } else if let Some(name) = yaml_get(env_node, "name").and_then(yaml_scalar_to_string) {
                let url = yaml_get(env_node, "url").and_then(yaml_scalar_to_string);
                job.environment = Some(EnvironmentConfig {
                    name,
                    url,
                    source_line: env_line,
                });
            }
        }

        // Parallel matrix
        job.matrix = parse_parallel_matrix(&job_node);

        // Cache
        if let Some(cache_node) = yaml_get(&job_node, "cache") {
            job.caches = parse_gitlab_cache(
                cache_node,
                line_index.find_key("cache", job_line.unwrap_or(1)),
            );
        } else if let Some(ref def_cache) = ir.default_cache {
            job.caches.push(def_cache.clone());
        }

        // Artifacts
        if let Some(art_node) = yaml_get(&job_node, "artifacts") {
            if let Some(art) = parse_gitlab_artifacts(
                art_node,
                &job.id,
                line_index.find_key("artifacts", job_line.unwrap_or(1)),
            ) {
                job.artifacts_upload.push(art);
            }
        }

        // Scripts -> Steps (before_script + script + after_script)
        let before_cmds = yaml_get(&job_node, "before_script")
            .map(yaml_string_list)
            .unwrap_or_else(|| ir.default_before_script.clone());
        let main_cmds = yaml_get(&job_node, "script")
            .map(yaml_string_list)
            .unwrap_or_default();
        let after_cmds = yaml_get(&job_node, "after_script")
            .map(yaml_string_list)
            .unwrap_or_else(|| ir.default_after_script.clone());

        if !before_cmds.is_empty() {
            let mut s = Step::new(StepKind::Run {
                commands: before_cmds,
                shell: None,
            });
            s.name = Some("Before script".to_string());
            s.source_line = line_index.find_key("before_script", job_line.unwrap_or(1));
            job.steps.push(s);
        }
        if !main_cmds.is_empty() {
            let mut s = Step::new(StepKind::Run {
                commands: main_cmds,
                shell: None,
            });
            s.name = Some(format!("Run {}", orig_name));
            s.source_line = line_index.find_key("script", job_line.unwrap_or(1));
            job.steps.push(s);
        }
        if !after_cmds.is_empty() {
            let mut s = Step::new(StepKind::Run {
                commands: after_cmds,
                shell: None,
            });
            s.name = Some("After script".to_string());
            s.source_line = line_index.find_key("after_script", job_line.unwrap_or(1));
            s.continue_on_error = true;
            job.steps.push(s);
        }

        ir.jobs.push(job);
    }

    if ir.jobs.is_empty() {
        return Err("No GitLab CI jobs found in YAML document".to_string());
    }

    // Resolve implicit stage-based DAG dependencies for jobs without explicit `needs:`
    let mut stage_jobs: HashMap<String, Vec<String>> = HashMap::new();
    for j in &ir.jobs {
        if let Some(ref st) = j.stage {
            stage_jobs.entry(st.clone()).or_default().push(j.id.clone());
        }
    }
    let stages_order = ir.stages.clone();
    for job in &mut ir.jobs {
        if *job_explicit_needs.get(&job.id).unwrap_or(&false) {
            continue;
        }
        let Some(ref st) = job.stage else {
            continue;
        };
        let Some(pos) = stages_order.iter().position(|s| s == st) else {
            continue;
        };
        // Find nearest preceding stage that actually has jobs
        for prev_idx in (0..pos).rev() {
            if let Some(prev_jobs) = stage_jobs.get(&stages_order[prev_idx]) {
                if !prev_jobs.is_empty() {
                    job.needs = prev_jobs.clone();
                    break;
                }
            }
        }
    }

    Ok(ParseOutput { ir, diagnostics })
}
