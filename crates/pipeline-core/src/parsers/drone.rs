use indexmap::IndexMap;
use std::collections::HashSet;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, CacheConfig, EnvironmentConfig, EnvValue, Job, PipelineIr, Service, Step,
    StepKind, Trigger,
};
use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::parsers::ParseOutput;
use crate::yaml_safe::{
    yaml_array, yaml_bool, yaml_get, yaml_hash, yaml_scalar_to_string, yaml_string_list,
    LineIndex, ParsedYaml,
};

#[derive(Debug, Default, Clone)]
struct ConditionFilter {
    include: Vec<String>,
    exclude: Vec<String>,
}

impl ConditionFilter {
    fn is_empty(&self) -> bool {
        self.include.is_empty() && self.exclude.is_empty()
    }
}

/// Parse a Drone CI 1.x condition field supporting scalar, list, or `{ include: [...], exclude: [...] }`.
fn parse_drone_filter(node: Option<&Yaml>) -> ConditionFilter {
    let Some(n) = node else {
        return ConditionFilter::default();
    };
    if let Some(h) = yaml_hash(n) {
        let include = h
            .get(&Yaml::String("include".to_string()))
            .map(yaml_string_list)
            .unwrap_or_default();
        let exclude = h
            .get(&Yaml::String("exclude".to_string()))
            .map(yaml_string_list)
            .unwrap_or_default();
        ConditionFilter { include, exclude }
    } else {
        ConditionFilter {
            include: yaml_string_list(n),
            exclude: Vec::new(),
        }
    }
}

/// Parse Drone `environment:` or `settings:` supporting plain values, lists, and `{ from_secret: ... }`.
fn parse_drone_env_or_settings(
    node: Option<&Yaml>,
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
                if let Some(secret_name) =
                    yaml_get(v, "from_secret").and_then(yaml_scalar_to_string)
                {
                    let trimmed = secret_name.trim().to_string();
                    if !trimmed.is_empty() {
                        ir.secrets_referenced.insert(trimmed.clone());
                        map.insert(key, EnvValue::SecretRef(trimmed));
                    }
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
        }
        Yaml::Array(arr) => {
            // Support legacy `KEY=VALUE` environment list format
            for item in arr {
                if let Some(s) = yaml_scalar_to_string(item) {
                    if let Some((k, v)) = s.split_once('=') {
                        let key = k.trim().to_string();
                        let val = v.to_string();
                        if val.contains("${") || val.starts_with('$') {
                            map.insert(key, EnvValue::Expression(val));
                        } else {
                            map.insert(key, EnvValue::Literal(val));
                        }
                    }
                }
            }
        }
        _ => {}
    }
    map
}

fn push_privileged_blocker(
    diags: &mut Vec<Diagnostic>,
    path: String,
    line: Option<usize>,
    detail_en: String,
    detail_de: String,
) {
    diags.push(Diagnostic {
        code: "PL-SEC-PERMISSIONS-LOSS".to_string(),
        severity: Severity::Blocker,
        status: FeatureStatus::Blocked,
        feature: "permissions".to_string(),
        source_line: line,
        source_path: path,
        message_en: detail_en,
        message_de: detail_de,
        manual_step_en:
            "Remove privileged container execution / host volume mounts, or explicitly configure rootless builds (e.g. Kaniko/Buildah) and isolated self-hosted runners on the target platform."
                .to_string(),
        manual_step_de:
            "Entfernen Sie privilegierte Container-Ausführung bzw. Host-Volume-Mounts, oder konfigurieren Sie rootless Builds (z. B. Kaniko/Buildah) und isolierte Self-Hosted-Runner auf der Zielplattform."
                .to_string(),
    });
}

