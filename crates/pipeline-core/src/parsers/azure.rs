use indexmap::IndexMap;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, ArtifactConfig, ArtifactDownload, CacheConfig, EnvValue, EnvironmentConfig,
    IncludeRef, Job, MatrixStrategy, PipelineIr, Service, Step, StepKind, Trigger,
};
use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::parsers::ParseOutput;
use crate::secrets::{canonical_secret_name, is_sensitive_key};
use crate::yaml_safe::{
    yaml_array, yaml_bool, yaml_get, yaml_hash, yaml_scalar_to_string, yaml_string_list, yaml_u32,
    LineIndex, ParsedYaml,
};

fn azure_macro_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\$\(([A-Za-z_][A-Za-z0-9_]*)\)").unwrap())
}

fn is_azure_builtin_var(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("build.")
        || lower.starts_with("system.")
        || lower.starts_with("agent.")
        || lower.starts_with("pipeline.")
        || lower.starts_with("environment.")
        || lower.starts_with("resources.")
        || matches!(
            lower.as_str(),
            "build_sourceversion"
                | "build_sourcebranch"
                | "build_sourcebranchname"
                | "build_repository_name"
                | "agent_os"
                | "agent_builddirectory"
                | "pipeline_workspace"
        )
}

/// Extract `$(SECRET_NAME)` references from a command or scalar string when the referenced name
/// looks like a sensitive credential variable.
fn extract_azure_secret_refs(text: &str, ir: &mut PipelineIr) {
    for cap in azure_macro_regex().captures_iter(text) {
        let name = cap.get(1).unwrap().as_str();
        if !is_azure_builtin_var(name) && is_sensitive_key(name) {
            ir.secrets_referenced.insert(canonical_secret_name(name));
        }
    }
}

/// Classify an Azure env/variable value into `EnvValue`, tracking `$(SECRET_NAME)` references.
fn parse_azure_env_value(key: &str, raw: &str, ir: &mut PipelineIr) -> EnvValue {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix("$(").and_then(|s| s.strip_suffix(')')) {
        let inner_t = inner.trim();
        if !inner_t.is_empty()
            && !inner_t.contains(' ')
            && !inner_t.contains('.')
            && (is_sensitive_key(key) || is_sensitive_key(inner_t))
        {
            let canon = canonical_secret_name(inner_t);
            ir.secrets_referenced.insert(canon.clone());
            return EnvValue::SecretRef(canon);
        }
        return EnvValue::Expression(trimmed.to_string());
    }
    extract_azure_secret_refs(trimmed, ir);
    if trimmed.contains("$(") || trimmed.contains("${{") {
        EnvValue::Expression(trimmed.to_string())
    } else {
        EnvValue::Literal(raw.to_string())
    }
}

fn parse_env_mapping(node: Option<&Yaml>, ir: &mut PipelineIr) -> IndexMap<String, EnvValue> {
    let mut map = IndexMap::new();
    let Some(h) = node.and_then(yaml_hash) else {
        return map;
    };
    for (k, v) in h {
        let Some(key) = yaml_scalar_to_string(k) else {
            continue;
        };
        if let Some(val) = yaml_scalar_to_string(v) {
            let ev = parse_azure_env_value(&key, &val, ir);
            map.insert(key, ev);
        }
    }
    map
}

/// Parse Azure `variables:` supporting mapping form and list form (`name`/`value`, `group`, `template`).
fn parse_azure_variables(
    node: Option<&Yaml>,
    path_prefix: &str,
    base_line: usize,
    line_index: &LineIndex,
    ir: &mut PipelineIr,
) -> IndexMap<String, EnvValue> {
    let mut map = IndexMap::new();
    let Some(n) = node else {
        return map;
    };
    match n {
        Yaml::Hash(h) => {
            for (k, v) in h {
                let Some(key) = yaml_scalar_to_string(k) else {
                    continue;
                };
                if let Some(val) = yaml_scalar_to_string(v) {
                    let ev = parse_azure_env_value(&key, &val, ir);
                    map.insert(key, ev);
                }
            }
        }
        Yaml::Array(arr) => {
            for (idx, item) in arr.iter().enumerate() {
                if let Some(group) = yaml_get(item, "group").and_then(yaml_scalar_to_string) {
                    let line = line_index
                        .find_substring(&group, base_line)
                        .or_else(|| line_index.find_key("group", base_line));
                    ir.includes.push(IncludeRef {
                        kind: "azure_variable_group".to_string(),
                        reference: group,
                        source_line: line,
                        source_path: format!("{}[{}].group", path_prefix, idx),
                    });
                } else if let Some(tmpl) =
                    yaml_get(item, "template").and_then(yaml_scalar_to_string)
                {
                    let line = line_index
                        .find_substring(&tmpl, base_line)
                        .or_else(|| line_index.find_key("template", base_line));
                    ir.includes.push(IncludeRef {
                        kind: "azure_variable_template".to_string(),
                        reference: tmpl,
                        source_line: line,
                        source_path: format!("{}[{}].template", path_prefix, idx),
                    });
                } else if let Some(name) = yaml_get(item, "name").and_then(yaml_scalar_to_string) {
                    let val = yaml_get(item, "value")
                        .and_then(yaml_scalar_to_string)
                        .unwrap_or_default();
                    let ev = parse_azure_env_value(&name, &val, ir);
                    map.insert(name, ev);
                }
            }
        }
        _ => {}
    }
    map
}

