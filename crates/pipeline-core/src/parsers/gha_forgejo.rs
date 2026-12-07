use indexmap::IndexMap;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, ArtifactConfig, ArtifactDownload, CacheConfig, Concurrency, EnvironmentConfig,
    EnvValue, IncludeRef, Job, ManualInput, MatrixStrategy, Permissions, PinState, PipelineIr,
    Service, Step, StepKind, Trigger,
};
use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::parsers::ParseOutput;
use crate::secrets::extract_gha_secret_refs;
use crate::yaml_safe::{
    yaml_array, yaml_bool, yaml_get, yaml_hash, yaml_scalar_to_string, yaml_string_list, yaml_u32,
    LineIndex, ParsedYaml,
};

fn parse_env_value(raw: String, ir: &mut PipelineIr) -> EnvValue {
    let trimmed = raw.trim();
    extract_gha_secret_refs(trimmed, &mut ir.secrets_referenced);
    if let Some(inner) = trimmed
        .strip_prefix("${{")
        .and_then(|s| s.strip_suffix("}}"))
        .map(|s| s.trim())
    {
        if let Some(secret_name) = inner.strip_prefix("secrets.") {
            let name = secret_name.trim().to_string();
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                ir.secrets_referenced.insert(name.clone());
                return EnvValue::SecretRef(name);
            }
        }
        return EnvValue::Expression(trimmed.to_string());
    }
    if trimmed.contains("${{") {
        return EnvValue::Expression(raw);
    }
    EnvValue::Literal(raw)
}

fn parse_env_map(node: Option<&Yaml>, ir: &mut PipelineIr) -> IndexMap<String, EnvValue> {
    let mut map = IndexMap::new();
    let Some(h) = node.and_then(yaml_hash) else {
        return map;
    };
    for (k, v) in h {
        if let Some(key) = yaml_scalar_to_string(k) {
            let val = yaml_scalar_to_string(v).unwrap_or_default();
            map.insert(key, parse_env_value(val, ir));
        }
    }
    map
}

fn parse_permissions(node: &Yaml) -> Option<Permissions> {
    if let Some(s) = yaml_scalar_to_string(node) {
        return match s.trim().to_ascii_lowercase().as_str() {
            "read-all" => Some(Permissions::ReadAll),
            "write-all" => Some(Permissions::WriteAll),
            _ => None,
        };
    }
    if let Some(h) = yaml_hash(node) {
        if h.is_empty() {
            return Some(Permissions::None);
        }
        let mut scopes = IndexMap::new();
        for (k, v) in h {
            if let (Some(sk), Some(sv)) = (yaml_scalar_to_string(k), yaml_scalar_to_string(v)) {
                scopes.insert(sk, sv);
            }
        }
        return Some(Permissions::Scopes(scopes));
    }
    None
}

fn parse_concurrency(node: &Yaml) -> Option<Concurrency> {
    if let Some(group) = yaml_scalar_to_string(node) {
        return Some(Concurrency {
            group,
            cancel_in_progress: false,
        });
    }
    let h = yaml_hash(node)?;
    let group = h
        .get(&Yaml::String("group".to_string()))
        .and_then(yaml_scalar_to_string)?;
    let cancel_in_progress = h
        .get(&Yaml::String("cancel-in-progress".to_string()))
        .and_then(yaml_bool)
        .unwrap_or(false);
    Some(Concurrency {
        group,
        cancel_in_progress,
    })
}

