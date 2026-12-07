use indexmap::IndexMap;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, EnvValue, IncludeRef, Job, MatrixStrategy, PipelineIr, Service, Step, StepKind,
    Trigger,
};
use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::parsers::ParseOutput;
use crate::secrets::{canonical_secret_name, is_sensitive_key};
use crate::yaml_safe::{
    yaml_array, yaml_bool, yaml_get, yaml_scalar_to_string, yaml_string_list,
    LineIndex, ParsedYaml,
};

fn shell_var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)").unwrap()
    })
}

fn is_tekton_builtin_var(name: &str) -> bool {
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
        if !name.is_empty() && !is_tekton_builtin_var(name) && is_sensitive_key(name) {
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
            "Tekton {} enables 'securityContext.privileged: true'; privileged container execution cannot be safely migrated without explicit runner isolation.",
            scope_label
        ),
        message_de: format!(
            "Tekton {} aktiviert 'securityContext.privileged: true'; privilegierte Container-Ausfuehrung kann ohne explizite Runner-Isolation nicht sicher migriert werden.",
            scope_label
        ),
        manual_step_en:
            "Remove 'privileged: true' and use rootless container builders (e.g. Kaniko/Buildah) or isolated self-hosted runners with minimal Kubernetes PodSecurity policies."
                .to_string(),
        manual_step_de:
            "Entfernen Sie 'privileged: true' und verwenden Sie Rootless-Container-Builder (z. B. Kaniko/Buildah) oder isolierte Self-Hosted-Runner mit minimalen Kubernetes-PodSecurity-Richtlinien."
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
            push_privileged_blocker(diags, format!("{}.securityContext.privileged", path), line, scope_label);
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
            if trimmed.contains("$(") || trimmed.starts_with('$') {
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

fn parse_duration_minutes(raw: &str) -> Option<u32> {
    let t = raw.trim().to_ascii_lowercase();
    if let Some(h) = t.strip_suffix('h') {
        h.parse::<u32>().ok().map(|v| v.saturating_mul(60))
    } else if let Some(m) = t.strip_suffix('m') {
        m.parse::<u32>().ok()
    } else if let Some(s) = t.strip_suffix('s') {
        s.parse::<u32>().ok().map(|v| v.div_ceil(60).max(1))
    } else {
        None
    }
}

fn parse_tekton_when(node: Option<&Yaml>) -> Option<String> {
    let arr = node.and_then(yaml_array)?;
    let mut parts = Vec::new();
    for item in arr {
        let input = yaml_get(item, "input").and_then(yaml_scalar_to_string)?;
        let op = yaml_get(item, "operator")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_else(|| "in".to_string());
        let values = yaml_get(item, "values")
            .map(yaml_string_list)
            .unwrap_or_default();
        if let Some(first) = values.first() {
            let sym = if op.eq_ignore_ascii_case("notin") {
                "!="
            } else {
                "=="
            };
            parts.push(format!("{} {} '{}'", input, sym, first));
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" && "))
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

fn parse_task_spec(
    task_spec: &Yaml,
    job: &mut Job,
    task_path: &str,
    task_line: usize,
    ir: &mut PipelineIr,
    diags: &mut Vec<Diagnostic>,
    line_index: &LineIndex,
) {
    // Inherit defaults from stepTemplate if present
    let mut tpl_image: Option<String> = None;
    let mut tpl_env: IndexMap<String, EnvValue> = IndexMap::new();
    if let Some(st_tpl) = yaml_get(task_spec, "stepTemplate") {
        tpl_image = yaml_get(st_tpl, "image").and_then(yaml_scalar_to_string);
        tpl_env = parse_k8s_env_list(yaml_get(st_tpl, "env"), ir);
        parse_k8s_env_from(yaml_get(st_tpl, "envFrom"), ir);
        check_security_context(
            st_tpl,
            &format!("{}.taskSpec.stepTemplate", task_path),
            line_index.find_key("stepTemplate", task_line).or(Some(task_line)),
            "stepTemplate",
            diags,
        );
    }

    // Steps
    if let Some(steps_arr) = yaml_get(task_spec, "steps").and_then(yaml_array) {
        for (s_idx, step_node) in steps_arr.iter().enumerate() {
            let step_name = yaml_get(step_node, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("step-{}", s_idx + 1));
            let step_line = line_index
                .find_substring(&step_name, task_line)
                .or(Some(task_line));
            let step_path = format!("{}.taskSpec.steps[{}]", task_path, s_idx);

            check_security_context(
                step_node,
                &step_path,
                step_line,
                &format!("step '{}'", step_name),
                diags,
            );

            let img = yaml_get(step_node, "image")
                .and_then(yaml_scalar_to_string)
                .or_else(|| tpl_image.clone());
            if job.container_image.is_none() {
                job.container_image = img.clone();
            }

            let mut step_env = tpl_env.clone();
            for (k, v) in parse_k8s_env_list(yaml_get(step_node, "env"), ir) {
                step_env.insert(k, v);
            }
            parse_k8s_env_from(yaml_get(step_node, "envFrom"), ir);

            let workdir = yaml_get(step_node, "workingDir").and_then(yaml_scalar_to_string);
            let continue_err = yaml_get(step_node, "onError")
                .and_then(yaml_scalar_to_string)
                .map(|s| s.eq_ignore_ascii_case("continue"))
                .unwrap_or(false);
            let timeout_min = yaml_get(step_node, "timeout")
                .and_then(yaml_scalar_to_string)
                .and_then(|s| parse_duration_minutes(&s));

            let mut commands: Vec<String> = Vec::new();
            let mut shell: Option<String> = None;

            if let Some(script) = yaml_get(step_node, "script").and_then(yaml_scalar_to_string) {
                extract_shell_secret_refs(&script, ir);
                for (l_idx, line) in script.lines().enumerate() {
                    let trimmed = line.trim();
                    if l_idx == 0 && trimmed.starts_with("#!") {
                        if trimmed.contains("bash") {
                            shell = Some("bash".to_string());
                        } else if trimmed.contains("sh") {
                            shell = Some("sh".to_string());
                        }
                        continue;
                    }
                    if !trimmed.is_empty() {
                        commands.push(line.trim_end().to_string());
                    }
                }
            } else {
                let cmd_parts = yaml_get(step_node, "command")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                let arg_parts = yaml_get(step_node, "args")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                let mut combined = cmd_parts;
                combined.extend(arg_parts);
                if !combined.is_empty() {
                    let joined = combined.join(" ");
                    extract_shell_secret_refs(&joined, ir);
                    commands.push(joined);
                }
            }

            if commands.is_empty() {
                commands.push(format!("echo \"Running Tekton step {}\"", step_name));
            }

            let mut step = Step::new(StepKind::Run { commands, shell });
            step.name = Some(step_name);
            step.image = img;
            step.env = step_env;
            step.working_directory = workdir;
            step.continue_on_error = continue_err;
            step.timeout_minutes = timeout_min;
            step.source_line = step_line;
            job.steps.push(step);
        }
    }

    // Sidecars
    if let Some(sidecars_arr) = yaml_get(task_spec, "sidecars").and_then(yaml_array) {
        for (sc_idx, sc_node) in sidecars_arr.iter().enumerate() {
            let sc_name = yaml_get(sc_node, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| format!("sidecar-{}", sc_idx + 1));
            let sc_image = yaml_get(sc_node, "image")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| "busybox:latest".to_string());
            let sc_line = line_index
                .find_substring(&sc_name, task_line)
                .or(Some(task_line));

            check_security_context(
                sc_node,
                &format!("{}.taskSpec.sidecars[{}]", task_path, sc_idx),
                sc_line,
                &format!("sidecar '{}'", sc_name),
                diags,
            );

            let sc_env = parse_k8s_env_list(yaml_get(sc_node, "env"), ir);
            parse_k8s_env_from(yaml_get(sc_node, "envFrom"), ir);
            let mut ports = Vec::new();
            if let Some(ports_arr) = yaml_get(sc_node, "ports").and_then(yaml_array) {
                for p in ports_arr {
                    if let Some(cp) = yaml_get(p, "containerPort").and_then(yaml_scalar_to_string) {
                        ports.push(format!("{}:{}", cp, cp));
                    }
                }
            }
            let cmd = yaml_get(sc_node, "command")
                .map(yaml_string_list)
                .unwrap_or_default();

            job.services.push(Service {
                name: sc_name,
                image: sc_image,
                ports,
                env: sc_env,
                command: cmd,
            });
        }
    }
}

fn select_tekton_doc(docs: &[Yaml]) -> Option<(&Yaml, &str)> {
    // 1. Prefer kind: Pipeline
    for d in docs {
        let kind = yaml_get(d, "kind").and_then(yaml_scalar_to_string);
        if kind.as_deref() == Some("Pipeline") {
            return Some((d, "Pipeline"));
        }
    }
    // 2. Fallback to kind: PipelineRun
    for d in docs {
        let kind = yaml_get(d, "kind").and_then(yaml_scalar_to_string);
        if kind.as_deref() == Some("PipelineRun") {
            return Some((d, "PipelineRun"));
        }
    }
    // 3. Fallback to kind: Task
    for d in docs {
        let kind = yaml_get(d, "kind").and_then(yaml_scalar_to_string);
        if kind.as_deref() == Some("Task") {
            return Some((d, "Task"));
        }
    }
    // 4. Last fallback: any doc with spec.tasks
    for d in docs {
        if yaml_get(d, "spec")
            .and_then(|s| yaml_get(s, "tasks"))
            .is_some()
        {
            return Some((d, "Pipeline"));
        }
    }
    None
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let line_index = &parsed.line_index;

    let Some((doc, kind)) = select_tekton_doc(&parsed.docs) else {
        return Err(
            "Expected Kubernetes Tekton Pipelines resource (apiVersion: tekton.dev/v1, kind: Pipeline or PipelineRun)"
                .to_string(),
        );
    };

    if let Some(api) = yaml_get(doc, "apiVersion").and_then(yaml_scalar_to_string) {
        if !api.starts_with("tekton.dev/") {
            return Err(format!(
                "Unexpected apiVersion '{}' for Tekton Pipelines (expected 'tekton.dev/v1' or 'tekton.dev/v1beta1')",
                api
            ));
        }
    }

    let mut ir = PipelineIr::new(Platform::Tekton);
    let mut diags: Vec<Diagnostic> = Vec::new();

    if let Some(meta) = yaml_get(doc, "metadata") {
        ir.name = yaml_get(meta, "name")
            .or_else(|| yaml_get(meta, "generateName"))
            .and_then(yaml_scalar_to_string)
            .map(|s| s.trim_end_matches('-').to_string());
    }

    // Standalone Task fallback
    if kind == "Task" {
        let Some(spec) = yaml_get(doc, "spec") else {
            return Err("Tekton Task is missing 'spec'".to_string());
        };
        let task_name = ir.name.clone().unwrap_or_else(|| "task".to_string());
        let mut job = Job::new(sanitize_id(&task_name), task_name.clone());
        job.name = Some(task_name);
        job.source_line = Some(1);
        parse_task_spec(spec, &mut job, "spec", 1, &mut ir, &mut diags, line_index);
        ir.jobs.push(job);
        ir.triggers.push(Trigger::Push {
            branches: Vec::new(),
            branches_ignore: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            paths_ignore: Vec::new(),
        });
        return Ok(ParseOutput {
            ir,
            diagnostics: diags,
        });
    }

    let Some(root_spec) = yaml_get(doc, "spec") else {
        return Err(format!("Tekton {} is missing 'spec'", kind));
    };

    // Unwrap PipelineRun inline pipelineSpec or flag pipelineRef
    let pipeline_spec = if kind == "PipelineRun" {
        if let Some(ps) = yaml_get(root_spec, "pipelineSpec") {
            ps
        } else if let Some(pref) = yaml_get(root_spec, "pipelineRef") {
            let ref_name = yaml_get(pref, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| "external-pipeline".to_string());
            ir.includes.push(IncludeRef {
                kind: "tekton_pipeline_ref".to_string(),
                reference: ref_name.clone(),
                source_line: line_index.find_key("pipelineRef", 1),
                source_path: "spec.pipelineRef".to_string(),
            });
            let mut job = Job::new(sanitize_id(&ref_name), ref_name.clone());
            job.name = Some(ref_name.clone());
            job.steps.push(Step::new(StepKind::Plugin {
                image: format!("tekton-pipeline/{}", ref_name),
                settings: IndexMap::new(),
            }));
            ir.jobs.push(job);
            ir.triggers.push(Trigger::Push {
                branches: Vec::new(),
                branches_ignore: Vec::new(),
                tags: Vec::new(),
                paths: Vec::new(),
                paths_ignore: Vec::new(),
            });
            return Ok(ParseOutput {
                ir,
                diagnostics: diags,
            });
        } else {
            return Err("Tekton PipelineRun must contain 'spec.pipelineSpec' or 'spec.pipelineRef'".to_string());
        }
    } else {
        root_spec
    };

    // Pipeline-level params defaults -> ir.env
    if let Some(params_arr) = yaml_get(pipeline_spec, "params").and_then(yaml_array) {
        for p in params_arr {
            if let Some(pname) = yaml_get(p, "name").and_then(yaml_scalar_to_string) {
                if let Some(def) = yaml_get(p, "default").and_then(yaml_scalar_to_string) {
                    let key = pname.to_ascii_uppercase().replace('-', "_");
                    if !matches!(key.as_str(), "GIT_BRANCH" | "GIT_REVISION" | "REPO_URL") {
                        ir.env.insert(key, EnvValue::Literal(def));
                    }
                }
            }
        }
    }

    let mut used_ids: HashSet<String> = HashSet::new();
    let mut name_to_id: HashMap<String, String> = HashMap::new();

    let tasks_arr = yaml_get(pipeline_spec, "tasks")
        .and_then(yaml_array)
        .cloned()
        .unwrap_or_default();
    let finally_arr = yaml_get(pipeline_spec, "finally")
        .and_then(yaml_array)
        .cloned()
        .unwrap_or_default();

    if tasks_arr.is_empty() && finally_arr.is_empty() {
        return Err("Tekton Pipeline 'spec.tasks' is missing or empty".to_string());
    }

    // Pass 1: allocate IDs for all tasks
    for (idx, t) in tasks_arr.iter().enumerate() {
        let tname = yaml_get(t, "name")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_else(|| format!("task-{}", idx + 1));
        let id = allocate_job_id(&tname, &mut used_ids);
        name_to_id.insert(tname, id);
    }

    let mut regular_job_ids: Vec<String> = Vec::new();

    // Pass 2: parse tasks
    for (idx, t) in tasks_arr.iter().enumerate() {
        let tname = yaml_get(t, "name")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_else(|| format!("task-{}", idx + 1));
        let job_id = name_to_id
            .get(&tname)
            .cloned()
            .unwrap_or_else(|| sanitize_id(&tname));
        let task_line = line_index.find_substring(&tname, 1).unwrap_or(1);
        let task_path = format!("spec.tasks.{}", tname);

        let mut job = Job::new(job_id.clone(), tname.clone());
        job.name = Some(tname.clone());
        job.source_line = Some(task_line);

        // runAfter -> needs
        if let Some(ra) = yaml_get(t, "runAfter") {
            for dep in yaml_string_list(ra) {
                let dep_id = name_to_id
                    .get(&dep)
                    .cloned()
                    .unwrap_or_else(|| sanitize_id(&dep));
                if !job.needs.contains(&dep_id) {
                    job.needs.push(dep_id);
                }
            }
        }

        // when -> condition
        job.condition = parse_tekton_when(yaml_get(t, "when"));

        // timeout
        job.timeout_minutes = yaml_get(t, "timeout")
            .and_then(yaml_scalar_to_string)
            .and_then(|s| parse_duration_minutes(&s));

        // matrix: { params: [{ name, value: [...] }] }
        if let Some(mat) = yaml_get(t, "matrix") {
            let mut strategy = MatrixStrategy::default();
            if let Some(mparams) = yaml_get(mat, "params").and_then(yaml_array) {
                for mp in mparams {
                    if let Some(pname) = yaml_get(mp, "name").and_then(yaml_scalar_to_string) {
                        let vals = yaml_get(mp, "value")
                            .map(yaml_string_list)
                            .unwrap_or_default();
                        if !vals.is_empty() {
                            strategy.dimensions.insert(pname, vals);
                        }
                    }
                }
            }
            if !strategy.dimensions.is_empty() {
                job.matrix = Some(strategy);
            }
        }

        // task-level params -> job.env
        if let Some(tparams) = yaml_get(t, "params").and_then(yaml_array) {
            for tp in tparams {
                if let (Some(pname), Some(pval)) = (
                    yaml_get(tp, "name").and_then(yaml_scalar_to_string),
                    yaml_get(tp, "value").and_then(yaml_scalar_to_string),
                ) {
                    let key = pname.to_ascii_uppercase().replace('-', "_");
                    if pval.contains("$(") || pval.starts_with('$') {
                        job.env.insert(key, EnvValue::Expression(pval));
                    } else {
                        job.env.insert(key, EnvValue::Literal(pval));
                    }
                }
            }
        }

        // taskSpec vs taskRef
        if let Some(ts) = yaml_get(t, "taskSpec") {
            parse_task_spec(ts, &mut job, &task_path, task_line, &mut ir, &mut diags, line_index);
        } else if let Some(tref) = yaml_get(t, "taskRef") {
            let ref_name = yaml_get(tref, "name")
                .and_then(yaml_scalar_to_string)
                .or_else(|| yaml_get(tref, "resolver").and_then(yaml_scalar_to_string))
                .unwrap_or_else(|| tname.clone());
            let ref_kind = yaml_get(tref, "kind")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| "Task".to_string());
            let full_ref = format!("{}/{}", ref_kind, ref_name);
            ir.includes.push(IncludeRef {
                kind: "tekton_task_ref".to_string(),
                reference: full_ref.clone(),
                source_line: line_index.find_key("taskRef", task_line).or(Some(task_line)),
                source_path: format!("{}.taskRef", task_path),
            });
            let mut st = Step::new(StepKind::Plugin {
                image: format!("tekton-task/{}", ref_name),
                settings: job.env.clone(),
            });
            st.name = Some(format!("Tekton taskRef {}", ref_name));
            st.source_line = Some(task_line);
            job.steps.push(st);
        }

        if job.steps.is_empty() {
            job.steps.push(Step::new(StepKind::Run {
                commands: vec![format!("echo \"Tekton task {}\"", tname)],
                shell: None,
            }));
        }

        regular_job_ids.push(job_id);
        ir.jobs.push(job);
    }

    // Pass 3: parse `finally` tasks (run after all regular tasks with always() condition)
    for (idx, t) in finally_arr.iter().enumerate() {
        let tname = yaml_get(t, "name")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_else(|| format!("finally-{}", idx + 1));
        let job_id = allocate_job_id(&tname, &mut used_ids);
        let task_line = line_index.find_substring(&tname, 1).unwrap_or(1);
        let task_path = format!("spec.finally.{}", tname);

        let mut job = Job::new(job_id, tname.clone());
        job.name = Some(tname.clone());
        job.needs = regular_job_ids.clone();
        job.condition = Some("always()".to_string());
        job.source_line = Some(task_line);

        if let Some(ts) = yaml_get(t, "taskSpec") {
            parse_task_spec(ts, &mut job, &task_path, task_line, &mut ir, &mut diags, line_index);
        } else if let Some(tref) = yaml_get(t, "taskRef") {
            let ref_name = yaml_get(tref, "name")
                .and_then(yaml_scalar_to_string)
                .unwrap_or_else(|| tname.clone());
            ir.includes.push(IncludeRef {
                kind: "tekton_task_ref".to_string(),
                reference: ref_name.clone(),
                source_line: line_index.find_key("taskRef", task_line).or(Some(task_line)),
                source_path: format!("{}.taskRef", task_path),
            });
            let mut st = Step::new(StepKind::Plugin {
                image: format!("tekton-task/{}", ref_name),
                settings: IndexMap::new(),
            });
            st.name = Some(format!("Tekton taskRef {}", ref_name));
            st.source_line = Some(task_line);
            job.steps.push(st);
        }
        if job.steps.is_empty() {
            job.steps.push(Step::new(StepKind::Run {
                commands: vec![format!("echo \"Tekton finally task {}\"", tname)],
                shell: None,
            }));
        }
        ir.jobs.push(job);
    }

    // Tekton Pipelines decouples triggers into EventListeners; emit default push trigger for IR portability
    ir.triggers.push(Trigger::Push {
        branches: Vec::new(),
        branches_ignore: Vec::new(),
        tags: Vec::new(),
        paths: Vec::new(),
        paths_ignore: Vec::new(),
    });

    Ok(ParseOutput {
        ir,
        diagnostics: diags,
    })
}
