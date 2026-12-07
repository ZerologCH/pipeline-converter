use indexmap::IndexMap;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, CacheConfig, EnvironmentConfig, EnvValue, Job, MatrixStrategy, PipelineIr,
    Service, Step, StepKind, Trigger,
};
use crate::model::{Diagnostic, Platform};
use crate::parsers::ParseOutput;
use crate::yaml_safe::{
    yaml_array, yaml_get, yaml_hash, yaml_scalar_to_string, yaml_string_list, ParsedYaml,
};

fn parse_wp_env_or_settings(node: Option<&Yaml>, ir: &mut PipelineIr) -> IndexMap<String, EnvValue> {
    let mut map = IndexMap::new();
    let Some(h) = node.and_then(yaml_hash) else {
        return map;
    };
    for (k, v) in h {
        let Some(key) = yaml_scalar_to_string(k) else {
            continue;
        };
        if let Some(secret_name) = yaml_get(v, "from_secret").and_then(yaml_scalar_to_string) {
            ir.secrets_referenced.insert(secret_name.clone());
            map.insert(key, EnvValue::SecretRef(secret_name));
        } else if let Some(s) = yaml_scalar_to_string(v) {
            if s.contains("${") || s.starts_with('$') {
                map.insert(key, EnvValue::Expression(s));
            } else {
                map.insert(key, EnvValue::Literal(s));
            }
        } else if let Some(arr) = yaml_array(v) {
            let joined = arr
                .iter()
                .filter_map(yaml_scalar_to_string)
                .collect::<Vec<_>>()
                .join(",");
            map.insert(key, EnvValue::Literal(joined));
        }
    }
    map
}

fn parse_wp_when_triggers(when_node: &Yaml, ir: &mut PipelineIr) {
    let entries: Vec<&Yaml> = match when_node {
        Yaml::Array(arr) => arr.iter().collect(),
        Yaml::Hash(_) => vec![when_node],
        _ => return,
    };

    for entry in entries {
        let events = yaml_get(entry, "event")
            .map(yaml_string_list)
            .unwrap_or_default();
        let branches = yaml_get(entry, "branch")
            .map(yaml_string_list)
            .unwrap_or_default();
        let paths = yaml_get(entry, "path")
            .map(|p| {
                if let Some(inc) = yaml_get(p, "include") {
                    yaml_string_list(inc)
                } else {
                    yaml_string_list(p)
                }
            })
            .unwrap_or_default();
        let crons = yaml_get(entry, "cron")
            .map(yaml_string_list)
            .unwrap_or_default();

        if events.is_empty() && !branches.is_empty() {
            ir.triggers.push(Trigger::Push {
                branches,
                branches_ignore: Vec::new(),
                tags: Vec::new(),
                paths,
                paths_ignore: Vec::new(),
            });
            continue;
        }

        for ev in events {
            match ev.trim().to_ascii_lowercase().as_str() {
                "push" => ir.triggers.push(Trigger::Push {
                    branches: branches.clone(),
                    branches_ignore: Vec::new(),
                    tags: Vec::new(),
                    paths: paths.clone(),
                    paths_ignore: Vec::new(),
                }),
                "pull_request" | "pull_request_closed" | "pull_request_metadata" => {
                    ir.triggers.push(Trigger::PullRequest {
                        branches: branches.clone(),
                        paths: paths.clone(),
                        types: Vec::new(),
                    });
                }
                "tag" => ir.triggers.push(Trigger::Tag {
                    tags: vec!["v*".to_string()],
                }),
                "cron" => ir.triggers.push(Trigger::Schedule {
                    crons: if crons.is_empty() {
                        vec!["0 2 * * *".to_string()]
                    } else {
                        crons.clone()
                    },
                }),
                "manual" => ir.triggers.push(Trigger::Manual {
                    inputs: IndexMap::new(),
                }),
                "deployment" => ir.triggers.push(Trigger::Deployment {
                    environments: vec!["production".to_string()],
                }),
                other => ir.triggers.push(Trigger::Custom {
                    name: other.to_string(),
                }),
            }
        }
    }
}

