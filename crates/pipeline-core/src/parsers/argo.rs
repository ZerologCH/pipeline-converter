use indexmap::IndexMap;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, ArtifactConfig, ArtifactDownload, EnvValue, EnvironmentConfig, IncludeRef, Job,
    MatrixStrategy, PipelineIr, Service, Step, StepKind, Trigger,
};
use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::parsers::ParseOutput;
use crate::secrets::{canonical_secret_name, is_sensitive_key};
use crate::yaml_safe::{
    yaml_array, yaml_bool, yaml_get, yaml_hash, yaml_scalar_to_string, yaml_string_list, yaml_u32,
    LineIndex, ParsedYaml,
};

fn shell_var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)").unwrap()
    })
}

fn is_argo_builtin_var(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "HOME" | "PATH" | "PWD" | "USER" | "SHELL" | "CI"
    )
}

fn extract_shell_secret_refs(text: &str, ir: &mut PipelineIr) {
    for cap in shell_var_regex().captures_iter(text) {
        let name = cap
            .get(1)
            .or_else(|| cap.get(2))
            .map(|m| m.as_str())
            .unwrap_or("");
        if !name.is_empty() && !is_argo_builtin_var(name) && is_sensitive_key(name) {
            ir.secrets_referenced.insert(canonical_secret_name(name));
        }
    }
}

fn push_privileged_blocker(
    diags: &mut Vec<Diagnostic>,
    path: String,
    line: Option<usize>,
    scope_label: &str,
) {
    diags.push(Diagnostic {
        code: "PL-SEC-PERMISSIONS-LOSS".to_string(),
        severity: Severity::Blocker,
        status: FeatureStatus::Blocked,
        feature: "permissions".to_string(),
        source_line: line,
        source_path: path,
        message_en: format!(
            "Argo Workflows {} enables 'securityContext.privileged: true'; privileged container execution cannot be safely migrated without explicit runner isolation.",
            scope_label
        ),
        message_de: format!(
            "Argo Workflows {} aktiviert 'securityContext.privileged: true'; privilegierte Container-Ausfuehrung kann ohne explizite Runner-Isolation nicht sicher migriert werden.",
            scope_label
        ),
        manual_step_en:
            "Remove 'privileged: true' and use rootless container builders (e.g. Kaniko/Buildah) or isolated runners with minimal Kubernetes PodSecurity policies."
                .to_string(),
        manual_step_de:
            "Entfernen Sie 'privileged: true' und verwenden Sie Rootless-Container-Builder (z. B. Kaniko/Buildah) oder isolierte Runner mit minimalen Kubernetes-PodSecurity-Richtlinien."
                .to_string(),
    });
}

fn check_security_context(
    node: &Yaml,
    path: &str,
    line: Option<usize>,
    scope_label: &str,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(sc) = yaml_get(node, "securityContext") {
        if yaml_get(sc, "privileged").and_then(yaml_bool) == Some(true) {
            push_privileged_blocker(
                diags,
                format!("{}.securityContext.privileged", path),
                line,
                scope_label,
            );
        }
    }
}

fn parse_k8s_env_list(node: Option<&Yaml>, ir: &mut PipelineIr) -> IndexMap<String, EnvValue> {
    let mut map = IndexMap::new();
    let Some(arr) = node.and_then(yaml_array) else {
        return map;
    };
    for item in arr {
        let Some(name) = yaml_get(item, "name").and_then(yaml_scalar_to_string) else {
            continue;
        };
        if let Some(vf) = yaml_get(item, "valueFrom") {
            if let Some(skr) = yaml_get(vf, "secretKeyRef") {
                let key_name = yaml_get(skr, "key")
                    .and_then(yaml_scalar_to_string)
                    .or_else(|| yaml_get(skr, "name").and_then(yaml_scalar_to_string))
                    .unwrap_or_else(|| name.clone());
                let canon = canonical_secret_name(&key_name);
                ir.secrets_referenced.insert(canon.clone());
                map.insert(name, EnvValue::SecretRef(canon));
                continue;
            }
            if let Some(cmr) = yaml_get(vf, "configMapKeyRef") {
                let cm_key = yaml_get(cmr, "key")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| name.clone());
                map.insert(name, EnvValue::Expression(format!("${{{}}}", cm_key)));
                continue;
            }
        }
        if let Some(val) = yaml_get(item, "value").and_then(yaml_scalar_to_string) {
            let trimmed = val.trim();
            if trimmed.contains("{{") || trimmed.starts_with('$') {
                extract_shell_secret_refs(trimmed, ir);
                map.insert(name, EnvValue::Expression(val));
            } else {
                map.insert(name, EnvValue::Literal(val));
            }
        }
    }
    map
}

