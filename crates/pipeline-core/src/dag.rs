use std::collections::{BTreeSet, HashMap, HashSet};

use indexmap::IndexMap;

use crate::ir::{sanitize_id, EnvValue, Job, PipelineIr, StepKind};
use crate::model::{DagJobNode, DagPreview, DagWave};
use crate::secrets::{extract_gha_secret_refs, is_sensitive_key};

/// Build a deterministic topological execution DAG preview purely statically from `PipelineIr`.
/// Never executes any pipeline logic and never exposes secret values (counts only).
pub fn build_dag_preview(pipeline: &PipelineIr) -> DagPreview {
    let n = pipeline.jobs.len();
    if n == 0 {
        return DagPreview::default();
    }

    // Map known job IDs to their deterministic index in `pipeline.jobs`.
    let mut id_to_idx: HashMap<&str, usize> = HashMap::with_capacity(n);
    for (idx, job) in pipeline.jobs.iter().enumerate() {
        id_to_idx.entry(job.id.as_str()).or_insert(idx);
    }

    // Collect distinct stages in declared order for implicit stage-based ordering.
    let mut distinct_stages: Vec<String> = Vec::new();
    let mut seen_stages: HashSet<String> = HashSet::new();
    for s in &pipeline.stages {
        let trimmed = s.trim();
        if !trimmed.is_empty() && seen_stages.insert(trimmed.to_ascii_lowercase()) {
            distinct_stages.push(trimmed.to_string());
        }
    }

    let use_implicit_stages = distinct_stages.len() >= 2;
    let mut stage_to_jobs: Vec<Vec<usize>> = vec![Vec::new(); distinct_stages.len()];
    let mut job_stage_idx: Vec<Option<usize>> = vec![None; n];

    if use_implicit_stages {
        for (idx, job) in pipeline.jobs.iter().enumerate() {
            if let Some(ref st) = job.stage {
                let st_trim = st.trim();
                let found = distinct_stages
                    .iter()
                    .position(|ds| ds == st_trim)
                    .or_else(|| {
                        distinct_stages
                            .iter()
                            .position(|ds| ds.eq_ignore_ascii_case(st_trim))
                    });
                if let Some(s_idx) = found {
                    job_stage_idx[idx] = Some(s_idx);
                    stage_to_jobs[s_idx].push(idx);
                }
            }
        }
    }

    // Resolve dependency edges per job deterministically.
    let mut resolved_dep_indices: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut resolved_dep_ids: Vec<Vec<String>> = vec![Vec::new(); n];

    for (idx, job) in pipeline.jobs.iter().enumerate() {
        let mut seen_deps: HashSet<usize> = HashSet::new();

        if !job.needs.is_empty() {
            for need in &job.needs {
                let target_idx = id_to_idx.get(need.as_str()).copied().or_else(|| {
                    let sanitized = sanitize_id(need);
                    id_to_idx.get(sanitized.as_str()).copied()
                });
                if let Some(dep_idx) = target_idx {
                    if seen_deps.insert(dep_idx) {
                        resolved_dep_indices[idx].push(dep_idx);
                        resolved_dep_ids[idx].push(pipeline.jobs[dep_idx].id.clone());
                    }
                }
            }
        } else if use_implicit_stages {
            if let Some(s_idx) = job_stage_idx[idx] {
                if s_idx > 0 {
                    // Find nearest preceding stage that actually contains jobs.
                    if let Some(prev_stage) = (0..s_idx)
                        .rev()
                        .find(|&p| !stage_to_jobs[p].is_empty())
                    {
                        for &dep_idx in &stage_to_jobs[prev_stage] {
                            if dep_idx != idx && seen_deps.insert(dep_idx) {
                                resolved_dep_indices[idx].push(dep_idx);
                                resolved_dep_ids[idx].push(pipeline.jobs[dep_idx].id.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    let mut in_degree: Vec<usize> = vec![0; n];
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut total_edges: usize = 0;

    for (idx, deps) in resolved_dep_indices.iter().enumerate() {
        in_degree[idx] = deps.len();
        total_edges += deps.len();
        for &dep_idx in deps {
            dependents[dep_idx].push(idx);
        }
    }

    // Deterministic Kahn's topological wave layering.
    let mut placed: Vec<bool> = vec![false; n];
    let mut waves: Vec<DagWave> = Vec::new();

    loop {
        let ready: Vec<usize> = (0..n)
            .filter(|&i| !placed[i] && in_degree[i] == 0)
            .collect();
        if ready.is_empty() {
            break;
        }

        for &i in &ready {
            placed[i] = true;
        }

        let wave_jobs: Vec<DagJobNode> = ready
            .iter()
            .map(|&i| build_job_node(pipeline, &pipeline.jobs[i], &resolved_dep_ids[i]))
            .collect();

        waves.push(DagWave {
            wave_index: waves.len() + 1,
            jobs: wave_jobs,
        });

        for &u in &ready {
            for &v in &dependents[u] {
                in_degree[v] = in_degree[v].saturating_sub(1);
            }
        }
    }

    // Handle cycles gracefully without panicking or looping infinitely.
    let remaining: Vec<usize> = (0..n).filter(|&i| !placed[i]).collect();
    let has_cycle = !remaining.is_empty();
    if has_cycle {
        let cycle_jobs: Vec<DagJobNode> = remaining
            .iter()
            .map(|&i| build_job_node(pipeline, &pipeline.jobs[i], &resolved_dep_ids[i]))
            .collect();
        waves.push(DagWave {
            wave_index: waves.len() + 1,
            jobs: cycle_jobs,
        });
    }

    let total_waves = waves.len();
    let critical_path_len = waves.len();

    DagPreview {
        total_waves,
        total_edges,
        critical_path_len,
        has_cycle,
        waves,
    }
}

fn build_job_node(pipeline: &PipelineIr, job: &Job, depends_on: &[String]) -> DagJobNode {
    let name = job
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if !job.original_id.trim().is_empty() {
                job.original_id.clone()
            } else {
                job.id.clone()
            }
        });

    let has_approval_gate = job.manual_approval || job.environment.is_some();
    let environment = job.environment.as_ref().map(|e| e.name.clone());
    let has_matrix = job.matrix.is_some();
    let secrets_count = count_job_secrets(pipeline, job);

    DagJobNode {
        id: job.id.clone(),
        name,
        stage: job.stage.clone(),
        depends_on: depends_on.to_vec(),
        steps_count: job.steps.len(),
        has_approval_gate,
        environment,
        has_matrix,
        secrets_count,
        services_count: job.services.len(),
    }
}

fn sanitize_mermaid_id(raw: &str, fallback_idx: usize) -> String {
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            cleaned.push(ch);
        } else {
            cleaned.push('_');
        }
    }
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        format!("job_{}", fallback_idx)
    } else if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("job_{}", trimmed)
    } else {
        format!("job_{}", trimmed)
    }
}

fn escape_mermaid_label(text: &str) -> String {
    text.replace('"', "'")
        .replace(['\r', '\n'], " ")
        .trim()
        .to_string()
}

/// Render a deterministic, zero-secret Mermaid `flowchart LR` representation of a `DagPreview`.
pub fn build_dag_mermaid(
    dag: &DagPreview,
    source_platform: &str,
    target_platform: &str,
) -> String {
    let mut lines: Vec<String> = vec![
        format!(
            "%% ZeroLog Pipeline Converter — Execution DAG ({} -> {})",
            source_platform, target_platform
        ),
        "%% Generated locally — zero server uploads, zero secret values".to_string(),
        "flowchart LR".to_string(),
    ];

    if dag.waves.is_empty() {
        lines.push("  empty[\"No jobs extracted\"]".to_string());
        return format!("{}\n", lines.join("\n"));
    }

    let mut id_map: HashMap<String, String> = HashMap::new();
    let mut used_ids: HashSet<String> = HashSet::new();
    let mut seq: usize = 0;

    for wave in &dag.waves {
        for job in &wave.jobs {
            let mut candidate = sanitize_mermaid_id(&job.id, seq);
            while used_ids.contains(&candidate) {
                seq += 1;
                candidate = format!("{}_{}", sanitize_mermaid_id(&job.id, seq), seq);
            }
            used_ids.insert(candidate.clone());
            id_map.insert(job.id.clone(), candidate);
            seq += 1;
        }
    }

    let wave_offset = if dag.waves.first().is_some_and(|w| w.wave_index == 0) {
        1
    } else {
        0
    };

    for wave in &dag.waves {
        let wave_num = wave.wave_index + wave_offset;
        lines.push(format!("  subgraph wave_{}[\"Wave {}\"]", wave_num, wave_num));
        for job in &wave.jobs {
            let node_id = id_map
                .get(&job.id)
                .cloned()
                .unwrap_or_else(|| sanitize_mermaid_id(&job.id, seq));
            let mut tags: Vec<String> = vec![format!("{} steps", job.steps_count)];
            if job.has_approval_gate {
                tags.push("Approval Gate".to_string());
            }
            if job.has_matrix {
                tags.push("Matrix".to_string());
            }
            if let Some(ref env) = job.environment {
                if !env.trim().is_empty() {
                    tags.push(format!("env:{}", env.trim()));
                }
            }
            let label = escape_mermaid_label(&format!("{} ({})", job.name, tags.join(", ")));
            lines.push(format!("    {}[\"{}\"]", node_id, label));
        }
        lines.push("  end".to_string());
    }

    for wave in &dag.waves {
        for job in &wave.jobs {
            let Some(target_id) = id_map.get(&job.id) else {
                continue;
            };
            for dep in &job.depends_on {
                if let Some(dep_id) = id_map.get(dep) {
                    lines.push(format!("  {} --> {}", dep_id, target_id));
                }
            }
        }
    }

    format!("{}\n", lines.join("\n"))
}

fn collect_env_secrets(map: &IndexMap<String, EnvValue>, out: &mut BTreeSet<String>) {
    for (key, val) in map {
        match val {
            EnvValue::SecretRef(name) => {
                if !name.is_empty() {
                    out.insert(name.clone());
                }
            }
            EnvValue::Expression(expr) => {
                extract_gha_secret_refs(expr, out);
            }
            EnvValue::Literal(lit) => {
                extract_gha_secret_refs(lit, out);
                if is_sensitive_key(key) && lit.trim().starts_with('$') {
                    let var = lit
                        .trim()
                        .trim_start_matches('$')
                        .trim_matches(|c| c == '{' || c == '}' || c == '(' || c == ')');
                    if !var.is_empty()
                        && var
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        out.insert(var.to_string());
                    }
                }
            }
        }
    }
}

fn collect_command_secrets(
    cmd: &str,
    known_pipeline_secrets: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    extract_gha_secret_refs(cmd, out);
    for secret_name in known_pipeline_secrets {
        if cmd.contains(&format!("${}", secret_name))
            || cmd.contains(&format!("${{{}}}", secret_name))
            || cmd.contains(&format!("$({})", secret_name))
            || cmd.contains(&format!("secrets.{}", secret_name))
        {
            out.insert(secret_name.clone());
        }
    }
}

fn count_job_secrets(pipeline: &PipelineIr, job: &Job) -> usize {
    let mut secret_names: BTreeSet<String> = BTreeSet::new();

    collect_env_secrets(&job.env, &mut secret_names);
    if let Some(ref cond) = job.condition {
        extract_gha_secret_refs(cond, &mut secret_names);
    }

    for svc in &job.services {
        collect_env_secrets(&svc.env, &mut secret_names);
    }

    for step in &job.steps {
        collect_env_secrets(&step.env, &mut secret_names);
        if let Some(ref cond) = step.condition {
            extract_gha_secret_refs(cond, &mut secret_names);
        }
        match &step.kind {
            StepKind::Run { commands, .. } => {
                for cmd in commands {
                    collect_command_secrets(cmd, &pipeline.secrets_referenced, &mut secret_names);
                }
            }
            StepKind::Action { with, .. } => {
                collect_env_secrets(with, &mut secret_names);
            }
            StepKind::Plugin { settings, .. } => {
                collect_env_secrets(settings, &mut secret_names);
            }
            StepKind::Checkout { .. }
            | StepKind::Cache(_)
            | StepKind::ArtifactUpload(_)
            | StepKind::ArtifactDownload(_) => {}
        }
    }

    secret_names.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ir::{EnvironmentConfig, MatrixStrategy, Service, Step};
    use crate::model::Platform;

    #[test]
    fn empty_pipeline_returns_empty_dag() {
        let ir = PipelineIr::new(Platform::GithubActions);
        let dag = build_dag_preview(&ir);
        assert_eq!(dag, DagPreview::default());
        assert_eq!(dag.total_waves, 0);
        assert_eq!(dag.total_edges, 0);
        assert_eq!(dag.critical_path_len, 0);
        assert!(!dag.has_cycle);
    }

    #[test]
    fn explicit_needs_multi_wave_dag() {
        let mut ir = PipelineIr::new(Platform::GithubActions);

        let mut lint = Job::new("lint".into(), "lint".into());
        lint.name = Some("Lint".into());
        lint.steps.push(Step::new(StepKind::Run {
            commands: vec!["cargo clippy".into()],
            shell: None,
        }));

        let mut test = Job::new("test".into(), "test".into());
        test.needs = vec!["lint".into(), "nonexistent".into()];
        test.matrix = Some(MatrixStrategy::default());
        test.services.push(Service {
            name: "postgres".into(),
            image: "postgres:16".into(),
            ports: vec![],
            env: IndexMap::from([(
                "POSTGRES_PASSWORD".into(),
                EnvValue::SecretRef("PG_PASS".into()),
            )]),
            command: vec![],
        });

        let mut deploy = Job::new("deploy".into(), "deploy".into());
        deploy.needs = vec!["test".into()];
        deploy.environment = Some(EnvironmentConfig {
            name: "production".into(),
            url: None,
            source_line: None,
        });
        deploy.env.insert(
            "DEPLOY_TOKEN".into(),
            EnvValue::SecretRef("DEPLOY_TOKEN".into()),
        );

        ir.jobs = vec![lint, test, deploy];

        let dag = build_dag_preview(&ir);
        assert!(!dag.has_cycle);
        assert_eq!(dag.total_waves, 3);
        assert_eq!(dag.critical_path_len, 3);
        assert_eq!(dag.total_edges, 2);

        assert_eq!(dag.waves[0].wave_index, 1);
        assert_eq!(dag.waves[0].jobs[0].id, "lint");
        assert_eq!(dag.waves[0].jobs[0].name, "Lint");
        assert_eq!(dag.waves[0].jobs[0].steps_count, 1);

        assert_eq!(dag.waves[1].wave_index, 2);
        assert_eq!(dag.waves[1].jobs[0].id, "test");
        assert_eq!(dag.waves[1].jobs[0].depends_on, vec!["lint".to_string()]);
        assert!(dag.waves[1].jobs[0].has_matrix);
        assert_eq!(dag.waves[1].jobs[0].services_count, 1);
        assert_eq!(dag.waves[1].jobs[0].secrets_count, 1);

        assert_eq!(dag.waves[2].wave_index, 3);
        assert_eq!(dag.waves[2].jobs[0].id, "deploy");
        assert!(dag.waves[2].jobs[0].has_approval_gate);
        assert_eq!(dag.waves[2].jobs[0].environment.as_deref(), Some("production"));
        assert_eq!(dag.waves[2].jobs[0].secrets_count, 1);
    }

    #[test]
    fn implicit_stage_ordering_when_needs_empty() {
        let mut ir = PipelineIr::new(Platform::GitlabCi);
        ir.stages = vec!["lint".into(), "test".into(), "deploy".into()];

        let mut j1 = Job::new("lint_a".into(), "lint_a".into());
        j1.stage = Some("lint".into());
        let mut j2 = Job::new("lint_b".into(), "lint_b".into());
        j2.stage = Some("lint".into());
        let mut j3 = Job::new("deploy".into(), "deploy".into());
        j3.stage = Some("deploy".into());

        ir.jobs = vec![j1, j2, j3];

        let dag = build_dag_preview(&ir);
        assert!(!dag.has_cycle);
        assert_eq!(dag.total_waves, 2);
        assert_eq!(dag.total_edges, 2);
        assert_eq!(dag.waves[0].jobs.len(), 2);
        assert_eq!(dag.waves[1].jobs.len(), 1);
        assert_eq!(dag.waves[1].jobs[0].depends_on, vec!["lint_a", "lint_b"]);
    }

    #[test]
    fn cycle_is_detected_and_rendered_in_final_wave() {
        let mut ir = PipelineIr::new(Platform::GithubActions);
        let mut a = Job::new("a".into(), "a".into());
        a.needs = vec!["b".into()];
        let mut b = Job::new("b".into(), "b".into());
        b.needs = vec!["a".into()];
        let c = Job::new("c".into(), "c".into());
        ir.jobs = vec![c, a, b];

        let dag = build_dag_preview(&ir);
        assert!(dag.has_cycle);
        assert_eq!(dag.total_waves, 2);
        assert_eq!(dag.critical_path_len, 2);
        assert_eq!(dag.waves[0].jobs.len(), 1);
        assert_eq!(dag.waves[0].jobs[0].id, "c");
        assert_eq!(dag.waves[1].jobs.len(), 2);
        assert_eq!(dag.waves[1].jobs[0].id, "a");
        assert_eq!(dag.waves[1].jobs[1].id, "b");
    }
}