fn parse_include_exclude(node: Option<&Yaml>) -> (Vec<String>, Vec<String>) {
    let Some(n) = node else {
        return (Vec::new(), Vec::new());
    };
    if yaml_hash(n).is_some() {
        let include = yaml_get(n, "include")
            .map(yaml_string_list)
            .unwrap_or_default();
        let exclude = yaml_get(n, "exclude")
            .map(yaml_string_list)
            .unwrap_or_default();
        (include, exclude)
    } else {
        (yaml_string_list(n), Vec::new())
    }
}

fn parse_pool(node: Option<&Yaml>) -> Vec<String> {
    let Some(n) = node else {
        return Vec::new();
    };
    if let Some(s) = yaml_scalar_to_string(n) {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return vec![trimmed.to_string()];
        }
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(vm) = yaml_get(n, "vmImage").and_then(yaml_scalar_to_string) {
        let trimmed = vm.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
    }
    if let Some(name) = yaml_get(n, "name").and_then(yaml_scalar_to_string) {
        let trimmed = name.trim();
        if !trimmed.is_empty() && !out.iter().any(|x| x == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn parse_triggers(doc: &Yaml, ir: &mut PipelineIr) {
    let mut trigger_explicitly_none = false;

    if let Some(trig) = yaml_get(doc, "trigger") {
        match trig {
            Yaml::String(s) if s.trim().eq_ignore_ascii_case("none") => {
                trigger_explicitly_none = true;
            }
            Yaml::Array(_) => {
                ir.triggers.push(Trigger::Push {
                    branches: yaml_string_list(trig),
                    branches_ignore: Vec::new(),
                    tags: Vec::new(),
                    paths: Vec::new(),
                    paths_ignore: Vec::new(),
                });
            }
            Yaml::Hash(_) => {
                let (branches, branches_ignore) = parse_include_exclude(yaml_get(trig, "branches"));
                let (tags, _) = parse_include_exclude(yaml_get(trig, "tags"));
                let (paths, paths_ignore) = parse_include_exclude(yaml_get(trig, "paths"));
                ir.triggers.push(Trigger::Push {
                    branches,
                    branches_ignore,
                    tags,
                    paths,
                    paths_ignore,
                });
            }
            _ => {}
        }
    }

    if let Some(pr) = yaml_get(doc, "pr") {
        match pr {
            Yaml::String(s) if s.trim().eq_ignore_ascii_case("none") => {}
            Yaml::Array(_) => {
                ir.triggers.push(Trigger::PullRequest {
                    branches: yaml_string_list(pr),
                    paths: Vec::new(),
                    types: Vec::new(),
                });
            }
            Yaml::Hash(_) => {
                let (branches, _) = parse_include_exclude(yaml_get(pr, "branches"));
                let (paths, _) = parse_include_exclude(yaml_get(pr, "paths"));
                ir.triggers.push(Trigger::PullRequest {
                    branches,
                    paths,
                    types: Vec::new(),
                });
            }
            _ => {}
        }
    }

    if let Some(scheds) = yaml_get(doc, "schedules").and_then(yaml_array) {
        let mut crons = Vec::new();
        for item in scheds {
            if let Some(cron) = yaml_get(item, "cron").and_then(yaml_scalar_to_string) {
                if !cron.trim().is_empty() {
                    crons.push(cron.trim().to_string());
                }
            }
        }
        if !crons.is_empty() {
            ir.triggers.push(Trigger::Schedule { crons });
        }
    }

    if ir.triggers.is_empty() {
        if trigger_explicitly_none {
            ir.triggers.push(Trigger::Manual {
                inputs: IndexMap::new(),
            });
        } else {
            ir.triggers.push(Trigger::Push {
                branches: Vec::new(),
                branches_ignore: Vec::new(),
                tags: Vec::new(),
                paths: Vec::new(),
                paths_ignore: Vec::new(),
            });
        }
    }
}

fn parse_resources(
    doc: &Yaml,
    line_index: &LineIndex,
    ir: &mut PipelineIr,
) -> IndexMap<String, Service> {
    let mut containers = IndexMap::new();
    let Some(res) = yaml_get(doc, "resources") else {
        return containers;
    };

    if let Some(cont_arr) = yaml_get(res, "containers").and_then(yaml_array) {
        for (idx, item) in cont_arr.iter().enumerate() {
            let alias = yaml_get(item, "container")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("container_{}", idx + 1));
            let image = yaml_get(item, "image")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_default();
            let ports = yaml_get(item, "ports")
                .map(yaml_string_list)
                .unwrap_or_default();
            let env = parse_env_mapping(yaml_get(item, "env"), ir);
            containers.insert(
                alias.clone(),
                Service {
                    name: sanitize_id(&alias),
                    image,
                    ports,
                    env,
                    command: Vec::new(),
                },
            );
        }
    }

    if let Some(repo_arr) = yaml_get(res, "repositories").and_then(yaml_array) {
        for (idx, item) in repo_arr.iter().enumerate() {
            let alias = yaml_get(item, "repository")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("repo_{}", idx + 1));
            let name = yaml_get(item, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| alias.clone());
            let line = line_index
                .find_substring(&name, 1)
                .or_else(|| line_index.find_key("repositories", 1));
            ir.includes.push(IncludeRef {
                kind: "azure_repository_resource".to_string(),
                reference: name,
                source_line: line,
                source_path: format!("resources.repositories[{}]", idx),
            });
        }
    }

    containers
}

fn parse_azure_matrix(strategy_node: &Yaml) -> Option<MatrixStrategy> {
    let matrix_hash = yaml_get(strategy_node, "matrix").and_then(yaml_hash)?;
    if matrix_hash.is_empty() {
        return None;
    }

    let mut legs: Vec<IndexMap<String, String>> = Vec::new();
    let mut dim_values: IndexMap<String, Vec<String>> = IndexMap::new();

    for (_, leg_val) in matrix_hash {
        let Some(vars) = yaml_hash(leg_val) else {
            continue;
        };
        let mut leg_map = IndexMap::new();
        for (vk, vv) in vars {
            let Some(key) = yaml_scalar_to_string(vk) else {
                continue;
            };
            let val = yaml_scalar_to_string(vv).unwrap_or_default();
            leg_map.insert(key.clone(), val.clone());
            let list = dim_values.entry(key).or_default();
            if !list.contains(&val) {
                list.push(val);
            }
        }
        if !leg_map.is_empty() {
            legs.push(leg_map);
        }
    }

    if legs.is_empty() {
        return None;
    }

    let max_parallel = yaml_get(strategy_node, "maxParallel").and_then(yaml_u32);
    let cartesian_size: usize = dim_values
        .values()
        .fold(1usize, |acc, v| acc.saturating_mul(v.len().max(1)));

    // If all legs share a clean Cartesian product (common for single-axis or full grid matrices),
    // represent natively in `dimensions`. Otherwise preserve explicit combinations in `include`
    // alongside a primary dimension so every target exporter stays valid.
    if cartesian_size == legs.len() && legs.iter().all(|l| l.len() == dim_values.len()) {
        Some(MatrixStrategy {
            dimensions: dim_values,
            include: Vec::new(),
            exclude: Vec::new(),
            fail_fast: None,
            max_parallel,
        })
    } else {
        // Keep the first key in dimensions if single-axis or fallback to `include`
        let mut dimensions = IndexMap::new();
        if dim_values.len() == 1 {
            dimensions = dim_values;
            Some(MatrixStrategy {
                dimensions,
                include: Vec::new(),
                exclude: Vec::new(),
                fail_fast: None,
                max_parallel,
            })
        } else {
            let leg_names: Vec<String> = matrix_hash
                .keys()
                .filter_map(yaml_scalar_to_string)
                .collect();
            dimensions.insert("matrix_leg".to_string(), leg_names);
            Some(MatrixStrategy {
                dimensions,
                include: legs,
                exclude: Vec::new(),
                fail_fast: None,
                max_parallel,
            })
        }
    }
}

fn task_to_plugin_image(task_name: &str) -> String {
    let (base, ver) = match task_name.rsplit_once('@') {
        Some((b, v)) => (b.trim(), v.trim()),
        None => (task_name.trim(), "1"),
    };
    let slug: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let clean_slug = slug.trim_matches('-');
    let clean_ver: String = ver
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
        .collect();
    format!(
        "azure-task/{}:{}",
        if clean_slug.is_empty() {
            "task"
        } else {
            clean_slug
        },
        if clean_ver.is_empty() {
            "1"
        } else {
            clean_ver.as_str()
        }
    )
}

fn parse_azure_steps(
    steps_arr: &[Yaml],
    job: &mut Job,
    path_prefix: &str,
    base_line: usize,
    line_index: &LineIndex,
    ir: &mut PipelineIr,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (idx, item) in steps_arr.iter().enumerate() {
        let step_path = format!("{}[{}]", path_prefix, idx);
        let display_name = yaml_get(item, "displayName").and_then(yaml_scalar_to_string);
        let step_line = display_name
            .as_deref()
            .and_then(|d| line_index.find_substring(d, base_line))
            .or(Some(base_line));

        // 1. Step template include (never fetched remotely)
        if let Some(tmpl) = yaml_get(item, "template").and_then(yaml_scalar_to_string) {
            let line = line_index
                .find_substring(&tmpl, base_line)
                .or(step_line);
            ir.includes.push(IncludeRef {
                kind: "azure_step_template".to_string(),
                reference: tmpl,
                source_line: line,
                source_path: format!("{}.template", step_path),
            });
            continue;
        }

        let condition = yaml_get(item, "condition").and_then(yaml_scalar_to_string);
        let continue_on_error = yaml_get(item, "continueOnError")
            .and_then(yaml_bool)
            .unwrap_or(false);
        let timeout_minutes = yaml_get(item, "timeoutInMinutes").and_then(yaml_u32);
        let working_directory = yaml_get(item, "workingDirectory").and_then(yaml_scalar_to_string);
        let step_env = parse_env_mapping(yaml_get(item, "env"), ir);

        // 2. Checkout step
        if let Some(checkout_target) = yaml_get(item, "checkout").and_then(yaml_scalar_to_string) {
            let persist = yaml_get(item, "persistCredentials")
                .and_then(yaml_bool)
                .unwrap_or(false);
            if persist {
                let line = line_index
                    .find_key("persistCredentials", step_line.unwrap_or(1))
                    .or(step_line);
                diagnostics.push(Diagnostic {
                    code: "PL-SEC-PERMISSIONS-LOSS".to_string(),
                    severity: Severity::Blocker,
                    status: FeatureStatus::Blocked,
                    feature: "permissions".to_string(),
                    source_line: line,
                    source_path: format!("{}.persistCredentials", step_path),
                    message_en: format!(
                        "Azure Pipelines checkout step ('{}') enables 'persistCredentials: true', persisting OAuth git credentials in workspace config; do not silently replicate credential persistence on the target platform.",
                        checkout_target
                    ),
                    message_de: format!(
                        "Der Azure-Pipelines-Checkout-Schritt ('{}') aktiviert 'persistCredentials: true' und speichert OAuth-Git-Zugangsdaten im Workspace; diese Zugangsdaten-Persistenz darf auf der Zielplattform nicht still übernommen werden.",
                        checkout_target
                    ),
                    manual_step_en:
                        "Set 'persistCredentials: false' (or 'persist-credentials: false' in Actions) and inject a minimal scoped token only on steps that explicitly push to Git."
                            .to_string(),
                    manual_step_de:
                        "Setzen Sie 'persistCredentials: false' (bzw. 'persist-credentials: false' in Actions) und übergeben Sie ein eng begrenztes Token ausschliesslich an Schritte, die explizit in Git pushen."
                            .to_string(),
                });
            }

            if !checkout_target.trim().eq_ignore_ascii_case("none") {
                let fetch_depth = yaml_get(item, "fetchDepth").and_then(yaml_scalar_to_string);
                let mut step = Step::new(StepKind::Checkout {
                    fetch_depth,
                    raw_ref: None,
                    pin_state: None,
                });
                step.name = display_name.or_else(|| Some("Checkout repository".to_string()));
                step.condition = condition;
                step.continue_on_error = continue_on_error;
                step.source_line = step_line;
                job.steps.push(step);
            }
            continue;
        }

        // 3. Script / Bash / Pwsh / PowerShell step
        let script_spec: Option<(&str, Option<&str>)> = yaml_get(item, "bash")
            .and_then(yaml_scalar_to_string)
            .map(|_| ("bash", Some("bash")))
            .or_else(|| {
                yaml_get(item, "script")
                    .and_then(yaml_scalar_to_string)
                    .map(|_| ("script", None))
            })
            .or_else(|| {
                yaml_get(item, "pwsh")
                    .and_then(yaml_scalar_to_string)
                    .map(|_| ("pwsh", Some("pwsh")))
            })
            .or_else(|| {
                yaml_get(item, "powershell")
                    .and_then(yaml_scalar_to_string)
                    .map(|_| ("powershell", Some("powershell")))
            });

        if let Some((key, shell)) = script_spec {
            let raw_script = yaml_get(item, key)
                .and_then(yaml_scalar_to_string)
                .unwrap_or_default();
            extract_azure_secret_refs(&raw_script, ir);
            let commands: Vec<String> = raw_script
                .lines()
                .map(|l| l.trim_end().to_string())
                .filter(|l| !l.trim().is_empty())
                .collect();
            let mut step = Step::new(StepKind::Run {
                commands: if commands.is_empty() {
                    vec!["echo noop".to_string()]
                } else {
                    commands
                },
                shell: shell.map(|s| s.to_string()),
            });
            step.name = display_name.or_else(|| Some(format!("Run {}", key)));
            step.env = step_env;
            step.working_directory = working_directory;
            step.condition = condition;
            step.continue_on_error = continue_on_error;
            step.timeout_minutes = timeout_minutes;
            step.source_line = step_line;
            job.steps.push(step);
            continue;
        }

        // 4. Task step
        if let Some(task_name) = yaml_get(item, "task").and_then(yaml_scalar_to_string) {
            let task_lower = task_name.trim().to_ascii_lowercase();
            let inputs_node = yaml_get(item, "inputs");

            if task_lower.starts_with("cache@") {
                let key = inputs_node
                    .and_then(|n| yaml_get(n, "key"))
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "azure-cache".to_string());
                let restore_keys = inputs_node
                    .and_then(|n| yaml_get(n, "restoreKeys"))
                    .and_then(yaml_scalar_to_string)
                    .map(|s| {
                        s.lines()
                            .map(|l| l.trim().to_string())
                            .filter(|l| !l.is_empty())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let paths = inputs_node
                    .and_then(|n| yaml_get(n, "path"))
                    .and_then(yaml_scalar_to_string)
                    .map(|s| {
                        s.lines()
                            .map(|l| l.trim().to_string())
                            .filter(|l| !l.is_empty())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_else(|| vec![".cache".to_string()]);
                let cache = CacheConfig {
                    key,
                    restore_keys,
                    paths,
                    policy: None,
                    source_line: step_line,
                };
                job.caches.push(cache.clone());
                let mut step = Step::new(StepKind::Cache(cache));
                step.name = display_name.or_else(|| Some("Cache dependencies".to_string()));
                step.condition = condition;
                step.continue_on_error = continue_on_error;
                step.source_line = step_line;
                job.steps.push(step);
            } else if task_lower.starts_with("publishpipelineartifact@")
                || task_lower.starts_with("publishbuildartifacts@")
            {
                let artifact_name = inputs_node
                    .and_then(|n| {
                        yaml_get(n, "artifact")
                            .or_else(|| yaml_get(n, "artifactName"))
                            .or_else(|| yaml_get(n, "ArtifactName"))
                    })
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "artifact".to_string());
                let target_path = inputs_node
                    .and_then(|n| {
                        yaml_get(n, "targetPath")
                            .or_else(|| yaml_get(n, "pathToPublish"))
                            .or_else(|| yaml_get(n, "PathtoPublish"))
                    })
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "dist/".to_string());
                let art = ArtifactConfig {
                    name: artifact_name,
                    paths: vec![target_path],
                    retention_days: None,
                    expire_in: None,
                    reports: IndexMap::new(),
                    source_line: step_line,
                };
                job.artifacts_upload.push(art.clone());
                let mut step = Step::new(StepKind::ArtifactUpload(art));
                step.name = display_name.or_else(|| Some("Publish pipeline artifact".to_string()));
                step.condition = condition;
                step.continue_on_error = continue_on_error;
                step.source_line = step_line;
                job.steps.push(step);
            } else if task_lower.starts_with("downloadpipelineartifact@")
                || task_lower.starts_with("downloadbuildartifacts@")
            {
                let artifact_name = inputs_node
                    .and_then(|n| {
                        yaml_get(n, "artifact")
                            .or_else(|| yaml_get(n, "artifactName"))
                            .or_else(|| yaml_get(n, "buildArtifact"))
                    })
                    .and_then(yaml_scalar_to_string);
                let path = inputs_node
                    .and_then(|n| {
                        yaml_get(n, "path")
                            .or_else(|| yaml_get(n, "targetPath"))
                            .or_else(|| yaml_get(n, "downloadPath"))
                    })
                    .and_then(yaml_scalar_to_string);
                let dl = ArtifactDownload {
                    name: artifact_name,
                    path,
                    source_line: step_line,
                };
                job.artifacts_download.push(dl.clone());
                let mut step = Step::new(StepKind::ArtifactDownload(dl));
                step.name = display_name.or_else(|| Some("Download pipeline artifact".to_string()));
                step.condition = condition;
                step.continue_on_error = continue_on_error;
                step.source_line = step_line;
                job.steps.push(step);
            } else {
                let settings = parse_env_mapping(inputs_node, ir);
                let mut step = Step::new(StepKind::Plugin {
                    image: task_to_plugin_image(&task_name),
                    settings,
                });
                step.name = display_name.or_else(|| Some(format!("Task {}", task_name)));
                step.env = step_env;
                step.condition = condition;
                step.continue_on_error = continue_on_error;
                step.timeout_minutes = timeout_minutes;
                step.source_line = step_line;
                job.steps.push(step);
            }
            continue;
        }

        // 5. Shorthand publish / download step
        if let Some(pub_path) = yaml_get(item, "publish").and_then(yaml_scalar_to_string) {
            let artifact_name = yaml_get(item, "artifact")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| "artifact".to_string());
            let art = ArtifactConfig {
                name: artifact_name,
                paths: vec![pub_path],
                retention_days: None,
                expire_in: None,
                reports: IndexMap::new(),
                source_line: step_line,
            };
            job.artifacts_upload.push(art.clone());
            let mut step = Step::new(StepKind::ArtifactUpload(art));
            step.name = display_name.or_else(|| Some("Publish artifact".to_string()));
            step.source_line = step_line;
            job.steps.push(step);
        } else if let Some(dl_art) = yaml_get(item, "download").and_then(yaml_scalar_to_string) {
            if !dl_art.trim().eq_ignore_ascii_case("none") {
                let art_name = yaml_get(item, "artifact")
                    .and_then(yaml_scalar_to_string)
                    .or_else(|| {
                        if dl_art.eq_ignore_ascii_case("current") {
                            None
                        } else {
                            Some(dl_art)
                        }
                    });
                let dl = ArtifactDownload {
                    name: art_name,
                    path: yaml_get(item, "path").and_then(yaml_scalar_to_string),
                    source_line: step_line,
                };
                job.artifacts_download.push(dl.clone());
                let mut step = Step::new(StepKind::ArtifactDownload(dl));
                step.name = display_name.or_else(|| Some("Download artifact".to_string()));
                step.source_line = step_line;
                job.steps.push(step);
            }
        }
    }
}

fn allocate_unique_job_id(base: &str, used: &mut HashSet<String>) -> String {
    let clean = sanitize_id(base);
    if used.insert(clean.clone()) {
        return clean;
    }
    let mut counter = 2usize;
    loop {
        let cand = format!("{}_{}", clean, counter);
        if used.insert(cand.clone()) {
            return cand;
        }
        counter += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_azure_jobs_list(
    jobs_arr: &[Yaml],
    stage_name: Option<&str>,
    stage_upstream_jobs: &[String],
    stage_condition: Option<&str>,
    stage_pool: &[String],
    stage_vars: &IndexMap<String, EnvValue>,
    container_resources: &IndexMap<String, Service>,
    used_job_ids: &mut HashSet<String>,
    path_prefix: &str,
    line_index: &LineIndex,
    ir: &mut PipelineIr,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<String> {
    let mut created_job_ids = Vec::new();
    let mut local_id_map: HashMap<String, String> = HashMap::new();
    let mut deferred_needs: Vec<(usize, Vec<String>, bool)> = Vec::new();

    for (idx, item) in jobs_arr.iter().enumerate() {
        let job_path = format!("{}[{}]", path_prefix, idx);

        // Job template include
        if let Some(tmpl) = yaml_get(item, "template").and_then(yaml_scalar_to_string) {
            let line = line_index
                .find_substring(&tmpl, 1)
                .or_else(|| line_index.find_key("template", 1));
            ir.includes.push(IncludeRef {
                kind: "azure_job_template".to_string(),
                reference: tmpl,
                source_line: line,
                source_path: format!("{}.template", job_path),
            });
            continue;
        }

        let (orig_id, is_deployment) =
            if let Some(dep_id) = yaml_get(item, "deployment").and_then(yaml_scalar_to_string) {
                (dep_id, true)
            } else if let Some(j_id) = yaml_get(item, "job").and_then(yaml_scalar_to_string) {
                (j_id, false)
            } else {
                (format!("job_{}", idx + 1), false)
            };

        let job_id = allocate_unique_job_id(&orig_id, used_job_ids);
        local_id_map.insert(orig_id.clone(), job_id.clone());
        local_id_map.insert(sanitize_id(&orig_id), job_id.clone());
        created_job_ids.push(job_id.clone());

        let job_line = line_index
            .find_substring(&orig_id, 1)
            .or_else(|| line_index.find_key(if is_deployment { "deployment" } else { "job" }, 1));

        let mut job = Job::new(job_id.clone(), orig_id.clone());
        job.name = yaml_get(item, "displayName")
            .and_then(yaml_scalar_to_string)
            .or_else(|| Some(orig_id.clone()));
        job.stage = stage_name.map(|s| s.to_string());
        job.source_line = job_line;

        // Pool
        let job_pool = parse_pool(yaml_get(item, "pool"));
        if !job_pool.is_empty() {
            job.runs_on = job_pool;
        } else if !stage_pool.is_empty() {
            job.runs_on = stage_pool.to_vec();
        }

        // Container image
        if let Some(cont_node) = yaml_get(item, "container") {
            if let Some(alias) = yaml_scalar_to_string(cont_node) {
                if let Some(res) = container_resources.get(&alias) {
                    if !res.image.is_empty() {
                        job.container_image = Some(res.image.clone());
                    }
                } else if !alias.trim().is_empty() {
                    job.container_image = Some(alias.trim().to_string());
                }
            } else if let Some(img) = yaml_get(cont_node, "image").and_then(yaml_scalar_to_string) {
                job.container_image = Some(img);
            }
        }

        // Services
        if let Some(svcs_hash) = yaml_get(item, "services").and_then(yaml_hash) {
            for (sk, sv) in svcs_hash {
                let Some(svc_alias) = yaml_scalar_to_string(sk) else {
                    continue;
                };
                let target_ref = yaml_scalar_to_string(sv).unwrap_or_default();
                if let Some(res) = container_resources
                    .get(&target_ref)
                    .or_else(|| container_resources.get(&svc_alias))
                {
                    let mut svc = res.clone();
                    svc.name = sanitize_id(&svc_alias);
                    job.services.push(svc);
                } else if !target_ref.is_empty() {
                    job.services.push(Service {
                        name: sanitize_id(&svc_alias),
                        image: target_ref,
                        ports: Vec::new(),
                        env: IndexMap::new(),
                        command: Vec::new(),
                    });
                }
            }
        }

        // Variables (merge stage vars + job vars)
        for (k, v) in stage_vars {
            job.env.insert(k.clone(), v.clone());
        }
        let job_vars = parse_azure_variables(
            yaml_get(item, "variables"),
            &format!("{}.variables", job_path),
            job_line.unwrap_or(1),
            line_index,
            ir,
        );
        for (k, v) in job_vars {
            job.env.insert(k, v);
        }

        // Condition
        job.condition = yaml_get(item, "condition")
            .and_then(yaml_scalar_to_string)
            .or_else(|| stage_condition.map(|s| s.to_string()));

        // Timeout & continueOnError
        job.timeout_minutes = yaml_get(item, "timeoutInMinutes").and_then(yaml_u32);
        job.continue_on_error = yaml_get(item, "continueOnError")
            .and_then(yaml_bool)
            .unwrap_or(false);

        // Dependencies (resolve after all jobs in this list are registered)
        let has_explicit_depends = yaml_get(item, "dependsOn").is_some();
        let raw_deps = yaml_get(item, "dependsOn")
            .map(yaml_string_list)
            .unwrap_or_default();

        // Environment & deployment approval gate
        if is_deployment || yaml_get(item, "environment").is_some() {
            let env_name = yaml_get(item, "environment").and_then(|env_node| {
                yaml_scalar_to_string(env_node)
                    .or_else(|| yaml_get(env_node, "name").and_then(yaml_scalar_to_string))
            });
            let env_line = line_index
                .find_key("environment", job_line.unwrap_or(1))
                .or(job_line);
            if let Some(name) = env_name {
                // Azure allows `production.web-vm`; keep full name cleanly
                job.environment = Some(EnvironmentConfig {
                    name,
                    url: None,
                    source_line: env_line,
                });
                job.manual_approval = true;
            } else if is_deployment {
                job.environment = Some(EnvironmentConfig {
                    name: "production".to_string(),
                    url: None,
                    source_line: job_line,
                });
                job.manual_approval = true;
            }
        }

        // Strategy (matrix or deployment strategy)
        if let Some(strat) = yaml_get(item, "strategy") {
            if !is_deployment {
                job.matrix = parse_azure_matrix(strat);
            } else {
                // Deployment strategy: runOnce / rolling / canary -> preDeploy / deploy / routeTraffic / postRouteTraffic -> steps
                for mode in ["runOnce", "rolling", "canary"] {
                    if let Some(mode_node) = yaml_get(strat, mode) {
                        for hook in ["preDeploy", "deploy", "routeTraffic", "postRouteTraffic"] {
                            if let Some(steps_arr) = yaml_get(mode_node, hook)
                                .and_then(|h| yaml_get(h, "steps"))
                                .and_then(yaml_array)
                            {
                                parse_azure_steps(
                                    steps_arr,
                                    &mut job,
                                    &format!("{}.strategy.{}.{}.steps", job_path, mode, hook),
                                    job_line.unwrap_or(1),
                                    line_index,
                                    ir,
                                    diagnostics,
                                );
                            }
                        }
                    }
                }
            }
        }

        // Direct steps on normal job (or fallback on deployment)
        if let Some(steps_arr) = yaml_get(item, "steps").and_then(yaml_array) {
            parse_azure_steps(
                steps_arr,
                &mut job,
                &format!("{}.steps", job_path),
                job_line.unwrap_or(1),
                line_index,
                ir,
                diagnostics,
            );
        }

        let job_idx = ir.jobs.len();
        ir.jobs.push(job);
        deferred_needs.push((job_idx, raw_deps, has_explicit_depends));
    }

    // Wire up job-level and stage-level DAG dependencies
    for (job_idx, raw_deps, has_explicit) in deferred_needs {
        let mut resolved = Vec::new();
        for dep in raw_deps {
            let mapped = local_id_map
                .get(&dep)
                .or_else(|| local_id_map.get(&sanitize_id(&dep)))
                .cloned()
                .unwrap_or_else(|| sanitize_id(&dep));
            if !resolved.contains(&mapped) {
                resolved.push(mapped);
            }
        }
        // If no explicit intra-stage job dependencies (or in addition to stage boundary), inherit upstream stage jobs
        if !has_explicit || resolved.is_empty() {
            for up in stage_upstream_jobs {
                if !resolved.contains(up) {
                    resolved.push(up.clone());
                }
            }
        }
        ir.jobs[job_idx].needs = resolved;
    }

    created_job_ids
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let doc = &parsed.doc;
    let line_index = &parsed.line_index;

    if yaml_hash(doc).is_none() {
        return Err("Expected top-level YAML mapping for Azure DevOps Pipelines".to_string());
    }

    let mut ir = PipelineIr::new(Platform::AzurePipelines);
    let mut diagnostics = Vec::new();

    ir.name = yaml_get(doc, "name").and_then(yaml_scalar_to_string);
    parse_triggers(doc, &mut ir);

    let top_pool = parse_pool(yaml_get(doc, "pool"));
    if let Some(cont_node) = yaml_get(doc, "container") {
        ir.default_image = yaml_scalar_to_string(cont_node)
            .or_else(|| yaml_get(cont_node, "image").and_then(yaml_scalar_to_string));
    }

    // Top-level variables
    ir.env = parse_azure_variables(yaml_get(doc, "variables"), "variables", 1, line_index, &mut ir);

    // Top-level resources (containers & repositories)
    let container_resources = parse_resources(doc, line_index, &mut ir);

    let mut used_job_ids: HashSet<String> = HashSet::new();

    if let Some(stages_arr) = yaml_get(doc, "stages").and_then(yaml_array) {
        if stages_arr.is_empty() {
            return Err("Azure Pipelines 'stages' array cannot be empty".to_string());
        }
        let mut stage_jobs_map: HashMap<String, Vec<String>> = HashMap::new();
        let mut prev_stage_jobs: Vec<String> = Vec::new();

        for (s_idx, st_node) in stages_arr.iter().enumerate() {
            let st_path = format!("stages[{}]", s_idx);
            if let Some(tmpl) = yaml_get(st_node, "template").and_then(yaml_scalar_to_string) {
                let line = line_index
                    .find_substring(&tmpl, 1)
                    .or_else(|| line_index.find_key("template", 1));
                ir.includes.push(IncludeRef {
                    kind: "azure_stage_template".to_string(),
                    reference: tmpl,
                    source_line: line,
                    source_path: format!("{}.template", st_path),
                });
                continue;
            }

            let stage_id = yaml_get(st_node, "stage")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("stage_{}", s_idx + 1));
            let stage_slug = sanitize_id(&stage_id);
            if !ir.stages.contains(&stage_slug) {
                ir.stages.push(stage_slug.clone());
            }

            let stage_line = line_index
                .find_substring(&stage_id, 1)
                .or_else(|| line_index.find_key("stage", 1))
                .unwrap_or(1);

            let stage_pool = {
                let p = parse_pool(yaml_get(st_node, "pool"));
                if p.is_empty() {
                    top_pool.clone()
                } else {
                    p
                }
            };
            let stage_condition = yaml_get(st_node, "condition").and_then(yaml_scalar_to_string);
            let stage_vars = parse_azure_variables(
                yaml_get(st_node, "variables"),
                &format!("{}.variables", st_path),
                stage_line,
                line_index,
                &mut ir,
            );

            // Resolve upstream stage jobs
            let upstream_jobs: Vec<String> = match yaml_get(st_node, "dependsOn") {
                Some(dep_node) => {
                    let dep_stages = yaml_string_list(dep_node);
                    let mut ups = Vec::new();
                    for ds in dep_stages {
                        if let Some(jlist) = stage_jobs_map
                            .get(&ds)
                            .or_else(|| stage_jobs_map.get(&sanitize_id(&ds)))
                        {
                            for j in jlist {
                                if !ups.contains(j) {
                                    ups.push(j.clone());
                                }
                            }
                        }
                    }
                    ups
                }
                None => prev_stage_jobs.clone(),
            };

            let jobs_in_stage = if let Some(jobs_arr) = yaml_get(st_node, "jobs").and_then(yaml_array)
            {
                parse_azure_jobs_list(
                    jobs_arr,
                    Some(&stage_slug),
                    &upstream_jobs,
                    stage_condition.as_deref(),
                    &stage_pool,
                    &stage_vars,
                    &container_resources,
                    &mut used_job_ids,
                    &format!("{}.jobs", st_path),
                    line_index,
                    &mut ir,
                    &mut diagnostics,
                )
            } else {
                Vec::new()
            };

            stage_jobs_map.insert(stage_id, jobs_in_stage.clone());
            stage_jobs_map.insert(stage_slug, jobs_in_stage.clone());
            if !jobs_in_stage.is_empty() {
                prev_stage_jobs = jobs_in_stage;
            }
        }
    } else if let Some(jobs_arr) = yaml_get(doc, "jobs").and_then(yaml_array) {
        if jobs_arr.is_empty() {
            return Err("Azure Pipelines 'jobs' array cannot be empty".to_string());
        }
        parse_azure_jobs_list(
            jobs_arr,
            None,
            &[],
            None,
            &top_pool,
            &IndexMap::new(),
            &container_resources,
            &mut used_job_ids,
            "jobs",
            line_index,
            &mut ir,
            &mut diagnostics,
        );
    } else if let Some(steps_arr) = yaml_get(doc, "steps").and_then(yaml_array) {
        if steps_arr.is_empty() {
            return Err("Azure Pipelines 'steps' array cannot be empty".to_string());
        }
        let mut job = Job::new("build".to_string(), "build".to_string());
        job.name = ir.name.clone().or_else(|| Some("Build".to_string()));
        job.runs_on = top_pool;
        job.container_image = ir.default_image.clone();
        let job_line = line_index.find_key("steps", 1).unwrap_or(1);
        job.source_line = Some(job_line);
        parse_azure_steps(
            steps_arr,
            &mut job,
            "steps",
            job_line,
            line_index,
            &mut ir,
            &mut diagnostics,
        );
        ir.jobs.push(job);
    } else {
        return Err(
            "Missing required top-level 'stages', 'jobs', or 'steps' array in Azure DevOps Pipelines YAML"
                .to_string(),
        );
    }

    if ir.jobs.is_empty() && ir.includes.is_empty() {
        return Err("No jobs or steps could be extracted from Azure DevOps Pipelines YAML".to_string());
    }

    // If container resources were defined but never explicitly attached to a job, expose as default_services
    if !container_resources.is_empty() && ir.jobs.iter().all(|j| j.services.is_empty()) {
        for svc in container_resources.into_values() {
            if !svc.image.is_empty() {
                ir.default_services.push(svc);
            }
        }
    }

    Ok(ParseOutput { ir, diagnostics })
}