fn parse_triggers(on_node: &Yaml, ir: &mut PipelineIr) {
    match on_node {
        Yaml::String(event) => push_simple_trigger(event, ir),
        Yaml::Array(events) => {
            for item in events {
                if let Some(event) = yaml_scalar_to_string(item) {
                    push_simple_trigger(&event, ir);
                }
            }
        }
        Yaml::Hash(map) => {
            for (k, v) in map {
                let Some(event) = yaml_scalar_to_string(k) else {
                    continue;
                };
                match event.as_str() {
                    "push" => {
                        let branches = yaml_get(v, "branches")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        let branches_ignore = yaml_get(v, "branches-ignore")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        let tags = yaml_get(v, "tags")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        let paths = yaml_get(v, "paths")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        let paths_ignore = yaml_get(v, "paths-ignore")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        ir.triggers.push(Trigger::Push {
                            branches,
                            branches_ignore,
                            tags,
                            paths,
                            paths_ignore,
                        });
                    }
                    "pull_request" | "pull_request_target" => {
                        let branches = yaml_get(v, "branches")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        let paths = yaml_get(v, "paths")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        let types = yaml_get(v, "types")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        ir.triggers.push(Trigger::PullRequest {
                            branches,
                            paths,
                            types,
                        });
                    }
                    "schedule" => {
                        let mut crons = Vec::new();
                        if let Some(arr) = yaml_array(v) {
                            for item in arr {
                                if let Some(cron) =
                                    yaml_get(item, "cron").and_then(yaml_scalar_to_string)
                                {
                                    crons.push(cron);
                                }
                            }
                        }
                        ir.triggers.push(Trigger::Schedule { crons });
                    }
                    "workflow_dispatch" => {
                        let mut inputs = IndexMap::new();
                        if let Some(in_map) = yaml_get(v, "inputs").and_then(yaml_hash) {
                            for (ik, iv) in in_map {
                                if let Some(name) = yaml_scalar_to_string(ik) {
                                    inputs.insert(
                                        name,
                                        ManualInput {
                                            description: yaml_get(iv, "description")
                                                .and_then(yaml_scalar_to_string),
                                            required: yaml_get(iv, "required")
                                                .and_then(yaml_bool)
                                                .unwrap_or(false),
                                            default_value: yaml_get(iv, "default")
                                                .and_then(yaml_scalar_to_string),
                                            input_type: yaml_get(iv, "type")
                                                .and_then(yaml_scalar_to_string),
                                        },
                                    );
                                }
                            }
                        }
                        ir.triggers.push(Trigger::Manual { inputs });
                    }
                    "workflow_call" => {
                        ir.triggers.push(Trigger::WorkflowCall);
                    }
                    other => {
                        ir.triggers.push(Trigger::Custom {
                            name: other.to_string(),
                        });
                    }
                }
            }
        }
        _ => {}
    }
}

fn push_simple_trigger(event: &str, ir: &mut PipelineIr) {
    match event.trim() {
        "push" => ir.triggers.push(Trigger::Push {
            branches: Vec::new(),
            branches_ignore: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            paths_ignore: Vec::new(),
        }),
        "pull_request" | "pull_request_target" => ir.triggers.push(Trigger::PullRequest {
            branches: Vec::new(),
            paths: Vec::new(),
            types: Vec::new(),
        }),
        "workflow_dispatch" => ir.triggers.push(Trigger::Manual {
            inputs: IndexMap::new(),
        }),
        "workflow_call" => ir.triggers.push(Trigger::WorkflowCall),
        other => ir.triggers.push(Trigger::Custom {
            name: other.to_string(),
        }),
    }
}

fn parse_services(node: Option<&Yaml>, ir: &mut PipelineIr) -> Vec<Service> {
    let mut services = Vec::new();
    let Some(h) = node.and_then(yaml_hash) else {
        return services;
    };
    for (k, v) in h {
        let Some(name) = yaml_scalar_to_string(k) else {
            continue;
        };
        let image = yaml_get(v, "image")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_default();
        let ports = yaml_get(v, "ports")
            .map(yaml_string_list)
            .unwrap_or_default();
        let env = parse_env_map(yaml_get(v, "env"), ir);
        services.push(Service {
            name,
            image,
            ports,
            env,
            command: Vec::new(),
        });
    }
    services
}