fn extract_ref_branches_and_tags(refs: &ConditionFilter) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut branches = Vec::new();
    let mut branches_ignore = Vec::new();
    let mut tags = Vec::new();

    for r in &refs.include {
        if let Some(b) = r.strip_prefix("refs/heads/") {
            branches.push(b.to_string());
        } else if let Some(t) = r.strip_prefix("refs/tags/") {
            tags.push(t.to_string());
        }
    }
    for r in &refs.exclude {
        if let Some(b) = r.strip_prefix("refs/heads/") {
            branches_ignore.push(b.to_string());
        }
    }
    (branches, branches_ignore, tags)
}

/// Parse top-level Drone `trigger:` block into IR triggers.
/// Returns `(has_promote_trigger, promote_targets, only_promote)`.
fn parse_drone_trigger(trigger_node: &Yaml, ir: &mut PipelineIr) -> (bool, Vec<String>, bool) {
    let event_filter = parse_drone_filter(yaml_get(trigger_node, "event"));
    let branch_filter = parse_drone_filter(yaml_get(trigger_node, "branch"));
    let ref_filter = parse_drone_filter(yaml_get(trigger_node, "ref"));
    let cron_filter = parse_drone_filter(yaml_get(trigger_node, "cron"));
    let target_filter = parse_drone_filter(yaml_get(trigger_node, "target"));
    let _status_filter = parse_drone_filter(yaml_get(trigger_node, "status"));

    let (ref_branches, ref_branches_ignore, ref_tags) = extract_ref_branches_and_tags(&ref_filter);

    let mut branches = branch_filter.include;
    for b in ref_branches {
        if !branches.contains(&b) {
            branches.push(b);
        }
    }
    let mut branches_ignore = branch_filter.exclude;
    for b in ref_branches_ignore {
        if !branches_ignore.contains(&b) {
            branches_ignore.push(b);
        }
    }

    let targets = if target_filter.include.is_empty() {
        vec!["production".to_string()]
    } else {
        target_filter.include.clone()
    };

    let mut has_promote = false;
    let mut non_promote_count = 0usize;

    if event_filter.include.is_empty() {
        if !ref_tags.is_empty() && branches.is_empty() {
            ir.triggers.push(Trigger::Tag { tags: ref_tags });
        } else {
            ir.triggers.push(Trigger::Push {
                branches,
                branches_ignore,
                tags: ref_tags,
                paths: Vec::new(),
                paths_ignore: Vec::new(),
            });
        }
        return (false, Vec::new(), false);
    }

    for ev in &event_filter.include {
        match ev.trim().to_ascii_lowercase().as_str() {
            "push" => {
                non_promote_count += 1;
                ir.triggers.push(Trigger::Push {
                    branches: branches.clone(),
                    branches_ignore: branches_ignore.clone(),
                    tags: ref_tags.clone(),
                    paths: Vec::new(),
                    paths_ignore: Vec::new(),
                });
            }
            "pull_request" => {
                non_promote_count += 1;
                ir.triggers.push(Trigger::PullRequest {
                    branches: branches.clone(),
                    paths: Vec::new(),
                    types: Vec::new(),
                });
            }
            "tag" => {
                non_promote_count += 1;
                ir.triggers.push(Trigger::Tag {
                    tags: if ref_tags.is_empty() {
                        vec!["v*".to_string()]
                    } else {
                        ref_tags.clone()
                    },
                });
            }
            "cron" => {
                non_promote_count += 1;
                ir.triggers.push(Trigger::Schedule {
                    crons: if cron_filter.include.is_empty() {
                        vec!["0 2 * * *".to_string()]
                    } else {
                        cron_filter.include.clone()
                    },
                });
            }
            "promote" | "rollback" => {
                has_promote = true;
                ir.triggers.push(Trigger::Deployment {
                    environments: targets.clone(),
                });
            }
            "custom" => {
                non_promote_count += 1;
                ir.triggers.push(Trigger::Manual {
                    inputs: IndexMap::new(),
                });
            }
            other => {
                non_promote_count += 1;
                ir.triggers.push(Trigger::Custom {
                    name: other.to_string(),
                });
            }
        }
    }

    (has_promote, targets, has_promote && non_promote_count == 0)
}

