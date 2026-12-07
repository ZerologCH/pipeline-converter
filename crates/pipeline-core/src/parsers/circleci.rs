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
    yaml_array, yaml_get, yaml_hash, yaml_scalar_to_string, yaml_string_list, LineIndex,
    ParsedYaml,
};

fn shell_var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)").unwrap()
    })
}

fn is_circleci_builtin_var(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with("CIRCLE_")
        || matches!(
            upper.as_str(),
            "CI" | "CIRCLECI" | "HOME" | "PATH" | "PWD" | "USER" | "SHELL"
        )
}

fn extract_shell_secret_refs(text: &str, ir: &mut PipelineIr) {
    for cap in shell_var_regex().captures_iter(text) {
        let name = cap
            .get(1)
            .or_else(|| cap.get(2))
            .map(|m| m.as_str())
            .unwrap_or("");
        if !name.is_empty() && !is_circleci_builtin_var(name) && is_sensitive_key(name) {
            ir.secrets_referenced.insert(canonical_secret_name(name));
        }
    }
}

fn parse_circleci_env_value(key: &str, raw: &str, ir: &mut PipelineIr) -> EnvValue {
    let trimmed = raw.trim();
    let var_inner = trimmed
        .strip_prefix("${")
        .and_then(|s| s.strip_suffix('}'))
        .or_else(|| {
            trimmed
                .strip_prefix('$')
                .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        });

    if let Some(inner) = var_inner {
        if !is_circleci_builtin_var(inner) && (is_sensitive_key(key) || is_sensitive_key(inner)) {
            let canon = canonical_secret_name(inner);
            ir.secrets_referenced.insert(canon.clone());
            return EnvValue::SecretRef(canon);
        }
        return EnvValue::Expression(trimmed.to_string());
    }

    extract_shell_secret_refs(trimmed, ir);
    if trimmed.contains('$') || trimmed.contains("<<") {
        EnvValue::Expression(trimmed.to_string())
    } else {
        EnvValue::Literal(raw.to_string())
    }
}

fn parse_env_hash(node: Option<&Yaml>, ir: &mut PipelineIr) -> IndexMap<String, EnvValue> {
    let mut map = IndexMap::new();
    let Some(h) = node.and_then(yaml_hash) else {
        return map;
    };
    for (k, v) in h {
        if let (Some(key), Some(val)) = (yaml_scalar_to_string(k), yaml_scalar_to_string(v)) {
            let ev = parse_circleci_env_value(&key, &val, ir);
            map.insert(key, ev);
        }
    }
    map
}

fn derive_service_name(image: &str, idx: usize) -> String {
    let without_digest = image.split('@').next().unwrap_or(image);
    let without_tag = without_digest.split(':').next().unwrap_or(without_digest);
    let repo = without_tag.rsplit('/').next().unwrap_or(without_tag);
    let slug: String = repo
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let clean = slug.trim_matches(['-', '_']).to_string();
    if clean.is_empty() {
        format!("service-{}", idx)
    } else {
        clean
    }
}

#[derive(Debug, Clone, Default)]
struct ExecutorSpec {
    container_image: Option<String>,
    services: Vec<Service>,
    runs_on: Vec<String>,
    env: IndexMap<String, EnvValue>,
    working_directory: Option<String>,
}

fn parse_executor_fields(node: &Yaml, ir: &mut PipelineIr) -> ExecutorSpec {
    let mut spec = ExecutorSpec {
        working_directory: yaml_get(node, "working_directory").and_then(yaml_scalar_to_string),
        env: parse_env_hash(yaml_get(node, "environment"), ir),
        ..Default::default()
    };

    if let Some(docker_arr) = yaml_get(node, "docker").and_then(yaml_array) {
        for (idx, item) in docker_arr.iter().enumerate() {
            let Some(image) = yaml_get(item, "image").and_then(yaml_scalar_to_string) else {
                continue;
            };
            let item_env = parse_env_hash(yaml_get(item, "environment"), ir);
            if idx == 0 {
                spec.container_image = Some(image);
                for (k, v) in item_env {
                    spec.env.insert(k, v);
                }
            } else {
                let svc_name = yaml_get(item, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| derive_service_name(&image, idx));
                let cmd = yaml_get(item, "command")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                spec.services.push(Service {
                    name: svc_name,
                    image,
                    ports: Vec::new(),
                    env: item_env,
                    command: cmd,
                });
            }
        }
    }

    if let Some(machine_node) = yaml_get(node, "machine") {
        let is_enabled = match machine_node {
            Yaml::Boolean(b) => *b,
            Yaml::Hash(_) => true,
            _ => false,
        };
        if is_enabled {
            spec.runs_on.push("ubuntu-latest".to_string());
            if spec.container_image.is_none() {
                if let Some(img) = yaml_get(machine_node, "image").and_then(yaml_scalar_to_string) {
                    if img.to_ascii_lowercase().contains("ubuntu") {
                        spec.container_image = Some("ubuntu:24.04".to_string());
                    }
                }
            }
        }
    }

    if yaml_get(node, "macos").is_some() {
        spec.runs_on.push("macos-latest".to_string());
    }

    spec
}