fn parse_wp_matrix(node: &Yaml) -> Option<MatrixStrategy> {
    let h = yaml_hash(node)?;
    let mut strategy = MatrixStrategy::default();
    for (k, v) in h {
        let Some(key) = yaml_scalar_to_string(k) else {
            continue;
        };
        if key == "include" {
            if let Some(arr) = yaml_array(v) {
                for item in arr {
                    if let Some(ih) = yaml_hash(item) {
                        let mut entry = IndexMap::new();
                        for (ik, iv) in ih {
                            if let (Some(ks), Some(vs)) =
                                (yaml_scalar_to_string(ik), yaml_scalar_to_string(iv))
                            {
                                entry.insert(ks, vs);
                            }
                        }
                        if !entry.is_empty() {
                            strategy.include.push(entry);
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

fn parse_wp_services(node: Option<&Yaml>, ir: &mut PipelineIr) -> Vec<Service> {
    let mut out = Vec::new();
    let Some(n) = node else {
        return out;
    };
    match n {
        Yaml::Array(arr) => {
            for (idx, item) in arr.iter().enumerate() {
                let name = yaml_get(item, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| format!("service_{}", idx));
                let image = yaml_get(item, "image")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_default();
                let ports = yaml_get(item, "ports")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                let env = parse_wp_env_or_settings(yaml_get(item, "environment"), ir);
                let command = yaml_get(item, "commands")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                out.push(Service {
                    name: sanitize_id(&name),
                    image,
                    ports,
                    env,
                    command,
                });
            }
        }
        Yaml::Hash(h) => {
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
                let env = parse_wp_env_or_settings(yaml_get(v, "environment"), ir);
                let command = yaml_get(v, "commands")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                out.push(Service {
                    name: sanitize_id(&name),
                    image,
                    ports,
                    env,
                    command,
                });
            }
        }
        _ => {}
    }
    out
}

fn extract_step_when_info(
    when_node: &Yaml,
) -> (Option<String>, bool, Option<String>) {
    let entries: Vec<&Yaml> = match when_node {
        Yaml::Array(arr) => arr.iter().collect(),
        Yaml::Hash(_) => vec![when_node],
        _ => return (None, false, None),
    };
    let mut cond_parts = Vec::new();
    let mut manual_or_deploy = false;
    let mut deploy_env: Option<String> = None;

    for e in entries {
        if let Some(ev_list) = yaml_get(e, "event").map(yaml_string_list) {
            for ev in &ev_list {
                match ev.as_str() {
                    "deployment" => {
                        manual_or_deploy = true;
                        deploy_env = Some("production".to_string());
                    }
                    "manual" => {
                        manual_or_deploy = true;
                    }
                    "push" => cond_parts.push("CI_PIPELINE_EVENT == 'push'".to_string()),
                    "pull_request" => {
                        cond_parts.push("CI_PIPELINE_EVENT == 'pull_request'".to_string())
                    }
                    "tag" => cond_parts.push("$CI_COMMIT_TAG".to_string()),
                    _ => {}
                }
            }
        }
        if let Some(branches) = yaml_get(e, "branch").map(yaml_string_list) {
            if let Some(b) = branches.first() {
                cond_parts.push(format!("CI_COMMIT_BRANCH == '{}'", b));
            }
        }
        if let Some(eval) = yaml_get(e, "evaluate").and_then(yaml_scalar_to_string) {
            cond_parts.push(eval);
        }
        if let Some(env_name) = yaml_get(e, "environment").and_then(yaml_scalar_to_string) {
            deploy_env = Some(env_name);
        }
    }

    let cond = if cond_parts.is_empty() {
        None
    } else {
        Some(cond_parts.join(" && "))
    };
    (cond, manual_or_deploy, deploy_env)
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let doc = &parsed.doc;
    let line_index = &parsed.line_index;
    if yaml_hash(doc).is_none() {
        return Err("Expected top-level YAML mapping for Woodpecker CI pipeline".to_string());
    }

    let mut ir = PipelineIr::new(Platform::WoodpeckerCi);
    let diagnostics: Vec<Diagnostic> = Vec::new();

    if let Some(when_node) = yaml_get(doc, "when") {
        parse_wp_when_triggers(when_node, &mut ir);
    } else {
        ir.triggers.push(Trigger::Push {
            branches: Vec::new(),
            branches_ignore: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            paths_ignore: Vec::new(),
        });
    }

    if let Some(matrix_node) = yaml_get(doc, "matrix") {
        ir.top_level_matrix = parse_wp_matrix(matrix_node);
    }

    if let Some(labels_hash) = yaml_get(doc, "labels").and_then(yaml_hash) {
        for (k, v) in labels_hash {
            if let (Some(ks), Some(vs)) = (yaml_scalar_to_string(k), yaml_scalar_to_string(v)) {
                ir.top_level_labels.insert(ks, vs);
            }
        }
    }

    ir.default_services = parse_wp_services(yaml_get(doc, "services"), &mut ir);

    // Collect steps (v3 `steps:` list, or v2 `steps:`/`pipeline:` map)
    let steps_node = yaml_get(doc, "steps")
        .or_else(|| yaml_get(doc, "pipeline"))
        .ok_or_else(|| "Missing required top-level 'steps' (or 'pipeline') in Woodpecker CI YAML".to_string())?;

    let mut raw_steps: Vec<(String, &Yaml)> = Vec::new();
    match steps_node {
        Yaml::Array(arr) => {
            for (idx, item) in arr.iter().enumerate() {
                let name = yaml_get(item, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| format!("step_{}", idx + 1));
                raw_steps.push((name, item));
            }
        }
        Yaml::Hash(h) => {
            for (k, v) in h {
                if let Some(name) = yaml_scalar_to_string(k) {
                    raw_steps.push((name, v));
                }
            }
        }
        _ => {
            return Err("Invalid 'steps' format in Woodpecker CI YAML".to_string());
        }
    }

    if raw_steps.is_empty() {
        return Err("Woodpecker CI 'steps' cannot be empty".to_string());
    }

    // Check if any step uses explicit depends_on
    let uses_dag = raw_steps
        .iter()
        .any(|(_, node)| yaml_get(node, "depends_on").is_some());

    let mut prev_job_id: Option<String> = None;

    for (orig_name, step_node) in raw_steps {
        let job_id = sanitize_id(&orig_name);
        let step_line = line_index
            .find_substring(&orig_name, 1)
            .or_else(|| line_index.find_key(&orig_name, 1));
        let mut job = Job::new(job_id.clone(), orig_name.clone());
        job.name = Some(orig_name.clone());
        job.source_line = step_line;

        let image = yaml_get(step_node, "image").and_then(yaml_scalar_to_string);
        job.container_image = image.clone();
        job.services = ir.default_services.clone();
        job.matrix = ir.top_level_matrix.clone();

        // Map top-level labels into runner hints
        if !ir.top_level_labels.is_empty() {
            for (lk, lv) in &ir.top_level_labels {
                job.runs_on.push(format!("{}:{}", lk, lv));
            }
        }

        // Dependencies
        if uses_dag {
            if let Some(deps) = yaml_get(step_node, "depends_on") {
                job.needs = yaml_string_list(deps)
                    .into_iter()
                    .map(|d| sanitize_id(&d))
                    .collect();
            }
        } else if let Some(ref prev) = prev_job_id {
            job.needs.push(prev.clone());
        }
        prev_job_id = Some(job_id.clone());

        // Environment & secrets
        let env = parse_wp_env_or_settings(yaml_get(step_node, "environment"), &mut ir);
        job.env = env;

        // Legacy Woodpecker `secrets:` list
        if let Some(sec_list) = yaml_get(step_node, "secrets").map(yaml_string_list) {
            for s in sec_list {
                ir.secrets_referenced.insert(s);
            }
        }

        // Failure ignore
        if let Some(fail) = yaml_get(step_node, "failure").and_then(yaml_scalar_to_string) {
            if fail.trim().eq_ignore_ascii_case("ignore") {
                job.continue_on_error = true;
            }
        }

        // Step-level when
        if let Some(when_node) = yaml_get(step_node, "when") {
            let (cond, manual_or_deploy, deploy_env) = extract_step_when_info(when_node);
            job.condition = cond;
            if manual_or_deploy {
                job.manual_approval = true;
            }
            if let Some(env_name) = deploy_env {
                job.environment = Some(EnvironmentConfig {
                    name: env_name,
                    url: None,
                    source_line: step_line,
                });
            }
        }

        let directory = yaml_get(step_node, "directory").and_then(yaml_scalar_to_string);
        let commands = yaml_get(step_node, "commands")
            .map(yaml_string_list)
            .unwrap_or_default();
        let settings = parse_wp_env_or_settings(yaml_get(step_node, "settings"), &mut ir);

        let step_kind = if !commands.is_empty() {
            StepKind::Run {
                commands,
                shell: None,
            }
        } else if let Some(ref img) = image {
            let lower_img = img.to_ascii_lowercase();
            if lower_img.contains("cache") && !settings.is_empty() {
                let paths = settings
                    .get("mount")
                    .map(|v| {
                        v.as_raw_str()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_else(|| vec![".cache".to_string()]);
                let key = settings
                    .get("cache_key")
                    .map(|v| v.as_raw_str().to_string())
                    .unwrap_or_else(|| format!("{}-cache", job_id));
                let cfg = CacheConfig {
                    key,
                    restore_keys: Vec::new(),
                    paths,
                    policy: None,
                    source_line: step_line,
                };
                job.caches.push(cfg.clone());
                StepKind::Cache(cfg)
            } else {
                StepKind::Plugin {
                    image: img.clone(),
                    settings,
                }
            }
        } else {
            StepKind::Run {
                commands: vec!["echo \"No commands specified\"".to_string()],
                shell: None,
            }
        };

        let mut step = Step::new(step_kind);
        step.name = Some(orig_name);
        step.image = image;
        step.working_directory = directory;
        step.source_line = step_line;
        job.steps.push(step);

        ir.jobs.push(job);
    }

    Ok(ParseOutput { ir, diagnostics })
}