/// Inspect top-level Drone `volumes:` for host bind mounts (`host: { path: ... }`).
/// Returns the set of volume names backed by host paths.
fn scan_top_level_volumes(
    doc: &Yaml,
    line_index: &LineIndex,
    diags: &mut Vec<Diagnostic>,
) -> HashSet<String> {
    let mut host_volumes = HashSet::new();
    let Some(vols) = yaml_get(doc, "volumes").and_then(yaml_array) else {
        return host_volumes;
    };

    for (idx, item) in vols.iter().enumerate() {
        let name = yaml_get(item, "name")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_else(|| format!("volume_{}", idx + 1));
        if let Some(host_node) = yaml_get(item, "host") {
            let host_path = yaml_get(host_node, "path")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| "<host-path>".to_string());
            let line = line_index
                .find_substring(&host_path, 1)
                .or_else(|| line_index.find_substring(&name, 1))
                .or_else(|| line_index.find_key("volumes", 1));
            host_volumes.insert(name.clone());
            push_privileged_blocker(
                diags,
                format!("volumes.{}", name),
                line,
                format!(
                    "Drone CI host volume '{}' mounts host path '{}' into pipeline containers; host mounts bypass runner isolation and require manual security review.",
                    name, host_path
                ),
                format!(
                    "Das Drone-CI-Host-Volume '{}' bindet den Host-Pfad '{}' in Pipeline-Container ein; Host-Mounts umgehen die Runner-Isolation und erfordern eine manuelle Sicherheitsprüfung.",
                    name, host_path
                ),
            );
        }
    }

    host_volumes
}

/// Check a step or service's `volumes:` for inline host bind mounts or references to host volumes.
fn check_step_host_volumes(
    node: &Yaml,
    owner_path: &str,
    step_line: Option<usize>,
    host_volumes: &HashSet<String>,
    line_index: &LineIndex,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(vols) = yaml_get(node, "volumes").and_then(yaml_array) else {
        return;
    };
    let search_from = step_line.unwrap_or(1);
    for item in vols {
        if let Some(s) = yaml_scalar_to_string(item) {
            // Inline Docker bind mount like "/var/run/docker.sock:/var/run/docker.sock"
            if s.contains(':') {
                let line = line_index
                    .find_substring(&s, search_from)
                    .or(step_line);
                push_privileged_blocker(
                    diags,
                    format!("{}.volumes", owner_path),
                    line,
                    format!(
                        "Step mounts host volume '{}' directly into the container; host bind mounts require elevated runner privileges and cannot be safely auto-converted.",
                        s
                    ),
                    format!(
                        "Der Schritt bindet das Host-Volume '{}' direkt in den Container ein; Host-Bind-Mounts erfordern erhöhte Runner-Rechte und können nicht sicher automatisch konvertiert werden.",
                        s
                    ),
                );
            }
        } else if let Some(v_name) = yaml_get(item, "name").and_then(yaml_scalar_to_string) {
            let has_inline_host = yaml_get(item, "host").is_some();
            if has_inline_host || host_volumes.contains(&v_name) {
                // Only emit step-level blocker if inline host or if top-level wasn't already sufficient
                if has_inline_host {
                    let line = line_index
                        .find_substring(&v_name, search_from)
                        .or(step_line);
                    push_privileged_blocker(
                        diags,
                        format!("{}.volumes.{}", owner_path, v_name),
                        line,
                        format!(
                            "Step mounts host volume '{}' directly; host volume mounts bypass runner isolation.",
                            v_name
                        ),
                        format!(
                            "Der Schritt bindet das Host-Volume '{}' direkt ein; Host-Volume-Mounts umgehen die Runner-Isolation.",
                            v_name
                        ),
                    );
                }
            }
        }
    }
}