fn parse_k8s_env_from(node: Option<&Yaml>, ir: &mut PipelineIr) {
    let Some(arr) = node.and_then(yaml_array) else {
        return;
    };
    for item in arr {
        if let Some(sr) = yaml_get(item, "secretRef") {
            if let Some(name) = yaml_get(sr, "name").and_then(yaml_scalar_to_string) {
                ir.secrets_referenced.insert(canonical_secret_name(&name));
            }
        }
    }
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

fn is_suspend_template(tpl: &Yaml) -> bool {
    yaml_get(tpl, "suspend").is_some()
}

fn parse_with_items(node: &Yaml) -> Option<MatrixStrategy> {
    let arr = yaml_array(node)?;
    if arr.is_empty() {
        return None;
    }
    let mut strategy = MatrixStrategy::default();
    let all_hashes = arr.iter().all(|v| yaml_hash(v).is_some());
    if all_hashes {
        let mut dim_vals: IndexMap<String, Vec<String>> = IndexMap::new();
        for item in arr {
            if let Some(h) = yaml_hash(item) {
                for (k, v) in h {
                    if let (Some(key), Some(val)) =
                        (yaml_scalar_to_string(k), yaml_scalar_to_string(v))
                    {
                        let entry = dim_vals.entry(key).or_default();
                        if !entry.contains(&val) {
                            entry.push(val);
                        }
                    }
                }
            }
        }
        strategy.dimensions = dim_vals;
    } else {
        let vals: Vec<String> = arr.iter().filter_map(yaml_scalar_to_string).collect();
        if !vals.is_empty() {
            strategy.dimensions.insert("item".to_string(), vals);
        }
    }
    if strategy.dimensions.is_empty() {
        None
    } else {
        Some(strategy)
    }
}

fn extract_depends_names(depends_expr: &str) -> Vec<String> {
    // Parse Argo `depends: "lint && test.Succeeded"` -> ["lint", "test"]
    let mut out = Vec::new();
    for raw in depends_expr.split(|c: char| {
        c.is_whitespace() || matches!(c, '&' | '|' | '(' | ')' | '!')
    }) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let task_name = trimmed.split('.').next().unwrap_or(trimmed);
        if !task_name.is_empty() && !out.contains(&task_name.to_string()) {
            out.push(task_name.to_string());
        }
    }
    out
}