fn parse_matrix(strategy_node: &Yaml) -> Option<MatrixStrategy> {
    let matrix_node = yaml_get(strategy_node, "matrix")?;
    let h = yaml_hash(matrix_node)?;
    let mut strategy = MatrixStrategy {
        fail_fast: yaml_get(strategy_node, "fail-fast").and_then(yaml_bool),
        max_parallel: yaml_get(strategy_node, "max-parallel").and_then(yaml_u32),
        ..Default::default()
    };

    for (k, v) in h {
        let Some(key) = yaml_scalar_to_string(k) else {
            continue;
        };
        if key == "include" {
            if let Some(arr) = yaml_array(v) {
                for item in arr {
                    if let Some(mh) = yaml_hash(item) {
                        let mut entry = IndexMap::new();
                        for (mk, mv) in mh {
                            if let (Some(k_s), Some(v_s)) =
                                (yaml_scalar_to_string(mk), yaml_scalar_to_string(mv))
                            {
                                entry.insert(k_s, v_s);
                            }
                        }
                        if !entry.is_empty() {
                            strategy.include.push(entry);
                        }
                    }
                }
            }
        } else if key == "exclude" {
            if let Some(arr) = yaml_array(v) {
                for item in arr {
                    if let Some(mh) = yaml_hash(item) {
                        let mut entry = IndexMap::new();
                        for (mk, mv) in mh {
                            if let (Some(k_s), Some(v_s)) =
                                (yaml_scalar_to_string(mk), yaml_scalar_to_string(mv))
                            {
                                entry.insert(k_s, v_s);
                            }
                        }
                        if !entry.is_empty() {
                            strategy.exclude.push(entry);
                        }
                    }
                }
            }
        } else {
            let vals = yaml_string_list(v);
            if !vals.is_empty() {
                strategy.dimensions.insert(key, vals);
            }
        }
    }
    if strategy.dimensions.is_empty() && strategy.include.is_empty() {
        None
    } else {
        Some(strategy)
    }
}

fn parse_environment(node: &Yaml, line_index: &LineIndex, job_line: usize) -> Option<EnvironmentConfig> {
    if let Some(name) = yaml_scalar_to_string(node) {
        let line = line_index.find_key("environment", job_line);
        return Some(EnvironmentConfig {
            name,
            url: None,
            source_line: line,
        });
    }
    if let Some(name) = yaml_get(node, "name").and_then(yaml_scalar_to_string) {
        let url = yaml_get(node, "url").and_then(yaml_scalar_to_string);
        let line = line_index.find_key("environment", job_line);
        return Some(EnvironmentConfig {
            name,
            url,
            source_line: line,
        });
    }
    None
}