fn parse_drone_services(
    node: Option<&Yaml>,
    ir: &mut PipelineIr,
    host_volumes: &HashSet<String>,
    line_index: &LineIndex,
    diags: &mut Vec<Diagnostic>,
) -> Vec<Service> {
    let mut out = Vec::new();
    let Some(n) = node else {
        return out;
    };
    let items: Vec<(String, &Yaml)> = match n {
        Yaml::Array(arr) => arr
            .iter()
            .enumerate()
            .map(|(idx, item)| {
                let name = yaml_get(item, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| format!("service_{}", idx + 1));
                (name, item)
            })
            .collect(),
        Yaml::Hash(h) => h
            .iter()
            .filter_map(|(k, v)| yaml_scalar_to_string(k).map(|name| (name, v)))
            .collect(),
        _ => Vec::new(),
    };

    for (name, item) in items {
        let svc_id = sanitize_id(&name);
        let svc_line = line_index.find_substring(&name, 1);
        let image = yaml_get(item, "image")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_default();
        let ports = yaml_get(item, "ports")
            .map(yaml_string_list)
            .unwrap_or_default();
        let env = parse_drone_env_or_settings(yaml_get(item, "environment"), ir);
        let command = yaml_get(item, "commands")
            .or_else(|| yaml_get(item, "command"))
            .map(yaml_string_list)
            .unwrap_or_default();

        if yaml_get(item, "privileged").and_then(yaml_bool) == Some(true) {
            let line = line_index
                .find_key("privileged", svc_line.unwrap_or(1))
                .or(svc_line);
            push_privileged_blocker(
                diags,
                format!("services.{}.privileged", svc_id),
                line,
                format!(
                    "Drone CI service '{}' sets 'privileged: true', granting elevated host/Docker privileges that cannot be safely auto-replicated.",
                    name
                ),
                format!(
                    "Der Drone-CI-Service '{}' setzt 'privileged: true' und gewährt erhöhte Host-/Docker-Rechte, die nicht sicher automatisch repliziert werden können.",
                    name
                ),
            );
        }
        check_step_host_volumes(
            item,
            &format!("services.{}", svc_id),
            svc_line,
            host_volumes,
            line_index,
            diags,
        );

        out.push(Service {
            name: svc_id,
            image,
            ports,
            env,
            command,
        });
    }
    out
}