fn populate_job_from_template(
    tpl: &Yaml,
    job: &mut Job,
    tpl_path: &str,
    tpl_line: usize,
    ir: &mut PipelineIr,
    diags: &mut Vec<Diagnostic>,
    line_index: &LineIndex,
) {
    // Template-level securityContext
    check_security_context(
        tpl,
        tpl_path,
        Some(tpl_line),
        &format!("template '{}'", job.original_id),
        diags,
    );

    if let Some(secs) = yaml_get(tpl, "activeDeadlineSeconds").and_then(yaml_u32) {
        job.timeout_minutes = Some(secs.div_ceil(60).max(1));
    }

    if let Some(co) = yaml_get(tpl, "continueOn") {
        if yaml_get(co, "failed").and_then(yaml_bool) == Some(true)
            || yaml_get(co, "error").and_then(yaml_bool) == Some(true)
        {
            job.continue_on_error = true;
        }
    }

    // Input artifacts
    if let Some(inputs) = yaml_get(tpl, "inputs") {
        if let Some(arts) = yaml_get(inputs, "artifacts").and_then(yaml_array) {
            for a in arts {
                let name = yaml_get(a, "name").and_then(yaml_scalar_to_string);
                let path = yaml_get(a, "path").and_then(yaml_scalar_to_string);
                let dl = ArtifactDownload {
                    name: name.clone(),
                    path: path.clone(),
                    source_line: Some(tpl_line),
                };
                job.artifacts_download.push(dl.clone());
                let mut st = Step::new(StepKind::ArtifactDownload(dl));
                st.name = Some(format!(
                    "Download artifact {}",
                    name.as_deref().unwrap_or("input")
                ));
                st.source_line = Some(tpl_line);
                job.steps.push(st);
            }
        }
    }

    // Sidecars
    if let Some(sidecars) = yaml_get(tpl, "sidecars").and_then(yaml_array) {
        for (idx, sc) in sidecars.iter().enumerate() {
            let sc_name = yaml_get(sc, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("sidecar-{}", idx + 1));
            let sc_image = yaml_get(sc, "image")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| "busybox:latest".to_string());
            let sc_line = line_index
                .find_substring(&sc_name, tpl_line)
                .or(Some(tpl_line));

            check_security_context(
                sc,
                &format!("{}.sidecars[{}]", tpl_path, idx),
                sc_line,
                &format!("sidecar '{}'", sc_name),
                diags,
            );

            let sc_env = parse_k8s_env_list(yaml_get(sc, "env"), ir);
            parse_k8s_env_from(yaml_get(sc, "envFrom"), ir);
            let cmd = yaml_get(sc, "command")
                .map(yaml_string_list)
                .unwrap_or_default();
            job.services.push(Service {
                name: sc_name,
                image: sc_image,
                ports: Vec::new(),
                env: sc_env,
                command: cmd,
            });
        }
    }

    // Script template
    if let Some(script_node) = yaml_get(tpl, "script") {
        let img = yaml_get(script_node, "image").and_then(yaml_scalar_to_string);
        if job.container_image.is_none() {
            job.container_image = img.clone();
        }
        check_security_context(
            script_node,
            &format!("{}.script", tpl_path),
            line_index.find_key("script", tpl_line).or(Some(tpl_line)),
            &format!("script template '{}'", job.original_id),
            diags,
        );

        let step_env = parse_k8s_env_list(yaml_get(script_node, "env"), ir);
        parse_k8s_env_from(yaml_get(script_node, "envFrom"), ir);
        let workdir = yaml_get(script_node, "workingDir").and_then(yaml_scalar_to_string);
        let cmd_shell = yaml_get(script_node, "command")
            .map(yaml_string_list)
            .and_then(|v| v.first().cloned());

        let source_raw = yaml_get(script_node, "source")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_default();
        extract_shell_secret_refs(&source_raw, ir);
        let cmds: Vec<String> = source_raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim_end().to_string())
            .collect();

        let mut st = Step::new(StepKind::Run {
            commands: if cmds.is_empty() {
                vec![format!("echo \"Argo script {}\"", job.original_id)]
            } else {
                cmds
            },
            shell: cmd_shell,
        });
        st.name = Some(job.name.clone().unwrap_or_else(|| job.original_id.clone()));
        st.image = img;
        st.env = step_env;
        st.working_directory = workdir;
        st.source_line = Some(tpl_line);
        job.steps.push(st);
    } else if let Some(container_node) = yaml_get(tpl, "container") {
        // Container template
        let img = yaml_get(container_node, "image").and_then(yaml_scalar_to_string);
        if job.container_image.is_none() {
            job.container_image = img.clone();
        }
        check_security_context(
            container_node,
            &format!("{}.container", tpl_path),
            line_index
                .find_key("container", tpl_line)
                .or(Some(tpl_line)),
            &format!("container template '{}'", job.original_id),
            diags,
        );

        let step_env = parse_k8s_env_list(yaml_get(container_node, "env"), ir);
        parse_k8s_env_from(yaml_get(container_node, "envFrom"), ir);
        let workdir = yaml_get(container_node, "workingDir").and_then(yaml_scalar_to_string);

        let cmd_parts = yaml_get(container_node, "command")
            .map(yaml_string_list)
            .unwrap_or_default();
        let arg_parts = yaml_get(container_node, "args")
            .map(yaml_string_list)
            .unwrap_or_default();

        let commands = if (cmd_parts == ["sh", "-c"] || cmd_parts == ["bash", "-c"])
            && arg_parts.len() == 1
        {
            extract_shell_secret_refs(&arg_parts[0], ir);
            arg_parts[0]
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.trim_end().to_string())
                .collect()
        } else {
            let mut combined = cmd_parts;
            combined.extend(arg_parts);
            if combined.is_empty() {
                vec![format!("echo \"Argo container {}\"", job.original_id)]
            } else {
                let joined = combined.join(" ");
                extract_shell_secret_refs(&joined, ir);
                vec![joined]
            }
        };

        let mut st = Step::new(StepKind::Run {
            commands,
            shell: None,
        });
        st.name = Some(job.name.clone().unwrap_or_else(|| job.original_id.clone()));
        st.image = img;
        st.env = step_env;
        st.working_directory = workdir;
        st.source_line = Some(tpl_line);
        job.steps.push(st);
    }

    // Output artifacts
    if let Some(outputs) = yaml_get(tpl, "outputs") {
        if let Some(arts) = yaml_get(outputs, "artifacts").and_then(yaml_array) {
            for a in arts {
                let name = yaml_get(a, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "artifact".to_string());
                let path = yaml_get(a, "path")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "/tmp/artifacts".to_string());
                let cfg = ArtifactConfig {
                    name: name.clone(),
                    paths: vec![path],
                    retention_days: None,
                    expire_in: None,
                    reports: IndexMap::new(),
                    source_line: Some(tpl_line),
                };
                job.artifacts_upload.push(cfg.clone());
                let mut st = Step::new(StepKind::ArtifactUpload(cfg));
                st.name = Some(format!("Upload artifact {}", name));
                st.source_line = Some(tpl_line);
                job.steps.push(st);
            }
        }
    }
}