fn parse_step(
    step_node: &Yaml,
    ir: &mut PipelineIr,
    line_index: &LineIndex,
    search_from: usize,
) -> Option<Step> {
    let name = yaml_get(step_node, "name").and_then(yaml_scalar_to_string);
    let id = yaml_get(step_node, "id").and_then(yaml_scalar_to_string);
    let env = parse_env_map(yaml_get(step_node, "env"), ir);
    let working_directory =
        yaml_get(step_node, "working-directory").and_then(yaml_scalar_to_string);
    let condition = yaml_get(step_node, "if").and_then(yaml_scalar_to_string);
    let continue_on_error = yaml_get(step_node, "continue-on-error")
        .and_then(yaml_bool)
        .unwrap_or(false);
    let timeout_minutes = yaml_get(step_node, "timeout-minutes").and_then(yaml_u32);
    let shell = yaml_get(step_node, "shell").and_then(yaml_scalar_to_string);

    let step_line = name
        .as_deref()
        .and_then(|n| line_index.find_substring(n, search_from))
        .or_else(|| {
            yaml_get(step_node, "uses")
                .and_then(yaml_scalar_to_string)
                .and_then(|u| line_index.find_substring(&u, search_from))
        })
        .or_else(|| line_index.find_key("run", search_from));

    let kind = if let Some(uses_raw) = yaml_get(step_node, "uses").and_then(yaml_scalar_to_string) {
        let with = parse_env_map(yaml_get(step_node, "with"), ir);
        let pin_state = PinState::classify(&uses_raw);
        let base_action = uses_raw
            .split('@')
            .next()
            .unwrap_or(&uses_raw)
            .to_ascii_lowercase();

        if base_action == "actions/checkout" || base_action.ends_with("/checkout") {
            let fetch_depth = with.get("fetch-depth").map(|v| v.as_raw_str().to_string());
            StepKind::Checkout {
                fetch_depth,
                raw_ref: Some(uses_raw),
                pin_state: Some(pin_state),
            }
        } else if base_action == "actions/cache"
            || base_action == "actions/cache/restore"
            || base_action == "actions/cache/save"
        {
            let key = with
                .get("key")
                .map(|v| v.as_raw_str().to_string())
                .unwrap_or_else(|| "default-cache".to_string());
            let paths = with
                .get("path")
                .map(|v| {
                    v.as_raw_str()
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let restore_keys = with
                .get("restore-keys")
                .map(|v| {
                    v.as_raw_str()
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let policy = if base_action.ends_with("/restore") {
                Some("pull".to_string())
            } else if base_action.ends_with("/save") {
                Some("push".to_string())
            } else {
                Some("pull-push".to_string())
            };
            StepKind::Cache(CacheConfig {
                key,
                restore_keys,
                paths,
                policy,
                source_line: step_line,
            })
        } else if base_action == "actions/upload-artifact" {
            let art_name = with
                .get("name")
                .map(|v| v.as_raw_str().to_string())
                .unwrap_or_else(|| "artifacts".to_string());
            let paths = with
                .get("path")
                .map(|v| {
                    v.as_raw_str()
                        .lines()
                        .map(|l| l.trim().to_string())
                        .filter(|l| !l.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let retention_days = with
                .get("retention-days")
                .and_then(|v| v.as_raw_str().trim().parse::<u32>().ok());
            StepKind::ArtifactUpload(ArtifactConfig {
                name: art_name,
                paths,
                retention_days,
                expire_in: retention_days.map(|d| format!("{} days", d)),
                reports: IndexMap::new(),
                source_line: step_line,
            })
        } else if base_action == "actions/download-artifact" {
            let art_name = with.get("name").map(|v| v.as_raw_str().to_string());
            let path = with.get("path").map(|v| v.as_raw_str().to_string());
            StepKind::ArtifactDownload(ArtifactDownload {
                name: art_name,
                path,
                source_line: step_line,
            })
        } else {
            StepKind::Action {
                reference: uses_raw,
                pin_state,
                with,
            }
        }
    } else if let Some(run_raw) = yaml_get(step_node, "run").and_then(yaml_scalar_to_string) {
        let commands: Vec<String> = run_raw
            .lines()
            .map(|l| l.trim_end().to_string())
            .filter(|l| !l.trim().is_empty())
            .collect();
        StepKind::Run { commands, shell }
    } else {
        return None;
    };

    Some(Step {
        id,
        name,
        kind,
        image: None,
        env,
        working_directory,
        condition,
        continue_on_error,
        timeout_minutes,
        source_line: step_line,
    })
}

pub fn parse(platform: Platform, parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let doc = &parsed.doc;
    let line_index = &parsed.line_index;
    if yaml_hash(doc).is_none() {
        return Err("Expected top-level YAML mapping for Actions workflow".to_string());
    }

    let mut ir = PipelineIr::new(platform);
    let mut diagnostics = Vec::new();

    ir.name = yaml_get(doc, "name").and_then(yaml_scalar_to_string);

    if let Some(on_node) = yaml_get(doc, "on") {
        parse_triggers(on_node, &mut ir);
    }

    if let Some(perm_node) = yaml_get(doc, "permissions") {
        ir.permissions = parse_permissions(perm_node);
    }

    if let Some(conc_node) = yaml_get(doc, "concurrency") {
        ir.concurrency = parse_concurrency(conc_node);
    }

    ir.env = parse_env_map(yaml_get(doc, "env"), &mut ir);

    let jobs_node = yaml_get(doc, "jobs")
        .and_then(yaml_hash)
        .ok_or_else(|| "Missing required top-level 'jobs' mapping in Actions workflow".to_string())?;

    if jobs_node.is_empty() {
        return Err("Top-level 'jobs' mapping cannot be empty".to_string());
    }

    for (jk, jv) in jobs_node {
        let Some(orig_id) = yaml_scalar_to_string(jk) else {
            continue;
        };
        let job_id = sanitize_id(&orig_id);
        let job_line = line_index.find_key(&orig_id, 1);
        let mut job = Job::new(job_id.clone(), orig_id.clone());
        job.source_line = job_line;
        job.name = yaml_get(jv, "name").and_then(yaml_scalar_to_string);
        job.needs = yaml_get(jv, "needs")
            .map(|n| {
                yaml_string_list(n)
                    .into_iter()
                    .map(|dep| sanitize_id(&dep))
                    .collect()
            })
            .unwrap_or_default();
        job.runs_on = yaml_get(jv, "runs-on")
            .map(yaml_string_list)
            .unwrap_or_default();

        if let Some(cont) = yaml_get(jv, "container") {
            if let Some(img) = yaml_scalar_to_string(cont) {
                job.container_image = Some(img);
            } else if let Some(img) = yaml_get(cont, "image").and_then(yaml_scalar_to_string) {
                job.container_image = Some(img);
                let cont_env = parse_env_map(yaml_get(cont, "env"), &mut ir);
                for (ek, ev) in cont_env {
                    job.env.entry(ek).or_insert(ev);
                }
            }
        }

        job.services = parse_services(yaml_get(jv, "services"), &mut ir);
        job.permissions = yaml_get(jv, "permissions").and_then(parse_permissions);
        job.concurrency = yaml_get(jv, "concurrency").and_then(parse_concurrency);
        let j_env = parse_env_map(yaml_get(jv, "env"), &mut ir);
        for (ek, ev) in j_env {
            job.env.insert(ek, ev);
        }
        job.condition = yaml_get(jv, "if").and_then(yaml_scalar_to_string);
        job.continue_on_error = yaml_get(jv, "continue-on-error")
            .and_then(yaml_bool)
            .unwrap_or(false);
        job.timeout_minutes = yaml_get(jv, "timeout-minutes").and_then(yaml_u32);

        if let Some(env_node) = yaml_get(jv, "environment") {
            job.environment = parse_environment(env_node, line_index, job_line.unwrap_or(1));
        }

        if let Some(strategy_node) = yaml_get(jv, "strategy") {
            job.matrix = parse_matrix(strategy_node);
        }

        // Reusable workflow call (`jobs.<id>.uses`)
        if let Some(reusable) = yaml_get(jv, "uses").and_then(yaml_scalar_to_string) {
            let line = line_index
                .find_substring(&reusable, job_line.unwrap_or(1))
                .or(job_line);
            job.uses_reusable_workflow = Some(reusable.clone());
            ir.includes.push(IncludeRef {
                kind: "reusable_workflow".to_string(),
                reference: reusable.clone(),
                source_line: line,
                source_path: format!("jobs.{}.uses", job.id),
            });
            // Parse any secrets passed via `secrets:`
            if let Some(sec_node) = yaml_get(jv, "secrets") {
                let _ = parse_env_map(Some(sec_node), &mut ir);
            }
        }

        // Parse steps
        if let Some(steps_arr) = yaml_get(jv, "steps").and_then(yaml_array) {
            let mut cursor = job_line.unwrap_or(1);
            for s_node in steps_arr {
                if let Some(step) = parse_step(s_node, &mut ir, line_index, cursor) {
                    if let Some(sl) = step.source_line {
                        cursor = sl;
                    }
                    // Also mirror step cache/artifact configs into job summaries for cross-platform exporters
                    match &step.kind {
                        StepKind::Cache(c) => job.caches.push(c.clone()),
                        StepKind::ArtifactUpload(a) => job.artifacts_upload.push(a.clone()),
                        StepKind::ArtifactDownload(d) => job.artifacts_download.push(d.clone()),
                        _ => {}
                    }
                    job.steps.push(step);
                }
            }
        } else if job.uses_reusable_workflow.is_none() {
            diagnostics.push(Diagnostic {
                code: "PL-PARSE-EMPTY-JOB".to_string(),
                severity: Severity::Warning,
                status: FeatureStatus::Partial,
                feature: "jobs".to_string(),
                source_line: job_line,
                source_path: format!("jobs.{}", job.id),
                message_en: format!("Job '{}' defines no steps.", job.id),
                message_de: format!("Job '{}' definiert keine Schritte.", job.id),
                manual_step_en: "Verify whether this job is intentionally empty or add steps in the target pipeline.".to_string(),
                manual_step_de: "Prüfen Sie, ob dieser Job absichtlich leer ist, oder fügen Sie Schritte in der Ziel-Pipeline hinzu.".to_string(),
            });
        }

        ir.jobs.push(job);
    }

    Ok(ParseOutput { ir, diagnostics })
}