/// Extract step-level `when:` conditions, promotion approval gate flag, and target environment.
fn extract_drone_step_when(when_node: &Yaml) -> (Option<String>, bool, Option<String>) {
    let entries: Vec<&Yaml> = match when_node {
        Yaml::Array(arr) => arr.iter().collect(),
        Yaml::Hash(_) => vec![when_node],
        _ => return (None, false, None),
    };

    let mut cond_parts = Vec::new();
    let mut is_promote_or_manual = false;
    let mut deploy_env: Option<String> = None;

    for e in entries {
        let ev_filter = parse_drone_filter(yaml_get(e, "event"));
        let br_filter = parse_drone_filter(yaml_get(e, "branch"));
        let ref_filter = parse_drone_filter(yaml_get(e, "ref"));
        let target_filter = parse_drone_filter(yaml_get(e, "target"));
        let status_filter = parse_drone_filter(yaml_get(e, "status"));

        for ev in &ev_filter.include {
            match ev.trim().to_ascii_lowercase().as_str() {
                "promote" | "rollback" => {
                    is_promote_or_manual = true;
                    if deploy_env.is_none() {
                        deploy_env = Some("production".to_string());
                    }
                }
                "custom" => {
                    is_promote_or_manual = true;
                }
                "push" => cond_parts.push("DRONE_BUILD_EVENT == 'push'".to_string()),
                "pull_request" => {
                    cond_parts.push("DRONE_BUILD_EVENT == 'pull_request'".to_string())
                }
                "tag" => cond_parts.push("$DRONE_TAG".to_string()),
                _ => {}
            }
        }
        for ev in &ev_filter.exclude {
            if ev.trim().eq_ignore_ascii_case("pull_request") {
                cond_parts.push("DRONE_BUILD_EVENT != 'pull_request'".to_string());
            }
        }
        if let Some(b) = br_filter.include.first() {
            cond_parts.push(format!("DRONE_COMMIT_BRANCH == '{}'", b));
        }
        for r in &ref_filter.include {
            if let Some(t) = r.strip_prefix("refs/tags/") {
                let _ = t;
                cond_parts.push("$DRONE_TAG".to_string());
            } else if let Some(b) = r.strip_prefix("refs/heads/") {
                cond_parts.push(format!("DRONE_COMMIT_BRANCH == '{}'", b));
            }
        }
        if let Some(t) = target_filter.include.first() {
            deploy_env = Some(t.clone());
        }
        if !status_filter.is_empty()
            && status_filter
                .include
                .iter()
                .any(|s| s.eq_ignore_ascii_case("failure"))
        {
            cond_parts.push("failure()".to_string());
        }
    }

    let cond = if cond_parts.is_empty() {
        None
    } else {
        Some(cond_parts.join(" && "))
    };
    (cond, is_promote_or_manual, deploy_env)
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let doc = &parsed.doc;
    let line_index = &parsed.line_index;
    if yaml_hash(doc).is_none() {
        return Err("Expected top-level YAML mapping for Drone CI pipeline".to_string());
    }

    if let Some(kind) = yaml_get(doc, "kind").and_then(yaml_scalar_to_string) {
        let lower = kind.trim().to_ascii_lowercase();
        if lower != "pipeline" {
            return Err(format!(
                "Unsupported Drone CI document kind '{}'; expected 'kind: pipeline'",
                kind
            ));
        }
    }

    let mut ir = PipelineIr::new(Platform::DroneCi);
    let mut diagnostics: Vec<Diagnostic> = Vec::new();

    ir.name = yaml_get(doc, "name").and_then(yaml_scalar_to_string);

    let pipeline_type = yaml_get(doc, "type")
        .and_then(yaml_scalar_to_string)
        .unwrap_or_else(|| "docker".to_string());
    if !pipeline_type.eq_ignore_ascii_case("docker") {
        ir.top_level_labels
            .insert("drone_type".to_string(), pipeline_type.clone());
    }

    // Platform { os, arch }
    if let Some(plat_node) = yaml_get(doc, "platform") {
        if let Some(os) = yaml_get(plat_node, "os").and_then(yaml_scalar_to_string) {
            ir.top_level_labels.insert("os".to_string(), os);
        }
        if let Some(arch) = yaml_get(plat_node, "arch").and_then(yaml_scalar_to_string) {
            ir.top_level_labels.insert("arch".to_string(), arch);
        }
    }

    // Node selector labels
    if let Some(node_hash) = yaml_get(doc, "node").and_then(yaml_hash) {
        for (k, v) in node_hash {
            if let (Some(ks), Some(vs)) = (yaml_scalar_to_string(k), yaml_scalar_to_string(v)) {
                ir.top_level_labels.insert(ks, vs);
            }
        }
    }

    // Top-level trigger
    let (has_promote_trigger, promote_targets, only_promote_trigger) =
        if let Some(trig_node) = yaml_get(doc, "trigger") {
            parse_drone_trigger(trig_node, &mut ir)
        } else {
            ir.triggers.push(Trigger::Push {
                branches: Vec::new(),
                branches_ignore: Vec::new(),
                tags: Vec::new(),
                paths: Vec::new(),
                paths_ignore: Vec::new(),
            });
            (false, Vec::new(), false)
        };

    // Scan top-level host volumes before services & steps
    let host_volumes = scan_top_level_volumes(doc, line_index, &mut diagnostics);

    // Top-level services
    ir.default_services = parse_drone_services(
        yaml_get(doc, "services"),
        &mut ir,
        &host_volumes,
        line_index,
        &mut diagnostics,
    );

    // Required top-level `steps:` list
    let steps_arr = yaml_get(doc, "steps")
        .and_then(yaml_array)
        .ok_or_else(|| "Missing required top-level 'steps' array in Drone CI YAML".to_string())?;

    if steps_arr.is_empty() {
        return Err("Drone CI 'steps' array cannot be empty".to_string());
    }

    // Separate detached steps (`detach: true`) into background services, keeping regular steps for jobs
    let mut regular_steps: Vec<(String, &Yaml)> = Vec::new();
    let mut detached_ids: HashSet<String> = HashSet::new();

    for (idx, item) in steps_arr.iter().enumerate() {
        let orig_name = yaml_get(item, "name")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_else(|| format!("step_{}", idx + 1));
        let is_detached = yaml_get(item, "detach")
            .and_then(yaml_bool)
            .unwrap_or(false);

        if is_detached {
            let svc_id = sanitize_id(&orig_name);
            let step_line = line_index.find_substring(&orig_name, 1);
            let image = yaml_get(item, "image")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_default();
            let ports = yaml_get(item, "ports")
                .map(yaml_string_list)
                .unwrap_or_default();
            let env = parse_drone_env_or_settings(yaml_get(item, "environment"), &mut ir);
            let command = yaml_get(item, "commands")
                .map(yaml_string_list)
                .unwrap_or_default();

            if yaml_get(item, "privileged").and_then(yaml_bool) == Some(true) {
                let line = line_index
                    .find_key("privileged", step_line.unwrap_or(1))
                    .or(step_line);
                push_privileged_blocker(
                    &mut diagnostics,
                    format!("steps.{}.privileged", svc_id),
                    line,
                    format!(
                        "Detached Drone CI step '{}' sets 'privileged: true', granting elevated host/Docker privileges that cannot be safely auto-replicated.",
                        orig_name
                    ),
                    format!(
                        "Der losgelöste Drone-CI-Schritt '{}' setzt 'privileged: true' und gewährt erhöhte Host-/Docker-Rechte, die nicht sicher automatisch repliziert werden können.",
                        orig_name
                    ),
                );
            }
            check_step_host_volumes(
                item,
                &format!("steps.{}", svc_id),
                step_line,
                &host_volumes,
                line_index,
                &mut diagnostics,
            );

            detached_ids.insert(svc_id.clone());
            ir.default_services.push(Service {
                name: svc_id,
                image,
                ports,
                env,
                command,
            });
        } else {
            regular_steps.push((orig_name, item));
        }
    }

    if regular_steps.is_empty() {
        return Err("Drone CI pipeline contains only detached service steps and no runnable steps".to_string());
    }

    // Check if any step uses explicit `depends_on` (Drone 1.x DAG mode)
    let uses_dag = regular_steps
        .iter()
        .any(|(_, node)| yaml_get(node, "depends_on").is_some());

    let mut prev_job_id: Option<String> = None;
    let mut any_step_promote = false;

    for (orig_name, step_node) in regular_steps {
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

        // Map platform / node labels into runner hints
        if let (Some(os), Some(arch)) = (
            ir.top_level_labels.get("os"),
            ir.top_level_labels.get("arch"),
        ) {
            job.runs_on.push(format!("{}/{}", os, arch));
        }
        if !pipeline_type.eq_ignore_ascii_case("docker") {
            job.runs_on.push(format!("drone-{}", pipeline_type));
        }

        // Security: privileged: true on step
        if yaml_get(step_node, "privileged").and_then(yaml_bool) == Some(true) {
            let line = line_index
                .find_key("privileged", step_line.unwrap_or(1))
                .or(step_line);
            push_privileged_blocker(
                &mut diagnostics,
                format!("steps.{}.privileged", job_id),
                line,
                format!(
                    "Drone CI step '{}' sets 'privileged: true', granting elevated host/Docker privileges that cannot be safely auto-replicated.",
                    orig_name
                ),
                format!(
                    "Der Drone-CI-Schritt '{}' setzt 'privileged: true' und gewährt erhöhte Host-/Docker-Rechte, die nicht sicher automatisch repliziert werden können.",
                    orig_name
                ),
            );
        }

        // Security: step host volumes
        check_step_host_volumes(
            step_node,
            &format!("steps.{}", job_id),
            step_line,
            &host_volumes,
            line_index,
            &mut diagnostics,
        );

        // Dependencies
        if uses_dag {
            if let Some(deps) = yaml_get(step_node, "depends_on") {
                job.needs = yaml_string_list(deps)
                    .into_iter()
                    .map(|d| sanitize_id(&d))
                    .filter(|d| !detached_ids.contains(d))
                    .collect();
            }
        } else if let Some(ref prev) = prev_job_id {
            job.needs.push(prev.clone());
        }
        prev_job_id = Some(job_id.clone());

        // Environment & secrets
        job.env = parse_drone_env_or_settings(yaml_get(step_node, "environment"), &mut ir);

        // Failure ignore
        if let Some(fail) = yaml_get(step_node, "failure").and_then(yaml_scalar_to_string) {
            if fail.trim().eq_ignore_ascii_case("ignore") {
                job.continue_on_error = true;
            }
        }

        // Step-level `when:`
        if let Some(when_node) = yaml_get(step_node, "when") {
            let (cond, is_promote, deploy_env) = extract_drone_step_when(when_node);
            job.condition = cond;
            if is_promote {
                any_step_promote = true;
                job.manual_approval = true;
                let env_name = deploy_env.unwrap_or_else(|| {
                    promote_targets
                        .first()
                        .cloned()
                        .unwrap_or_else(|| "production".to_string())
                });
                job.environment = Some(EnvironmentConfig {
                    name: env_name.clone(),
                    url: None,
                    source_line: step_line,
                });
                // Ensure top-level IR triggers include Trigger::Deployment if not already present
                if !ir
                    .triggers
                    .iter()
                    .any(|t| matches!(t, Trigger::Deployment { .. }))
                {
                    ir.triggers.push(Trigger::Deployment {
                        environments: vec![env_name],
                    });
                }
            } else if let Some(env_name) = deploy_env {
                job.environment = Some(EnvironmentConfig {
                    name: env_name,
                    url: None,
                    source_line: step_line,
                });
            }
        }

        let commands = yaml_get(step_node, "commands")
            .map(yaml_string_list)
            .unwrap_or_default();
        let settings = parse_drone_env_or_settings(yaml_get(step_node, "settings"), &mut ir);

        let step_kind = if !commands.is_empty() {
            // Preserve any secret refs from settings if both commands and settings were provided
            for (sk, sv) in &settings {
                if matches!(sv, EnvValue::SecretRef(_)) {
                    let key = format!("PLUGIN_{}", sk.to_ascii_uppercase().replace('-', "_"));
                    job.env.entry(key).or_insert_with(|| sv.clone());
                }
            }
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
        step.source_line = step_line;
        job.steps.push(step);

        ir.jobs.push(job);
    }

    // If top-level `trigger:` specifies `promote` (especially promote-only pipelines) and no step had explicit `when: event: promote`,
    // mark the final deployment step with `manual_approval = true` and `environment` so promotion gates are never silently dropped.
    if has_promote_trigger && !any_step_promote {
        let env_name = promote_targets
            .first()
            .cloned()
            .unwrap_or_else(|| "production".to_string());
        if only_promote_trigger {
            if let Some(last_job) = ir.jobs.last_mut() {
                last_job.manual_approval = true;
                if last_job.environment.is_none() {
                    last_job.environment = Some(EnvironmentConfig {
                        name: env_name,
                        url: None,
                        source_line: last_job.source_line,
                    });
                }
            }
        }
    }

    Ok(ParseOutput { ir, diagnostics })
}