fn select_argo_doc(docs: &[Yaml]) -> Option<(&Yaml, &str)> {
    for d in docs {
        let kind = yaml_get(d, "kind").and_then(yaml_scalar_to_string);
        if let Some(ref k) = kind {
            match k.as_str() {
                "Workflow" => return Some((d, "Workflow")),
                "WorkflowTemplate" => return Some((d, "WorkflowTemplate")),
                "ClusterWorkflowTemplate" => return Some((d, "ClusterWorkflowTemplate")),
                "CronWorkflow" => return Some((d, "CronWorkflow")),
                _ => {}
            }
        }
    }
    for d in docs {
        if yaml_get(d, "spec")
            .and_then(|s| yaml_get(s, "templates"))
            .is_some()
        {
            return Some((d, "Workflow"));
        }
    }
    None
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let line_index = &parsed.line_index;

    let Some((doc, kind)) = select_argo_doc(&parsed.docs) else {
        return Err(
            "Expected Kubernetes Argo Workflows resource (apiVersion: argoproj.io/v1alpha1, kind: Workflow, WorkflowTemplate, or CronWorkflow)"
                .to_string(),
        );
    };

    if let Some(api) = yaml_get(doc, "apiVersion").and_then(yaml_scalar_to_string) {
        if !api.starts_with("argoproj.io/") {
            return Err(format!(
                "Unexpected apiVersion '{}' for Argo Workflows (expected 'argoproj.io/v1alpha1')",
                api
            ));
        }
    }

    let mut ir = PipelineIr::new(Platform::ArgoWorkflows);
    let mut diags: Vec<Diagnostic> = Vec::new();

    if let Some(meta) = yaml_get(doc, "metadata") {
        ir.name = yaml_get(meta, "name")
            .or_else(|| yaml_get(meta, "generateName"))
            .and_then(yaml_scalar_to_string)
            .map(|s| s.trim_end_matches('-').to_string());
    }

    let Some(root_spec) = yaml_get(doc, "spec") else {
        return Err(format!("Argo {} is missing 'spec'", kind));
    };

    // Unwrap CronWorkflow `spec.schedule` + `spec.workflowSpec`
    let wf_spec = if kind == "CronWorkflow" {
        if let Some(sched) = yaml_get(root_spec, "schedule").and_then(yaml_scalar_to_string) {
            ir.triggers.push(Trigger::Schedule { crons: vec![sched] });
        }
        yaml_get(root_spec, "workflowSpec")
            .ok_or_else(|| "Argo CronWorkflow is missing 'spec.workflowSpec'".to_string())?
    } else {
        root_spec
    };

    // Workflow-level pod securityContext
    check_security_context(
        wf_spec,
        "spec",
        line_index.find_key("securityContext", 1),
        "workflow podSpec",
        &mut diags,
    );

    // Workflow arguments.parameters -> ir.env
    if let Some(args) = yaml_get(wf_spec, "arguments") {
        if let Some(params) = yaml_get(args, "parameters").and_then(yaml_array) {
            for p in params {
                if let (Some(pname), Some(pval)) = (
                    yaml_get(p, "name").and_then(yaml_scalar_to_string),
                    yaml_get(p, "value").and_then(yaml_scalar_to_string),
                ) {
                    let key = pname.to_ascii_uppercase().replace('-', "_");
                    if !matches!(key.as_str(), "BRANCH" | "REVISION") {
                        ir.env.insert(key, EnvValue::Literal(pval));
                    }
                }
            }
        }
    }

    let Some(templates_arr) = yaml_get(wf_spec, "templates").and_then(yaml_array) else {
        return Err("Argo Workflow 'spec.templates' is missing or empty".to_string());
    };
    if templates_arr.is_empty() {
        return Err("Argo Workflow 'spec.templates' is empty".to_string());
    }

    // Index templates by name
    let mut tpl_map: HashMap<String, (&Yaml, usize)> = HashMap::new();
    let mut first_tpl_name: Option<String> = None;
    for tpl in templates_arr {
        if let Some(tname) = yaml_get(tpl, "name").and_then(yaml_scalar_to_string) {
            let line = line_index.find_substring(&tname, 1).unwrap_or(1);
            if first_tpl_name.is_none() {
                first_tpl_name = Some(tname.clone());
            }
            tpl_map.insert(tname, (tpl, line));
        }
    }

    let entrypoint_name = yaml_get(wf_spec, "entrypoint")
        .and_then(yaml_scalar_to_string)
        .or(first_tpl_name)
        .ok_or_else(|| "Argo Workflow has no entrypoint or named templates".to_string())?;

    let (entry_tpl, entry_line) = tpl_map
        .get(&entrypoint_name)
        .copied()
        .ok_or_else(|| {
            format!(
                "Argo Workflow entrypoint template '{}' not found in spec.templates",
                entrypoint_name
            )
        })?;

    let mut used_ids: HashSet<String> = HashSet::new();

    if let Some(dag_node) = yaml_get(entry_tpl, "dag") {
        let Some(tasks_arr) = yaml_get(dag_node, "tasks").and_then(yaml_array) else {
            return Err("Argo DAG template is missing 'dag.tasks'".to_string());
        };

        // Pass 1: identify suspend approval gates and map non-suspend task names -> IDs
        let mut suspend_gates: HashMap<String, (Vec<String>, Option<usize>)> = HashMap::new();
        let mut task_to_id: HashMap<String, String> = HashMap::new();
        let mut referenced_suspends: HashSet<String> = HashSet::new();

        for (idx, task) in tasks_arr.iter().enumerate() {
            let tname = yaml_get(task, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("task-{}", idx + 1));
            let tpl_ref_name = yaml_get(task, "template").and_then(yaml_scalar_to_string);
            let is_suspend = tpl_ref_name
                .as_deref()
                .and_then(|n| tpl_map.get(n))
                .map(|(t, _)| is_suspend_template(t))
                .unwrap_or(false);

            let mut deps = yaml_get(task, "dependencies")
                .map(yaml_string_list)
                .unwrap_or_default();
            if let Some(dep_expr) = yaml_get(task, "depends").and_then(yaml_scalar_to_string) {
                for d in extract_depends_names(&dep_expr) {
                    if !deps.contains(&d) {
                        deps.push(d);
                    }
                }
            }

            if is_suspend {
                let line = line_index.find_substring(&tname, entry_line);
                suspend_gates.insert(tname, (deps, line));
            } else {
                let id = allocate_job_id(&tname, &mut used_ids);
                task_to_id.insert(tname, id);
            }
        }

        // Pass 2: materialize IR jobs for non-suspend tasks
        for (idx, task) in tasks_arr.iter().enumerate() {
            let tname = yaml_get(task, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("task-{}", idx + 1));
            if suspend_gates.contains_key(&tname) {
                continue;
            }
            let job_id = task_to_id
                .get(&tname)
                .cloned()
                .unwrap_or_else(|| sanitize_id(&tname));
            let task_line = line_index.find_substring(&tname, entry_line).unwrap_or(entry_line);

            let mut job = Job::new(job_id, tname.clone());
            job.name = Some(tname.clone());
            job.source_line = Some(task_line);

            // Resolve dependencies through suspend approval gates
            let mut raw_deps = yaml_get(task, "dependencies")
                .map(yaml_string_list)
                .unwrap_or_default();
            if let Some(dep_expr) = yaml_get(task, "depends").and_then(yaml_scalar_to_string) {
                for d in extract_depends_names(&dep_expr) {
                    if !raw_deps.contains(&d) {
                        raw_deps.push(d);
                    }
                }
            }

            let mut resolved_needs = Vec::new();
            let mut gate_name_opt: Option<String> = None;
            let mut gate_line_opt: Option<usize> = None;
            let mut i = 0;
            while i < raw_deps.len() {
                let dep = raw_deps[i].clone();
                i += 1;
                if let Some((gate_deps, g_line)) = suspend_gates.get(&dep) {
                    referenced_suspends.insert(dep.clone());
                    job.manual_approval = true;
                    gate_name_opt = Some(dep);
                    gate_line_opt = *g_line;
                    for gd in gate_deps {
                        raw_deps.push(gd.clone());
                    }
                } else if let Some(dep_id) = task_to_id.get(&dep) {
                    if !resolved_needs.contains(dep_id) {
                        resolved_needs.push(dep_id.clone());
                    }
                }
            }
            job.needs = resolved_needs;

            if job.manual_approval {
                job.environment = Some(EnvironmentConfig {
                    name: gate_name_opt.unwrap_or_else(|| "production".to_string()),
                    url: None,
                    source_line: gate_line_opt.or(Some(task_line)),
                });
            }

            if let Some(w) = yaml_get(task, "when").and_then(yaml_scalar_to_string) {
                job.condition = Some(w);
            }

            if let Some(wi) = yaml_get(task, "withItems") {
                job.matrix = parse_with_items(wi);
            } else if let Some(wp) = yaml_get(task, "withParam").and_then(yaml_scalar_to_string) {
                diags.push(Diagnostic {
                    code: "PL-FEAT-MATRIX-PARTIAL".to_string(),
                    severity: Severity::Warning,
                    status: FeatureStatus::Partial,
                    feature: "matrix".to_string(),
                    source_line: Some(task_line),
                    source_path: format!("spec.templates.{}.dag.tasks.{}.withParam", entrypoint_name, tname),
                    message_en: format!(
                        "Argo dynamic fan-out 'withParam: {}' on task '{}' cannot be statically expanded; verify matrix inputs manually.",
                        wp, tname
                    ),
                    message_de: format!(
                        "Dynamisches Argo-Fan-Out 'withParam: {}' in Task '{}' kann nicht statisch expandiert werden; pruefen Sie Matrix-Eingaben manuell.",
                        wp, tname
                    ),
                    manual_step_en: "Replace dynamic 'withParam' fan-out with a static matrix or dynamic matrix generation job on the target platform.".to_string(),
                    manual_step_de: "Ersetzen Sie dynamisches 'withParam'-Fan-Out durch eine statische Matrix oder einen dynamischen Matrix-Generator-Job auf der Zielplattform.".to_string(),
                });
            }

            // Task arguments.parameters -> job.env
            if let Some(targs) = yaml_get(task, "arguments") {
                if let Some(tparams) = yaml_get(targs, "parameters").and_then(yaml_array) {
                    for tp in tparams {
                        if let (Some(pn), Some(pv)) = (
                            yaml_get(tp, "name").and_then(yaml_scalar_to_string),
                            yaml_get(tp, "value").and_then(yaml_scalar_to_string),
                        ) {
                            let key = pn.to_ascii_uppercase().replace('-', "_");
                            if pv.contains("{{") || pv.starts_with('$') {
                                job.env.insert(key, EnvValue::Expression(pv));
                            } else {
                                job.env.insert(key, EnvValue::Literal(pv));
                            }
                        }
                    }
                }
            }

            // Populate from referenced template or external templateRef
            if let Some(tpl_name) = yaml_get(task, "template").and_then(yaml_scalar_to_string) {
                if let Some((target_tpl, target_line)) = tpl_map.get(&tpl_name) {
                    populate_job_from_template(
                        target_tpl,
                        &mut job,
                        &format!("spec.templates.{}", tpl_name),
                        *target_line,
                        &mut ir,
                        &mut diags,
                        line_index,
                    );
                }
            } else if let Some(tref) = yaml_get(task, "templateRef") {
                let ref_wf = yaml_get(tref, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| "external-workflow-template".to_string());
                let ref_tpl = yaml_get(tref, "template")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| tname.clone());
                let full_ref = format!("{}/{}", ref_wf, ref_tpl);
                ir.includes.push(IncludeRef {
                    kind: "argo_template_ref".to_string(),
                    reference: full_ref.clone(),
                    source_line: Some(task_line),
                    source_path: format!("spec.templates.{}.dag.tasks.{}.templateRef", entrypoint_name, tname),
                });
                let mut st = Step::new(StepKind::Plugin {
                    image: format!("argo-template/{}", full_ref),
                    settings: IndexMap::new(),
                });
                st.name = Some(format!("Argo templateRef {}", full_ref));
                st.source_line = Some(task_line);
                job.steps.push(st);
            }

            if job.steps.is_empty() {
                job.steps.push(Step::new(StepKind::Run {
                    commands: vec![format!("echo \"Argo task {}\"", tname)],
                    shell: None,
                }));
            }
            ir.jobs.push(job);
        }

        // Preserve standalone unreferenced suspend gates
        for (gate_name, (gate_deps, gate_line)) in &suspend_gates {
            if !referenced_suspends.contains(gate_name) {
                let id = allocate_job_id(gate_name, &mut used_ids);
                let mut job = Job::new(id, gate_name.clone());
                job.name = Some(gate_name.clone());
                job.manual_approval = true;
                job.environment = Some(EnvironmentConfig {
                    name: gate_name.clone(),
                    url: None,
                    source_line: *gate_line,
                });
                job.needs = gate_deps
                    .iter()
                    .filter_map(|d| task_to_id.get(d).cloned())
                    .collect();
                job.steps.push(Step::new(StepKind::Run {
                    commands: vec![format!("echo \"Argo suspend gate '{}'\"", gate_name)],
                    shell: None,
                }));
                job.source_line = *gate_line;
                ir.jobs.push(job);
            }
        }
    } else if let Some(steps_outer) = yaml_get(entry_tpl, "steps").and_then(yaml_array) {
        // Steps template: list of parallel step groups executed sequentially
        let mut prev_group_ids: Vec<String> = Vec::new();
        let mut pending_approval: Option<(String, Option<usize>)> = None;

        for (g_idx, group) in steps_outer.iter().enumerate() {
            let Some(group_arr) = yaml_array(group) else {
                continue;
            };
            let mut current_group_ids: Vec<String> = Vec::new();
            let mut group_had_only_suspend = true;

            for (s_idx, step_item) in group_arr.iter().enumerate() {
                let sname = yaml_get(step_item, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| format!("step-{}-{}", g_idx + 1, s_idx + 1));
                let tpl_name = yaml_get(step_item, "template").and_then(yaml_scalar_to_string);
                let is_suspend = tpl_name
                    .as_deref()
                    .and_then(|n| tpl_map.get(n))
                    .map(|(t, _)| is_suspend_template(t))
                    .unwrap_or(false);
                let line = line_index.find_substring(&sname, entry_line).unwrap_or(entry_line);

                if is_suspend {
                    pending_approval = Some((sname, Some(line)));
                    continue;
                }
                group_had_only_suspend = false;
                let id = allocate_job_id(&sname, &mut used_ids);
                let mut job = Job::new(id.clone(), sname.clone());
                job.name = Some(sname.clone());
                job.needs = prev_group_ids.clone();
                job.source_line = Some(line);

                if let Some((ref gate_name, gate_line)) = pending_approval {
                    job.manual_approval = true;
                    job.environment = Some(EnvironmentConfig {
                        name: gate_name.clone(),
                        url: None,
                        source_line: gate_line,
                    });
                }

                if let Some(w) = yaml_get(step_item, "when").and_then(yaml_scalar_to_string) {
                    job.condition = Some(w);
                }
                if let Some(wi) = yaml_get(step_item, "withItems") {
                    job.matrix = parse_with_items(wi);
                }

                if let Some(tn) = tpl_name {
                    if let Some((target_tpl, target_line)) = tpl_map.get(&tn) {
                        populate_job_from_template(
                            target_tpl,
                            &mut job,
                            &format!("spec.templates.{}", tn),
                            *target_line,
                            &mut ir,
                            &mut diags,
                            line_index,
                        );
                    }
                }
                if job.steps.is_empty() {
                    job.steps.push(Step::new(StepKind::Run {
                        commands: vec![format!("echo \"Argo step {}\"", sname)],
                        shell: None,
                    }));
                }
                current_group_ids.push(id);
                ir.jobs.push(job);
            }

            if !group_had_only_suspend {
                pending_approval = None;
                prev_group_ids = current_group_ids;
            }
        }

        if let Some((gate_name, gate_line)) = pending_approval {
            let id = allocate_job_id(&gate_name, &mut used_ids);
            let mut job = Job::new(id, gate_name.clone());
            job.name = Some(gate_name.clone());
            job.manual_approval = true;
            job.environment = Some(EnvironmentConfig {
                name: gate_name.clone(),
                url: None,
                source_line: gate_line,
            });
            job.needs = prev_group_ids;
            job.steps.push(Step::new(StepKind::Run {
                commands: vec![format!("echo \"Argo suspend gate '{}'\"", gate_name)],
                shell: None,
            }));
            job.source_line = gate_line;
            ir.jobs.push(job);
        }
    } else {
        // Standalone container / script / suspend entrypoint template
        let id = allocate_job_id(&entrypoint_name, &mut used_ids);
        let mut job = Job::new(id, entrypoint_name.clone());
        job.name = Some(entrypoint_name.clone());
        job.source_line = Some(entry_line);
        if is_suspend_template(entry_tpl) {
            job.manual_approval = true;
            job.environment = Some(EnvironmentConfig {
                name: entrypoint_name.clone(),
                url: None,
                source_line: Some(entry_line),
            });
        } else {
            populate_job_from_template(
                entry_tpl,
                &mut job,
                &format!("spec.templates.{}", entrypoint_name),
                entry_line,
                &mut ir,
                &mut diags,
                line_index,
            );
        }
        if job.steps.is_empty() {
            job.steps.push(Step::new(StepKind::Run {
                commands: vec![format!("echo \"Argo template {}\"", entrypoint_name)],
                shell: None,
            }));
        }
        ir.jobs.push(job);
    }

    if ir.triggers.is_empty() {
        ir.triggers.push(Trigger::Push {
            branches: Vec::new(),
            branches_ignore: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            paths_ignore: Vec::new(),
        });
    }

    if ir.jobs.is_empty() {
        return Err("No executable templates or DAG tasks found in Argo Workflow".to_string());
    }

    Ok(ParseOutput {
        ir,
        diagnostics: diags,
    })
}