#[derive(Debug, Clone)]
struct CircleJobTemplate {
    original_name: String,
    exec: ExecutorSpec,
    steps: Vec<Step>,
    caches: Vec<CacheConfig>,
    artifacts_upload: Vec<ArtifactConfig>,
    artifacts_download: Vec<ArtifactDownload>,
    source_line: Option<usize>,
}

fn parse_circleci_steps(
    steps_node: Option<&Yaml>,
    default_workdir: Option<&str>,
    job_name: &str,
    job_line: usize,
    ir: &mut PipelineIr,
    diags: &mut Vec<Diagnostic>,
    line_index: &LineIndex,
) -> (
    Vec<Step>,
    Vec<CacheConfig>,
    Vec<ArtifactConfig>,
    Vec<ArtifactDownload>,
) {
    let mut steps = Vec::new();
    let mut caches = Vec::new();
    let mut uploads = Vec::new();
    let mut downloads = Vec::new();
    let mut remote_docker_warned = false;

    let Some(arr) = steps_node.and_then(yaml_array) else {
        return (steps, caches, uploads, downloads);
    };

    for (idx, entry) in arr.iter().enumerate() {
        let step_path = format!("jobs.{}.steps[{}]", job_name, idx);
        // Short string form: `- checkout` or `- setup_remote_docker`
        if let Some(scalar) = yaml_scalar_to_string(entry) {
            match scalar.trim() {
                "checkout" => {
                    let mut st = Step::new(StepKind::Checkout {
                        fetch_depth: None,
                        raw_ref: None,
                        pin_state: None,
                    });
                    st.name = Some("Checkout code".to_string());
                    st.source_line = line_index.find_substring("checkout", job_line);
                    steps.push(st);
                }
                "setup_remote_docker" => {
                    if !remote_docker_warned {
                        remote_docker_warned = true;
                        diags.push(Diagnostic {
                            code: "PL-SEC-PERMISSIONS-LOSS".to_string(),
                            severity: Severity::Warning,
                            status: FeatureStatus::EquivalentWithConditions,
                            feature: "permissions".to_string(),
                            source_line: line_index.find_substring("setup_remote_docker", job_line),
                            source_path: step_path,
                            message_en: "CircleCI 'setup_remote_docker' provisions an isolated Docker daemon; verify rootless builder configuration (Kaniko/Buildah/Podman) on the target platform.".to_string(),
                            message_de: "CircleCI 'setup_remote_docker' stellt einen isolierten Docker-Daemon bereit; pruefen Sie Rootless-Builder-Konfigurationen (Kaniko/Buildah/Podman) auf der Zielplattform.".to_string(),
                            manual_step_en: "Use rootless container builders or dedicated build runners on the target CI platform instead of privileged Docker-in-Docker.".to_string(),
                            manual_step_de: "Verwenden Sie Rootless-Container-Builder oder dedizierte Build-Runner auf der Zielplattform statt privilegiertem Docker-in-Docker.".to_string(),
                        });
                    }
                }
                other => {
                    // Custom command or orb command with no args
                    let mut st = Step::new(StepKind::Plugin {
                        image: format!("circleci-command/{}", other),
                        settings: IndexMap::new(),
                    });
                    st.name = Some(other.to_string());
                    st.source_line = line_index.find_substring(other, job_line);
                    steps.push(st);
                }
            }
            continue;
        }

        let Some(h) = yaml_hash(entry) else {
            continue;
        };
        let Some((k_yaml, v_yaml)) = h.iter().next() else {
            continue;
        };
        let Some(step_type) = yaml_scalar_to_string(k_yaml) else {
            continue;
        };
        let step_line = line_index
            .find_key(&step_type, job_line)
            .or(Some(job_line));

        match step_type.as_str() {
            "checkout" => {
                let mut st = Step::new(StepKind::Checkout {
                    fetch_depth: None,
                    raw_ref: None,
                    pin_state: None,
                });
                st.name = Some("Checkout code".to_string());
                st.source_line = step_line;
                steps.push(st);
            }
            "run" => {
                if let Some(cmd_str) = yaml_scalar_to_string(v_yaml) {
                    extract_shell_secret_refs(&cmd_str, ir);
                    let cmds: Vec<String> = cmd_str
                        .lines()
                        .map(|l| l.trim_end().to_string())
                        .filter(|l| !l.trim().is_empty())
                        .collect();
                    let mut st = Step::new(StepKind::Run {
                        commands: if cmds.is_empty() {
                            vec![cmd_str]
                        } else {
                            cmds
                        },
                        shell: None,
                    });
                    st.working_directory = default_workdir.map(|s| s.to_string());
                    st.source_line = step_line;
                    steps.push(st);
                } else if yaml_hash(v_yaml).is_some() {
                    let name = yaml_get(v_yaml, "name").and_then(yaml_scalar_to_string);
                    let command_raw = yaml_get(v_yaml, "command")
                        .and_then(yaml_scalar_to_string)
                        .unwrap_or_default();
                    extract_shell_secret_refs(&command_raw, ir);
                    let cmds: Vec<String> = command_raw
                        .lines()
                        .map(|l| l.trim_end().to_string())
                        .filter(|l| !l.trim().is_empty())
                        .collect();
                    let shell = yaml_get(v_yaml, "shell").and_then(yaml_scalar_to_string);
                    let env = parse_env_hash(yaml_get(v_yaml, "environment"), ir);
                    let workdir = yaml_get(v_yaml, "working_directory")
                        .and_then(yaml_scalar_to_string)
                        .or_else(|| default_workdir.map(|s| s.to_string()));
                    let cond = match yaml_get(v_yaml, "when")
                        .and_then(yaml_scalar_to_string)
                        .as_deref()
                    {
                        Some("on_fail") => Some("failure()".to_string()),
                        Some("always") => Some("always()".to_string()),
                        _ => None,
                    };

                    let mut st = Step::new(StepKind::Run {
                        commands: if cmds.is_empty() {
                            vec!["echo noop".to_string()]
                        } else {
                            cmds
                        },
                        shell,
                    });
                    st.name = name;
                    st.env = env;
                    st.working_directory = workdir;
                    st.condition = cond;
                    st.source_line = step_line;
                    steps.push(st);
                }
            }
            "restore_cache" => {
                let mut keys = yaml_get(v_yaml, "keys")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                if let Some(single) = yaml_get(v_yaml, "key").and_then(yaml_scalar_to_string) {
                    keys.insert(0, single);
                }
                let primary_key = keys
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("cache-{}", job_name));
                let restore_keys = if keys.len() > 1 {
                    keys[1..].to_vec()
                } else {
                    Vec::new()
                };
                let cfg = CacheConfig {
                    key: primary_key,
                    restore_keys,
                    paths: Vec::new(),
                    policy: Some("pull".to_string()),
                    source_line: step_line,
                };
                caches.push(cfg.clone());
                let mut st = Step::new(StepKind::Cache(cfg));
                st.name = Some("Restore cache".to_string());
                st.source_line = step_line;
                steps.push(st);
            }
            "save_cache" => {
                let key = yaml_get(v_yaml, "key")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| format!("cache-{}", job_name));
                let paths = yaml_get(v_yaml, "paths")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                // Backfill paths into matching restore_cache entry if present
                if let Some(prev) = caches.iter_mut().find(|c| c.paths.is_empty()) {
                    prev.paths = paths.clone();
                }
                let cfg = CacheConfig {
                    key,
                    restore_keys: Vec::new(),
                    paths,
                    policy: Some("push".to_string()),
                    source_line: step_line,
                };
                caches.push(cfg.clone());
                let mut st = Step::new(StepKind::Cache(cfg));
                st.name = Some("Save cache".to_string());
                st.source_line = step_line;
                steps.push(st);
            }
            "persist_to_workspace" => {
                let root = yaml_get(v_yaml, "root")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| ".".to_string());
                let raw_paths = yaml_get(v_yaml, "paths")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                let paths: Vec<String> = if raw_paths.is_empty() {
                    vec![root]
                } else if root == "." || root.is_empty() {
                    raw_paths
                } else {
                    raw_paths
                        .into_iter()
                        .map(|p| format!("{}/{}", root.trim_end_matches('/'), p.trim_start_matches('/')))
                        .collect()
                };
                let art = ArtifactConfig {
                    name: "workspace".to_string(),
                    paths,
                    retention_days: None,
                    expire_in: None,
                    reports: IndexMap::new(),
                    source_line: step_line,
                };
                uploads.push(art.clone());
                let mut st = Step::new(StepKind::ArtifactUpload(art));
                st.name = Some("Persist to workspace".to_string());
                st.source_line = step_line;
                steps.push(st);
            }
            "attach_workspace" => {
                let at = yaml_get(v_yaml, "at")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| ".".to_string());
                let dl = ArtifactDownload {
                    name: Some("workspace".to_string()),
                    path: Some(at),
                    source_line: step_line,
                };
                downloads.push(dl.clone());
                let mut st = Step::new(StepKind::ArtifactDownload(dl));
                st.name = Some("Attach workspace".to_string());
                st.source_line = step_line;
                steps.push(st);
            }
            "store_artifacts" => {
                let path = yaml_get(v_yaml, "path")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "artifacts".to_string());
                let dest = yaml_get(v_yaml, "destination")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| sanitize_id(&path));
                let art = ArtifactConfig {
                    name: dest,
                    paths: vec![path],
                    retention_days: None,
                    expire_in: None,
                    reports: IndexMap::new(),
                    source_line: step_line,
                };
                uploads.push(art.clone());
                let mut st = Step::new(StepKind::ArtifactUpload(art));
                st.name = Some("Store artifacts".to_string());
                st.source_line = step_line;
                steps.push(st);
            }
            "store_test_results" => {
                let path = yaml_get(v_yaml, "path")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "test-results".to_string());
                let mut reports = IndexMap::new();
                reports.insert("junit".to_string(), vec![path.clone()]);
                let art = ArtifactConfig {
                    name: "test-results".to_string(),
                    paths: vec![path],
                    retention_days: None,
                    expire_in: None,
                    reports,
                    source_line: step_line,
                };
                uploads.push(art.clone());
                let mut st = Step::new(StepKind::ArtifactUpload(art));
                st.name = Some("Store test results".to_string());
                st.source_line = step_line;
                steps.push(st);
            }
            "setup_remote_docker" => {
                if !remote_docker_warned {
                    remote_docker_warned = true;
                    diags.push(Diagnostic {
                        code: "PL-SEC-PERMISSIONS-LOSS".to_string(),
                        severity: Severity::Warning,
                        status: FeatureStatus::EquivalentWithConditions,
                        feature: "permissions".to_string(),
                        source_line: step_line,
                        source_path: step_path,
                        message_en: "CircleCI 'setup_remote_docker' provisions an isolated Docker daemon; verify rootless builder configuration (Kaniko/Buildah/Podman) on the target platform.".to_string(),
                        message_de: "CircleCI 'setup_remote_docker' stellt einen isolierten Docker-Daemon bereit; pruefen Sie Rootless-Builder-Konfigurationen (Kaniko/Buildah/Podman) auf der Zielplattform.".to_string(),
                        manual_step_en: "Use rootless container builders or dedicated build runners on the target CI platform instead of privileged Docker-in-Docker.".to_string(),
                        manual_step_de: "Verwenden Sie Rootless-Container-Builder oder dedizierte Build-Runner auf der Zielplattform statt privilegiertem Docker-in-Docker.".to_string(),
                    });
                }
            }
            other => {
                let settings = parse_env_hash(Some(v_yaml), ir);
                let mut st = Step::new(StepKind::Plugin {
                    image: format!("circleci-orb/{}", other),
                    settings,
                });
                st.name = Some(other.to_string());
                st.source_line = step_line;
                steps.push(st);
            }
        }
    }

    (steps, caches, uploads, downloads)
}

