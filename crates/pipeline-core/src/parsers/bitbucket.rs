use indexmap::IndexMap;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use yaml_rust2::Yaml;

use crate::ir::{
    sanitize_id, ArtifactConfig, CacheConfig, EnvValue, EnvironmentConfig, Job, ManualInput,
    Permissions, PipelineIr, Service, Step, StepKind, Trigger,
};
use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::parsers::ParseOutput;
use crate::secrets::{canonical_secret_name, is_sensitive_key};
use crate::yaml_safe::{
    yaml_array, yaml_bool, yaml_hash, yaml_scalar_to_string, yaml_string_list, yaml_u32,
    LineIndex, ParsedYaml,
};

fn yaml_get<'a>(h: &'a yaml_rust2::yaml::Hash, key: &str) -> Option<&'a Yaml> {
    h.get(&Yaml::String(key.to_string()))
}

fn shell_var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\$\{([A-Za-z_][A-Za-z0-9_]*)\}|\$([A-Za-z_][A-Za-z0-9_]*)").unwrap()
    })
}

fn is_bitbucket_builtin_var(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    upper.starts_with("BITBUCKET_") || matches!(upper.as_str(), "CI" | "HOME" | "PATH" | "PWD")
}

fn extract_shell_secret_refs(text: &str, ir: &mut PipelineIr) {
    for cap in shell_var_regex().captures_iter(text) {
        let name = cap
            .get(1)
            .or_else(|| cap.get(2))
            .map(|m| m.as_str())
            .unwrap_or("");
        if !name.is_empty() && !is_bitbucket_builtin_var(name) && is_sensitive_key(name) {
            ir.secrets_referenced.insert(canonical_secret_name(name));
        }
    }
}

fn parse_bb_env_value(key: &str, raw: &str, ir: &mut PipelineIr) -> EnvValue {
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
        if !is_bitbucket_builtin_var(inner) && (is_sensitive_key(key) || is_sensitive_key(inner)) {
            let canon = canonical_secret_name(inner);
            ir.secrets_referenced.insert(canon.clone());
            return EnvValue::SecretRef(canon);
        }
        return EnvValue::Expression(trimmed.to_string());
    }

    extract_shell_secret_refs(trimmed, ir);
    if trimmed.contains('$') {
        EnvValue::Expression(trimmed.to_string())
    } else {
        EnvValue::Literal(raw.to_string())
    }
}