fn allocate_job_id(base: &str, used: &mut HashSet<String>) -> String {
    let clean = sanitize_id(base);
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

#[derive(Debug, Clone)]
struct ApprovalGateInfo {
    requires: Vec<String>,
    line: Option<usize>,
}

fn parse_workflow_filters(
    filters_node: &Yaml,
    branches_only: &mut Vec<String>,
    branches_ignore: &mut Vec<String>,
    tags_only: &mut Vec<String>,
) -> Option<String> {
    let mut job_conds: Vec<String> = Vec::new();
    if let Some(br) = yaml_get(filters_node, "branches") {
        let only = yaml_get(br, "only")
            .map(yaml_string_list)
            .unwrap_or_default();
        let ignore = yaml_get(br, "ignore")
            .map(yaml_string_list)
            .unwrap_or_default();
        for b in &only {
            if !b.starts_with('/') && !branches_only.contains(b) {
                branches_only.push(b.clone());
            }
        }
        for b in &ignore {
            if !b.starts_with('/') && !branches_ignore.contains(b) {
                branches_ignore.push(b.clone());
            }
        }
        if only.len() == 1 && !only[0].starts_with('/') {
            job_conds.push(format!("$CIRCLE_BRANCH == '{}'", only[0]));
        }
    }
    if let Some(tg) = yaml_get(filters_node, "tags") {
        let only = yaml_get(tg, "only")
            .map(yaml_string_list)
            .unwrap_or_default();
        for t in &only {
            if !tags_only.contains(t) {
                tags_only.push(t.clone());
            }
        }
        if !only.is_empty() && job_conds.is_empty() {
            job_conds.push("$CIRCLE_TAG".to_string());
        }
    }
    if job_conds.is_empty() {
        None
    } else {
        Some(job_conds.join(" && "))
    }
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let root = &parsed.doc;
    let line_index = &parsed.line_index;

    if yaml_hash(root).is_none() {
        return Err("CircleCI configuration root must be a YAML mapping".to_string());
    }

    let has_jobs = yaml_get(root, "jobs").and_then(yaml_hash).is_some();
    let has_workflows = yaml_get(root, "workflows").and_then(yaml_hash).is_some();
    if !has_jobs && !has_workflows {
        return Err(
            "Expected CircleCI configuration with top-level 'jobs' or 'workflows' mapping"
                .to_string(),
        );
    }

    let mut ir = PipelineIr::new(Platform::CircleCi);
    let mut diags: Vec<Diagnostic> = Vec::new();

    // 1. Orbs (external supply-chain modules — never fetched remotely)
    if let Some(orbs_h) = yaml_get(root, "orbs").and_then(yaml_hash) {
        for (k, v) in orbs_h {
            if let (Some(alias), Some(orb_ref)) =
                (yaml_scalar_to_string(k), yaml_scalar_to_string(v))
            {
                let line = line_index
                    .find_key(&alias, 1)
                    .or_else(|| line_index.find_key("orbs", 1));
                ir.includes.push(IncludeRef {
                    kind: "circleci_orb".to_string(),
                    reference: format!("{} ({})", orb_ref, alias),
                    source_line: line,
                    source_path: format!("orbs.{}", alias),
                });
            }
        }
    }

    // 2. Named executors
    let mut executors: HashMap<String, ExecutorSpec> = HashMap::new();
    if let Some(execs_h) = yaml_get(root, "executors").and_then(yaml_hash) {
        for (k, v) in execs_h {
            if let Some(name) = yaml_scalar_to_string(k) {
                let spec = parse_executor_fields(v, &mut ir);
                executors.insert(name, spec);
            }
        }
    }

    // 3. Job definitions
    let mut job_templates: IndexMap<String, CircleJobTemplate> = IndexMap::new();
    if let Some(jobs_h) = yaml_get(root, "jobs").and_then(yaml_hash) {
        for (k, v) in jobs_h {
            let Some(job_name) = yaml_scalar_to_string(k) else {
                continue;
            };
            let job_line = line_index.find_key(&job_name, 1).unwrap_or(1);

            let mut exec = ExecutorSpec::default();
            if let Some(exec_node) = yaml_get(v, "executor") {
                let exec_name = yaml_scalar_to_string(exec_node).or_else(|| {
                    yaml_get(exec_node, "name").and_then(yaml_scalar_to_string)
                });
                if let Some(en) = exec_name {
                    if let Some(found) = executors.get(&en) {
                        exec = found.clone();
                    }
                }
            }

            let own_exec = parse_executor_fields(v, &mut ir);
            if own_exec.container_image.is_some() {
                exec.container_image = own_exec.container_image;
            }
            if !own_exec.services.is_empty() {
                exec.services = own_exec.services;
            }
            if !own_exec.runs_on.is_empty() {
                exec.runs_on = own_exec.runs_on;
            }
            if own_exec.working_directory.is_some() {
                exec.working_directory = own_exec.working_directory;
            }
            for (ek, ev) in own_exec.env {
                exec.env.insert(ek, ev);
            }

            let (steps, caches, uploads, downloads) = parse_circleci_steps(
                yaml_get(v, "steps"),
                exec.working_directory.as_deref(),
                &job_name,
                job_line,
                &mut ir,
                &mut diags,
                line_index,
            );

            job_templates.insert(
                job_name.clone(),
                CircleJobTemplate {
                    original_name: job_name,
                    exec,
                    steps,
                    caches,
                    artifacts_upload: uploads,
                    artifacts_download: downloads,
                    source_line: Some(job_line),
                },
            );
        }
    }

    // 4. Workflows
    let mut used_ids: HashSet<String> = HashSet::new();
    let mut wf_branches_only: Vec<String> = Vec::new();
    let mut wf_branches_ignore: Vec<String> = Vec::new();
    let mut wf_tags_only: Vec<String> = Vec::new();
    let mut contexts_seen: Vec<String> = Vec::new();

    if let Some(workflows_h) = yaml_get(root, "workflows").and_then(yaml_hash) {
        for (wf_k, wf_v) in workflows_h {
            let Some(wf_name) = yaml_scalar_to_string(wf_k) else {
                continue;
            };
            if wf_name == "version" {
                continue;
            }
            if ir.name.is_none() {
                ir.name = Some(wf_name.clone());
            }

            // Schedule triggers
            if let Some(triggers_arr) = yaml_get(wf_v, "triggers").and_then(yaml_array) {
                let mut crons = Vec::new();
                for trig in triggers_arr {
                    if let Some(sched) = yaml_get(trig, "schedule") {
                        if let Some(cron) = yaml_get(sched, "cron").and_then(yaml_scalar_to_string)
                        {
                            crons.push(cron);
                        }
                        if let Some(f) = yaml_get(sched, "filters") {
                            let _ = parse_workflow_filters(
                                f,
                                &mut wf_branches_only,
                                &mut wf_branches_ignore,
                                &mut wf_tags_only,
                            );
                        }
                    }
                }
                if !crons.is_empty() {
                    ir.triggers.push(Trigger::Schedule { crons });
                }
            }

            let Some(wf_jobs) = yaml_get(wf_v, "jobs").and_then(yaml_array) else {
                continue;
            };

            // Pass 1: identify approval gates (`type: approval`) and invocation name mapping
            let mut approval_gates: HashMap<String, ApprovalGateInfo> = HashMap::new();
            let mut invocation_to_job_id: HashMap<String, String> = HashMap::new();
            let mut referenced_approvals: HashSet<String> = HashSet::new();

            struct RawInvocation<'a> {
                template_key: String,
                invocation_name: String,
                config: Option<&'a Yaml>,
                is_approval: bool,
                line: Option<usize>,
            }

            let mut raw_invocations: Vec<RawInvocation> = Vec::new();

            for entry in wf_jobs {
                if let Some(name) = yaml_scalar_to_string(entry) {
                    let line = line_index.find_substring(&name, 1);
                    let id = allocate_job_id(&name, &mut used_ids);
                    invocation_to_job_id.insert(name.clone(), id);
                    raw_invocations.push(RawInvocation {
                        template_key: name.clone(),
                        invocation_name: name,
                        config: None,
                        is_approval: false,
                        line,
                    });
                } else if let Some(h) = yaml_hash(entry) {
                    if let Some((k_yaml, v_yaml)) = h.iter().next() {
                        let Some(tpl_key) = yaml_scalar_to_string(k_yaml) else {
                            continue;
                        };
                        let inv_name = yaml_get(v_yaml, "name")
                            .and_then(yaml_scalar_to_string)
                            .unwrap_or_else(|| tpl_key.clone());
                        let is_approval = yaml_get(v_yaml, "type")
                            .and_then(yaml_scalar_to_string)
                            .map(|t| t.eq_ignore_ascii_case("approval"))
                            .unwrap_or(false);
                        let line = line_index.find_key(&tpl_key, 1);

                        if is_approval {
                            let reqs = yaml_get(v_yaml, "requires")
                                .map(yaml_string_list)
                                .unwrap_or_default();
                            approval_gates.insert(
                                inv_name.clone(),
                                ApprovalGateInfo {
                                    requires: reqs,
                                    line,
                                },
                            );
                        } else {
                            let id = allocate_job_id(&inv_name, &mut used_ids);
                            invocation_to_job_id.insert(inv_name.clone(), id);
                        }

                        raw_invocations.push(RawInvocation {
                            template_key: tpl_key,
                            invocation_name: inv_name,
                            config: Some(v_yaml),
                            is_approval,
                            line,
                        });
                    }
                }
            }

            // Pass 2: materialize IR jobs
            for inv in &raw_invocations {
                if inv.is_approval {
                    continue;
                }
                let job_id = invocation_to_job_id
                    .get(&inv.invocation_name)
                    .cloned()
                    .unwrap_or_else(|| sanitize_id(&inv.invocation_name));

                let mut job = Job::new(job_id, inv.invocation_name.clone());
                job.name = Some(inv.invocation_name.clone());

                if let Some(tpl) = job_templates.get(&inv.template_key) {
                    job.container_image = tpl.exec.container_image.clone();
                    job.services = tpl.exec.services.clone();
                    job.runs_on = tpl.exec.runs_on.clone();
                    job.env = tpl.exec.env.clone();
                    job.steps = tpl.steps.clone();
                    job.caches = tpl.caches.clone();
                    job.artifacts_upload = tpl.artifacts_upload.clone();
                    job.artifacts_download = tpl.artifacts_download.clone();
                    job.source_line = tpl.source_line.or(inv.line);
                } else {
                    // Orb job invoked directly in workflow
                    job.source_line = inv.line;
                    let mut st = Step::new(StepKind::Plugin {
                        image: format!("circleci-orb/{}", inv.template_key),
                        settings: IndexMap::new(),
                    });
                    st.name = Some(inv.template_key.clone());
                    st.source_line = inv.line;
                    job.steps.push(st);
                }

                if let Some(cfg) = inv.config {
                    // requires (resolve through approval gates)
                    let mut raw_reqs = yaml_get(cfg, "requires")
                        .map(yaml_string_list)
                        .unwrap_or_default();
                    let mut gate_env_name: Option<String> = None;
                    let mut gate_line: Option<usize> = None;

                    let mut resolved_needs: Vec<String> = Vec::new();
                    let mut i = 0;
                    while i < raw_reqs.len() {
                        let req = raw_reqs[i].clone();
                        i += 1;
                        if let Some(gate) = approval_gates.get(&req) {
                            referenced_approvals.insert(req.clone());
                            job.manual_approval = true;
                            gate_env_name = Some(req);
                            gate_line = gate.line;
                            for upstream in &gate.requires {
                                raw_reqs.push(upstream.clone());
                            }
                        } else if let Some(target_id) = invocation_to_job_id.get(&req) {
                            if !resolved_needs.contains(target_id) {
                                resolved_needs.push(target_id.clone());
                            }
                        } else {
                            let clean = sanitize_id(&req);
                            if !resolved_needs.contains(&clean) {
                                resolved_needs.push(clean);
                            }
                        }
                    }
                    job.needs = resolved_needs;

                    // context (CircleCI org secret contexts)
                    let ctxs = yaml_get(cfg, "context")
                        .map(yaml_string_list)
                        .unwrap_or_default();
                    for c in &ctxs {
                        if !contexts_seen.contains(c) {
                            contexts_seen.push(c.clone());
                        }
                    }

                    if job.manual_approval {
                        let env_name = ctxs
                            .first()
                            .cloned()
                            .or(gate_env_name)
                            .unwrap_or_else(|| "production".to_string());
                        job.environment = Some(EnvironmentConfig {
                            name: env_name,
                            url: None,
                            source_line: gate_line.or(inv.line),
                        });
                    }

                    // filters
                    if let Some(f) = yaml_get(cfg, "filters") {
                        let cond = parse_workflow_filters(
                            f,
                            &mut wf_branches_only,
                            &mut wf_branches_ignore,
                            &mut wf_tags_only,
                        );
                        if job.condition.is_none() {
                            job.condition = cond;
                        }
                    }

                    // matrix: { parameters: { k: [v1, v2] }, exclude: [...] }
                    if let Some(mat) = yaml_get(cfg, "matrix") {
                        let mut strategy = MatrixStrategy::default();
                        if let Some(params_h) = yaml_get(mat, "parameters").and_then(yaml_hash) {
                            for (pk, pv) in params_h {
                                if let Some(param_name) = yaml_scalar_to_string(pk) {
                                    let vals = yaml_string_list(pv);
                                    if !vals.is_empty() {
                                        strategy.dimensions.insert(param_name, vals);
                                    }
                                }
                            }
                        }
                        if let Some(excl_arr) = yaml_get(mat, "exclude").and_then(yaml_array) {
                            for ex in excl_arr {
                                if let Some(ex_h) = yaml_hash(ex) {
                                    let mut map = IndexMap::new();
                                    for (ek, ev) in ex_h {
                                        if let (Some(k), Some(v)) = (
                                            yaml_scalar_to_string(ek),
                                            yaml_scalar_to_string(ev),
                                        ) {
                                            map.insert(k, v);
                                        }
                                    }
                                    if !map.is_empty() {
                                        strategy.exclude.push(map);
                                    }
                                }
                            }
                        }
                        if !strategy.dimensions.is_empty() {
                            job.matrix = Some(strategy);
                        }
                    }
                }

                ir.jobs.push(job);
            }

            // Preserve any unreferenced standalone approval gate job so it is never silently dropped
            for (gate_name, gate_info) in &approval_gates {
                if !referenced_approvals.contains(gate_name) {
                    let id = allocate_job_id(gate_name, &mut used_ids);
                    let mut job = Job::new(id, gate_name.clone());
                    job.name = Some(gate_name.clone());
                    job.manual_approval = true;
                    job.environment = Some(EnvironmentConfig {
                        name: gate_name.clone(),
                        url: None,
                        source_line: gate_info.line,
                    });
                    job.needs = gate_info
                        .requires
                        .iter()
                        .filter_map(|r| invocation_to_job_id.get(r).cloned())
                        .collect();
                    job.steps.push(Step::new(StepKind::Run {
                        commands: vec![format!(
                            "echo \"Manual approval gate '{}'\"",
                            gate_name
                        )],
                        shell: None,
                    }));
                    job.source_line = gate_info.line;
                    ir.jobs.push(job);
                }
            }
        }
    } else {
        // No workflows block — instantiate all top-level jobs directly
        for (_, tpl) in &job_templates {
            let id = allocate_job_id(&tpl.original_name, &mut used_ids);
            let mut job = Job::new(id, tpl.original_name.clone());
            job.name = Some(tpl.original_name.clone());
            job.container_image = tpl.exec.container_image.clone();
            job.services = tpl.exec.services.clone();
            job.runs_on = tpl.exec.runs_on.clone();
            job.env = tpl.exec.env.clone();
            job.steps = tpl.steps.clone();
            job.caches = tpl.caches.clone();
            job.artifacts_upload = tpl.artifacts_upload.clone();
            job.artifacts_download = tpl.artifacts_download.clone();
            job.source_line = tpl.source_line;
            ir.jobs.push(job);
        }
    }

    if !contexts_seen.is_empty() {
        diags.push(Diagnostic {
            code: "PL-CIRCLECI-CONTEXT".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "secrets".to_string(),
            source_line: line_index.find_key("context", 1),
            source_path: "workflows.jobs.context".to_string(),
            message_en: format!(
                "CircleCI workflow references organization secret context(s): {}. Provision all required environment variables from these contexts in the target secret store.",
                contexts_seen.join(", ")
            ),
            message_de: format!(
                "Der CircleCI-Workflow referenziert Organisations-Secret-Context(s): {}. Hinterlegen Sie alle benoetigten Umgebungsvariablen aus diesen Contexts im Ziel-Secret-Store.",
                contexts_seen.join(", ")
            ),
            manual_step_en: format!(
                "Audit CircleCI context(s) ({}) and recreate every required secret in the target CI platform with least-privilege scope.",
                contexts_seen.join(", ")
            ),
            manual_step_de: format!(
                "Pruefen Sie die CircleCI-Context(s) ({}) und legen Sie jedes benoetigte Secret im Ziel-Secret-Store mit minimalen Berechtigungen neu an.",
                contexts_seen.join(", ")
            ),
        });
    }

    if !wf_tags_only.is_empty() {
        ir.triggers.push(Trigger::Tag {
            tags: wf_tags_only,
        });
    }
    if ir.triggers.is_empty() || !wf_branches_only.is_empty() || !wf_branches_ignore.is_empty() {
        ir.triggers.insert(
            0,
            Trigger::Push {
                branches: wf_branches_only,
                branches_ignore: wf_branches_ignore,
                tags: Vec::new(),
                paths: Vec::new(),
                paths_ignore: Vec::new(),
            },
        );
    }

    if ir.jobs.is_empty() {
        return Err("No jobs found in CircleCI configuration".to_string());
    }

    Ok(ParseOutput {
        ir,
        diagnostics: diags,
    })
}