fn parse_image_spec(node: Option<&Yaml>) -> Option<String> {
    let n = node?;
    if let Some(s) = yaml_scalar_to_string(n) {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    if let Some(h) = yaml_hash(n) {
        if let Some(name) = yaml_get(h, "name").and_then(yaml_scalar_to_string) {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

fn builtin_cache_path(name: &str) -> String {
    match name.to_ascii_lowercase().as_str() {
        "node" => "node_modules".to_string(),
        "pip" => "~/.cache/pip".to_string(),
        "maven" => "~/.m2/repository".to_string(),
        "gradle" => "~/.gradle/caches".to_string(),
        "bundler" => "vendor/bundle".to_string(),
        "composer" => "~/.composer/cache".to_string(),
        "dotnetcore" => "~/.nuget/packages".to_string(),
        "sbt" => "~/.sbt".to_string(),
        "ivy2" => "~/.ivy2/cache".to_string(),
        "docker" => "/var/lib/docker".to_string(),
        other => format!(".cache/{}", other),
    }
}

#[derive(Debug, Clone)]
struct DefinedCache {
    path: String,
    key_files: Vec<String>,
}

fn parse_definitions(
    root: &yaml_rust2::yaml::Hash,
    ir: &mut PipelineIr,
) -> (HashMap<String, Service>, HashMap<String, DefinedCache>) {
    let mut services: HashMap<String, Service> = HashMap::new();
    let mut caches: HashMap<String, DefinedCache> = HashMap::new();

    let Some(defs) = yaml_get(root, "definitions").and_then(yaml_hash) else {
        return (services, caches);
    };

    if let Some(svcs_h) = yaml_get(defs, "services").and_then(yaml_hash) {
        for (k, v) in svcs_h {
            let Some(name) = yaml_scalar_to_string(k) else {
                continue;
            };
            let mut image = if name.eq_ignore_ascii_case("docker") {
                "docker:dind".to_string()
            } else {
                format!("{}:latest", name)
            };
            let mut env = IndexMap::new();
            if let Some(sh) = yaml_hash(v) {
                if let Some(img) = parse_image_spec(yaml_get(sh, "image")) {
                    image = img;
                }
                if let Some(vars_h) = yaml_get(sh, "variables").and_then(yaml_hash) {
                    for (vk, vv) in vars_h {
                        if let (Some(key), Some(val)) =
                            (yaml_scalar_to_string(vk), yaml_scalar_to_string(vv))
                        {
                            let ev = parse_bb_env_value(&key, &val, ir);
                            env.insert(key, ev);
                        }
                    }
                }
            }
            services.insert(
                name.clone(),
                Service {
                    name,
                    image,
                    ports: Vec::new(),
                    env,
                    command: Vec::new(),
                },
            );
        }
    }

    if let Some(caches_h) = yaml_get(defs, "caches").and_then(yaml_hash) {
        for (k, v) in caches_h {
            let Some(name) = yaml_scalar_to_string(k) else {
                continue;
            };
            if let Some(path) = yaml_scalar_to_string(v) {
                caches.insert(
                    name,
                    DefinedCache {
                        path,
                        key_files: Vec::new(),
                    },
                );
            } else if let Some(ch) = yaml_hash(v) {
                let path = yaml_get(ch, "path")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| builtin_cache_path(&name));
                let key_files = yaml_get(ch, "key")
                    .and_then(yaml_hash)
                    .and_then(|kh| yaml_get(kh, "files"))
                    .map(yaml_string_list)
                    .unwrap_or_default();
                caches.insert(name, DefinedCache { path, key_files });
            }
        }
    }

    (services, caches)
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

struct ParseCtx<'a> {
    ir: &'a mut PipelineIr,
    diags: &'a mut Vec<Diagnostic>,
    line_index: &'a LineIndex,
    defined_services: &'a HashMap<String, Service>,
    defined_caches: &'a HashMap<String, DefinedCache>,
    used_job_ids: &'a mut HashSet<String>,
    global_max_time: Option<u32>,
    docker_warning_emitted: bool,
}

impl<'a> ParseCtx<'a> {
    fn emit_docker_service_warning(&mut self, source_path: String, line: Option<usize>) {
        if self.docker_warning_emitted {
            return;
        }
        self.docker_warning_emitted = true;
        self.diags.push(Diagnostic {
            code: "PL-SEC-PERMISSIONS-LOSS".to_string(),
            severity: Severity::Warning,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "permissions".to_string(),
            source_line: line,
            source_path,
            message_en: "Bitbucket Pipelines Docker service (`docker: true` / `services: [docker]`) grants Docker daemon access; verify rootless or isolated builder configuration on the target platform."
                .to_string(),
            message_de: "Der Bitbucket-Pipelines-Docker-Service (`docker: true` / `services: [docker]`) gewaehrt Zugriff auf den Docker-Daemon; pruefen Sie Rootless- oder isolierte Builder-Konfigurationen auf der Zielplattform."
                .to_string(),
            manual_step_en: "Prefer rootless container builders (Kaniko/Buildah/Podman) or dedicated runner isolation on the target platform instead of privileged Docker-in-Docker."
                .to_string(),
            manual_step_de: "Bevorzugen Sie Rootless-Container-Builder (Kaniko/Buildah/Podman) oder dedizierte Runner-Isolation auf der Zielplattform statt privilegiertem Docker-in-Docker."
                .to_string(),
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_step_hash(
        &mut self,
        step_h: &yaml_rust2::yaml::Hash,
        stage_name: Option<&str>,
        section_condition: Option<&str>,
        inherited_deployment: Option<&str>,
        inherited_manual: bool,
        prev_wave: &[String],
        fallback_label: &str,
        source_path: &str,
    ) -> String {
        let step_name = yaml_get(step_h, "name").and_then(yaml_scalar_to_string);
        let raw_id = step_name.as_deref().unwrap_or(fallback_label);
        let job_id = allocate_job_id(raw_id, self.used_job_ids);
        let line = step_name
            .as_deref()
            .and_then(|n| self.line_index.find_substring(n, 1))
            .or_else(|| self.line_index.find_key("step", 1));

        let mut job = Job::new(job_id.clone(), raw_id.to_string());
        job.name = step_name.or_else(|| Some(fallback_label.to_string()));
        job.stage = stage_name.map(|s| s.to_string());
        job.needs = prev_wave.to_vec();
        job.source_line = line;

        if let Some(img) = parse_image_spec(yaml_get(step_h, "image")) {
            job.container_image = Some(img);
        }

        job.timeout_minutes = yaml_get(step_h, "max-time")
            .and_then(yaml_u32)
            .or(self.global_max_time);

        // Deployment environment & manual trigger
        let deployment = yaml_get(step_h, "deployment")
            .and_then(yaml_scalar_to_string)
            .or_else(|| inherited_deployment.map(|s| s.to_string()));
        if let Some(env_name) = deployment {
            job.environment = Some(EnvironmentConfig {
                name: env_name,
                url: None,
                source_line: line,
            });
        }

        let trigger_val = yaml_get(step_h, "trigger")
            .and_then(yaml_scalar_to_string)
            .unwrap_or_default();
        if inherited_manual || trigger_val.eq_ignore_ascii_case("manual") {
            job.manual_approval = true;
        }

        // OIDC token permission
        if yaml_get(step_h, "oidc").and_then(yaml_bool) == Some(true) {
            let mut scopes = IndexMap::new();
            scopes.insert("id-token".to_string(), "write".to_string());
            job.permissions = Some(Permissions::Scopes(scopes));
        }

        // Step condition (changesets) or inherited section condition
        let mut cond_parts: Vec<String> = Vec::new();
        if let Some(sc) = section_condition {
            cond_parts.push(sc.to_string());
        }
        if let Some(cond_h) = yaml_get(step_h, "condition").and_then(yaml_hash) {
            if let Some(cs_h) = yaml_get(cond_h, "changesets").and_then(yaml_hash) {
                let paths = yaml_get(cs_h, "includePaths")
                    .map(yaml_string_list)
                    .unwrap_or_default();
                if !paths.is_empty() {
                    self.diags.push(Diagnostic {
                        code: "PL-EXPR-PARTIAL".to_string(),
                        severity: Severity::Warning,
                        status: FeatureStatus::Partial,
                        feature: "conditions".to_string(),
                        source_line: line,
                        source_path: format!("{}.condition.changesets", source_path),
                        message_en: format!(
                            "Bitbucket step '{}' uses changesets.includePaths ({}); path-based step filtering must be reviewed on the target platform.",
                            job.id,
                            paths.join(", ")
                        ),
                        message_de: format!(
                            "Der Bitbucket-Step '{}' verwendet changesets.includePaths ({}); pfadbasierte Step-Filterung muss auf der Zielplattform geprueft werden.",
                            job.id,
                            paths.join(", ")
                        ),
                        manual_step_en: "Configure equivalent path filters or changed-files conditions on the target platform."
                            .to_string(),
                        manual_step_de: "Konfigurieren Sie aequivalente Pfadfilter oder Changed-Files-Bedingungen auf der Zielplattform."
                            .to_string(),
                    });
                }
            }
        }
        if !cond_parts.is_empty() {
            job.condition = Some(cond_parts.join(" && "));
        }

        // Services
        if let Some(svc_node) = yaml_get(step_h, "services") {
            for svc_name in yaml_string_list(svc_node) {
                if svc_name.eq_ignore_ascii_case("docker") {
                    self.emit_docker_service_warning(format!("{}.services", source_path), line);
                }
                if let Some(def) = self.defined_services.get(&svc_name) {
                    job.services.push(def.clone());
                } else {
                    let img = if svc_name.eq_ignore_ascii_case("docker") {
                        "docker:dind".to_string()
                    } else {
                        format!("{}:latest", svc_name)
                    };
                    job.services.push(Service {
                        name: svc_name,
                        image: img,
                        ports: Vec::new(),
                        env: IndexMap::new(),
                        command: Vec::new(),
                    });
                }
            }
        }

        // Caches
        if let Some(cache_node) = yaml_get(step_h, "caches") {
            for cache_name in yaml_string_list(cache_node) {
                if let Some(def) = self.defined_caches.get(&cache_name) {
                    let key = if def.key_files.is_empty() {
                        format!("bitbucket-{}", cache_name)
                    } else {
                        format!("bitbucket-{}-{}", cache_name, def.key_files.join("-"))
                    };
                    job.caches.push(CacheConfig {
                        key,
                        restore_keys: vec![format!("bitbucket-{}", cache_name)],
                        paths: vec![def.path.clone()],
                        policy: None,
                        source_line: line,
                    });
                } else {
                    job.caches.push(CacheConfig {
                        key: format!("bitbucket-{}", cache_name),
                        restore_keys: Vec::new(),
                        paths: vec![builtin_cache_path(&cache_name)],
                        policy: None,
                        source_line: line,
                    });
                }
            }
        }

        // Artifacts
        if let Some(art_node) = yaml_get(step_h, "artifacts") {
            let paths = if let Some(ah) = yaml_hash(art_node) {
                yaml_get(ah, "paths")
                    .map(yaml_string_list)
                    .unwrap_or_default()
            } else {
                yaml_string_list(art_node)
            };
            if !paths.is_empty() {
                job.artifacts_upload.push(ArtifactConfig {
                    name: format!("{}-artifacts", job.id),
                    paths,
                    retention_days: None,
                    expire_in: None,
                    reports: IndexMap::new(),
                    source_line: line,
                });
            }
        }

        // Script (may contain string commands AND `- pipe:` entries)
        if let Some(script_arr) = yaml_get(step_h, "script").and_then(yaml_array) {
            let mut pending_cmds: Vec<String> = Vec::new();
            let flush_cmds = |cmds: &mut Vec<String>, job: &mut Job| {
                if !cmds.is_empty() {
                    let mut st = Step::new(StepKind::Run {
                        commands: std::mem::take(cmds),
                        shell: Some("sh".to_string()),
                    });
                    st.name = job.name.clone();
                    st.source_line = line;
                    job.steps.push(st);
                }
            };

            for item in script_arr {
                if let Some(cmd) = yaml_scalar_to_string(item) {
                    extract_shell_secret_refs(&cmd, self.ir);
                    pending_cmds.push(cmd);
                } else if let Some(ph) = yaml_hash(item) {
                    if let Some(pipe_ref) = yaml_get(ph, "pipe").and_then(yaml_scalar_to_string) {
                        flush_cmds(&mut pending_cmds, &mut job);
                        let mut settings = IndexMap::new();
                        if let Some(vars_h) = yaml_get(ph, "variables").and_then(yaml_hash) {
                            for (vk, vv) in vars_h {
                                if let (Some(key), Some(val)) =
                                    (yaml_scalar_to_string(vk), yaml_scalar_to_string(vv))
                                {
                                    let ev = parse_bb_env_value(&key, &val, self.ir);
                                    settings.insert(key, ev);
                                }
                            }
                        }
                        let mut st = Step::new(StepKind::Plugin {
                            image: pipe_ref.clone(),
                            settings,
                        });
                        st.name = Some(format!("Pipe {}", pipe_ref));
                        st.source_line = line;
                        job.steps.push(st);
                    }
                }
            }
            flush_cmds(&mut pending_cmds, &mut job);
        }

        // after-script
        if let Some(after_arr) = yaml_get(step_h, "after-script").and_then(yaml_array) {
            let mut after_cmds = Vec::new();
            for item in after_arr {
                if let Some(cmd) = yaml_scalar_to_string(item) {
                    extract_shell_secret_refs(&cmd, self.ir);
                    after_cmds.push(cmd);
                }
            }
            if !after_cmds.is_empty() {
                let mut st = Step::new(StepKind::Run {
                    commands: after_cmds,
                    shell: Some("sh".to_string()),
                });
                st.name = Some("After script".to_string());
                st.condition = Some("always()".to_string());
                st.source_line = line;
                job.steps.push(st);
            }
        }

        if job.steps.is_empty() {
            let mut st = Step::new(StepKind::Run {
                commands: vec!["echo 'Empty Bitbucket step'".to_string()],
                shell: Some("sh".to_string()),
            });
            st.name = job.name.clone();
            st.source_line = line;
            job.steps.push(st);
        }

        self.ir.jobs.push(job);
        job_id
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_pipeline_sequence(
        &mut self,
        items: &[Yaml],
        section_label: &str,
        section_condition: Option<&str>,
        inherited_stage: Option<&str>,
        inherited_deployment: Option<&str>,
        inherited_manual: bool,
        initial_prev_wave: Vec<String>,
        source_path: &str,
    ) -> (Vec<String>, IndexMap<String, ManualInput>) {
        let mut prev_wave = initial_prev_wave;
        let mut custom_inputs: IndexMap<String, ManualInput> = IndexMap::new();

        for (idx, item) in items.iter().enumerate() {
            let Some(item_h) = yaml_hash(item) else {
                continue;
            };

            // Custom pipeline manual variables block: `- variables: [{ name: ..., default: ... }]`
            if let Some(vars_arr) = yaml_get(item_h, "variables").and_then(yaml_array) {
                for v in vars_arr {
                    if let Some(vh) = yaml_hash(v) {
                        if let Some(name) = yaml_get(vh, "name").and_then(yaml_scalar_to_string) {
                            let default_value =
                                yaml_get(vh, "default").and_then(yaml_scalar_to_string);
                            custom_inputs.insert(
                                name,
                                ManualInput {
                                    description: None,
                                    required: default_value.is_none(),
                                    default_value,
                                    input_type: Some("string".to_string()),
                                },
                            );
                        }
                    }
                }
                continue;
            }

            if let Some(step_h) = yaml_get(item_h, "step").and_then(yaml_hash) {
                let fallback = format!("{}_step_{}", section_label, idx + 1);
                let id = self.parse_step_hash(
                    step_h,
                    inherited_stage,
                    section_condition,
                    inherited_deployment,
                    inherited_manual,
                    &prev_wave,
                    &fallback,
                    &format!("{}[{}].step", source_path, idx),
                );
                prev_wave = vec![id];
                continue;
            }

            if let Some(par_node) = yaml_get(item_h, "parallel") {
                let par_items: Option<&Vec<Yaml>> = yaml_array(par_node).or_else(|| {
                    yaml_hash(par_node)
                        .and_then(|ph| yaml_get(ph, "steps"))
                        .and_then(yaml_array)
                });
                if let Some(par_arr) = par_items {
                    let mut wave_ids = Vec::new();
                    for (p_idx, p_item) in par_arr.iter().enumerate() {
                        if let Some(p_step) = yaml_hash(p_item)
                            .and_then(|ph| yaml_get(ph, "step"))
                            .and_then(yaml_hash)
                        {
                            let fallback = format!("{}_parallel_{}_{}", section_label, idx + 1, p_idx + 1);
                            let id = self.parse_step_hash(
                                p_step,
                                inherited_stage,
                                section_condition,
                                inherited_deployment,
                                inherited_manual,
                                &prev_wave,
                                &fallback,
                                &format!("{}[{}].parallel[{}].step", source_path, idx, p_idx),
                            );
                            wave_ids.push(id);
                        }
                    }
                    if !wave_ids.is_empty() {
                        prev_wave = wave_ids;
                    }
                }
                continue;
            }

            if let Some(stage_h) = yaml_get(item_h, "stage").and_then(yaml_hash) {
                let s_name = yaml_get(stage_h, "name")
                    .and_then(yaml_scalar_to_string)
                    .unwrap_or_else(|| format!("stage_{}", idx + 1));
                if !self.ir.stages.iter().any(|s| s == &s_name) {
                    self.ir.stages.push(s_name.clone());
                }
                let stage_dep = yaml_get(stage_h, "deployment").and_then(yaml_scalar_to_string);
                let stage_manual = inherited_manual
                    || yaml_get(stage_h, "trigger")
                        .and_then(yaml_scalar_to_string)
                        .map(|t| t.eq_ignore_ascii_case("manual"))
                        .unwrap_or(false);
                if let Some(steps_arr) = yaml_get(stage_h, "steps").and_then(yaml_array) {
                    let (next_wave, _) = self.parse_pipeline_sequence(
                        steps_arr,
                        &s_name,
                        section_condition,
                        Some(&s_name),
                        stage_dep.as_deref().or(inherited_deployment),
                        stage_manual,
                        prev_wave,
                        &format!("{}[{}].stage.steps", source_path, idx),
                    );
                    prev_wave = next_wave;
                }
            }
        }

        (prev_wave, custom_inputs)
    }
}

pub fn parse(parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    let root = yaml_hash(&parsed.doc)
        .ok_or_else(|| "Bitbucket Pipelines file must be a YAML mapping at top level".to_string())?;

    let mut ir = PipelineIr::new(Platform::BitbucketPipelines);
    let mut diags: Vec<Diagnostic> = Vec::new();

    if let Some(img) = parse_image_spec(yaml_get(root, "image")) {
        ir.default_image = Some(img);
    }

    let mut global_max_time: Option<u32> = None;
    let mut global_docker_enabled = false;
    if let Some(opts) = yaml_get(root, "options").and_then(yaml_hash) {
        global_max_time = yaml_get(opts, "max-time").and_then(yaml_u32);
        if yaml_get(opts, "docker").and_then(yaml_bool) == Some(true) {
            global_docker_enabled = true;
        }
    }

    let (defined_services, defined_caches) = parse_definitions(root, &mut ir);
    let mut used_job_ids: HashSet<String> = HashSet::new();

    let Some(pipelines_h) = yaml_get(root, "pipelines").and_then(yaml_hash) else {
        return Err("Bitbucket Pipelines YAML is missing required top-level `pipelines:` mapping".to_string());
    };

    let has_default = yaml_get(pipelines_h, "default").is_some();
    let has_branches = yaml_get(pipelines_h, "branches").is_some();
    let has_prs = yaml_get(pipelines_h, "pull-requests").is_some();
    let has_tags = yaml_get(pipelines_h, "tags").is_some();
    let has_custom = yaml_get(pipelines_h, "custom").is_some();
    let section_count = [has_default, has_branches, has_prs, has_tags, has_custom]
        .iter()
        .filter(|&&b| b)
        .count();

    let mut push_branches: Vec<String> = Vec::new();
    let mut pr_branches: Vec<String> = Vec::new();
    let mut tag_patterns: Vec<String> = Vec::new();
    let mut manual_inputs: IndexMap<String, ManualInput> = IndexMap::new();
    let mut push_seen = false;
    let mut pr_seen = false;
    let mut tag_seen = false;
    let mut manual_seen = false;

    {
        let mut ctx = ParseCtx {
            ir: &mut ir,
            diags: &mut diags,
            line_index: &parsed.line_index,
            defined_services: &defined_services,
            defined_caches: &defined_caches,
            used_job_ids: &mut used_job_ids,
            global_max_time,
            docker_warning_emitted: false,
        };

        if global_docker_enabled {
            let line = parsed.line_index.find_key("docker", 1);
            ctx.emit_docker_service_warning("options.docker".to_string(), line);
        }

        // pipelines.default
        if let Some(def_arr) = yaml_get(pipelines_h, "default").and_then(yaml_array) {
            push_seen = true;
            ctx.parse_pipeline_sequence(
                def_arr,
                "default",
                None,
                None,
                None,
                false,
                Vec::new(),
                "pipelines.default",
            );
        }

        // pipelines.branches.<pattern>
        if let Some(branches_h) = yaml_get(pipelines_h, "branches").and_then(yaml_hash) {
            push_seen = true;
            for (k, v) in branches_h {
                let Some(pattern) = yaml_scalar_to_string(k) else {
                    continue;
                };
                if pattern != "*" && pattern != "**" && !push_branches.contains(&pattern) {
                    push_branches.push(pattern.clone());
                }
                if let Some(arr) = yaml_array(v) {
                    let cond = if section_count > 1 && pattern != "*" && pattern != "**" {
                        Some(format!("$BITBUCKET_BRANCH == '{}'", pattern))
                    } else {
                        None
                    };
                    ctx.parse_pipeline_sequence(
                        arr,
                        &format!("branch_{}", pattern),
                        cond.as_deref(),
                        None,
                        None,
                        false,
                        Vec::new(),
                        &format!("pipelines.branches.{}", pattern),
                    );
                }
            }
        }

        // pipelines.pull-requests.<pattern>
        if let Some(prs_h) = yaml_get(pipelines_h, "pull-requests").and_then(yaml_hash) {
            pr_seen = true;
            for (k, v) in prs_h {
                let Some(pattern) = yaml_scalar_to_string(k) else {
                    continue;
                };
                if pattern != "*" && pattern != "**" && !pr_branches.contains(&pattern) {
                    pr_branches.push(pattern.clone());
                }
                if let Some(arr) = yaml_array(v) {
                    let cond = if section_count > 1 {
                        Some("$BITBUCKET_PR_ID != ''".to_string())
                    } else {
                        None
                    };
                    ctx.parse_pipeline_sequence(
                        arr,
                        "pr",
                        cond.as_deref(),
                        None,
                        None,
                        false,
                        Vec::new(),
                        &format!("pipelines.pull-requests.{}", pattern),
                    );
                }
            }
        }

        // pipelines.tags.<pattern>
        if let Some(tags_h) = yaml_get(pipelines_h, "tags").and_then(yaml_hash) {
            tag_seen = true;
            for (k, v) in tags_h {
                let Some(pattern) = yaml_scalar_to_string(k) else {
                    continue;
                };
                if !tag_patterns.contains(&pattern) {
                    tag_patterns.push(pattern.clone());
                }
                if let Some(arr) = yaml_array(v) {
                    let cond = if section_count > 1 {
                        Some("$BITBUCKET_TAG != ''".to_string())
                    } else {
                        None
                    };
                    ctx.parse_pipeline_sequence(
                        arr,
                        &format!("tag_{}", pattern),
                        cond.as_deref(),
                        None,
                        None,
                        false,
                        Vec::new(),
                        &format!("pipelines.tags.{}", pattern),
                    );
                }
            }
        }

        // pipelines.custom.<name>
        if let Some(custom_h) = yaml_get(pipelines_h, "custom").and_then(yaml_hash) {
            manual_seen = true;
            for (k, v) in custom_h {
                let Some(cname) = yaml_scalar_to_string(k) else {
                    continue;
                };
                if let Some(arr) = yaml_array(v) {
                    let (_, inputs) = ctx.parse_pipeline_sequence(
                        arr,
                        &format!("custom_{}", cname),
                        None,
                        None,
                        None,
                        true,
                        Vec::new(),
                        &format!("pipelines.custom.{}", cname),
                    );
                    for (ik, iv) in inputs {
                        manual_inputs.entry(ik).or_insert(iv);
                    }
                }
            }
        }
    }

    if push_seen {
        ir.triggers.push(Trigger::Push {
            branches: push_branches,
            branches_ignore: Vec::new(),
            tags: Vec::new(),
            paths: Vec::new(),
            paths_ignore: Vec::new(),
        });
    }
    if pr_seen {
        ir.triggers.push(Trigger::PullRequest {
            branches: pr_branches,
            paths: Vec::new(),
            types: Vec::new(),
        });
    }
    if tag_seen {
        ir.triggers.push(Trigger::Tag { tags: tag_patterns });
    }
    if manual_seen {
        ir.triggers.push(Trigger::Manual {
            inputs: manual_inputs,
        });
    }

    Ok(ParseOutput {
        ir,
        diagnostics: diags,
    })
}
