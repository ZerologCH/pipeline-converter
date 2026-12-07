use serde::Deserialize;

use crate::model::{DetectPlatformResponse, Platform};

/// Maximum number of bytes inspected by the static platform detector.
/// Keeps auto-detection strictly O(1)-bounded even on multi-megabyte inputs.
const MAX_DETECT_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Deserialize)]
struct DetectPlatformRequest {
    #[serde(alias = "input_yaml", alias = "content")]
    input: String,
    #[serde(default)]
    filename: Option<String>,
}

fn bounded_slice(input: &str) -> &str {
    if input.len() <= MAX_DETECT_BYTES {
        return input;
    }
    let mut end = MAX_DETECT_BYTES;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    &input[..end]
}

fn normalize_filename(filename: Option<&str>) -> Option<(String, String)> {
    let raw = filename?.trim();
    if raw.is_empty() {
        return None;
    }
    let norm = raw.replace('\\', "/").to_ascii_lowercase();
    let basename = norm
        .rsplit('/')
        .next()
        .unwrap_or(norm.as_str())
        .to_string();
    Some((norm, basename))
}

fn filename_platform_hint(filename: Option<&str>) -> Option<Platform> {
    let (norm, basename) = normalize_filename(filename)?;

    if basename == "jenkinsfile"
        || basename.starts_with("jenkinsfile.")
        || basename.ends_with(".jenkinsfile")
    {
        return Some(Platform::JenkinsDeclarative);
    }
    if norm.contains(".circleci/")
        || (norm.contains("circleci/")
            && (basename == "config.yml" || basename == "config.yaml"))
    {
        return Some(Platform::CircleCi);
    }
    if basename == "bitbucket-pipelines.yml" || basename == "bitbucket-pipelines.yaml" {
        return Some(Platform::BitbucketPipelines);
    }
    if basename == "azure-pipelines.yml"
        || basename == "azure-pipelines.yaml"
        || norm.contains("azure-pipelines/")
    {
        return Some(Platform::AzurePipelines);
    }
    if basename == ".drone.yml"
        || basename == ".drone.yaml"
        || norm.contains("drone-ci/")
    {
        return Some(Platform::DroneCi);
    }
    if basename == ".woodpecker.yml"
        || basename == ".woodpecker.yaml"
        || norm.contains(".woodpecker/")
        || norm.contains("woodpecker-ci/")
    {
        return Some(Platform::WoodpeckerCi);
    }
    if basename == ".gitlab-ci.yml" || basename == ".gitlab-ci.yaml" {
        return Some(Platform::GitlabCi);
    }
    if norm.contains(".forgejo/workflows/") || norm.contains("forgejo-actions/") {
        return Some(Platform::ForgejoActions);
    }
    if norm.contains(".gitea/workflows/") || norm.contains("gitea-actions/") {
        return Some(Platform::GiteaActions);
    }
    if norm.contains(".github/workflows/") || norm.contains("github-actions/") {
        return Some(Platform::GithubActions);
    }

    None
}

/// Strip surrounding quotes and inline YAML comment from a scalar value.
fn clean_yaml_scalar(raw: &str) -> String {
    let without_comment = match raw.find(" #") {
        Some(idx) => &raw[..idx],
        None => raw,
    };
    without_comment
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

/// Extract `(indent, key, raw_value)` from a YAML-like line, skipping comments and blank lines.
fn parse_yaml_kv_line(line: &str) -> Option<(usize, &str, &str)> {
    let trimmed_end = line.trim_end();
    if trimmed_end.is_empty() {
        return None;
    }
    let indent = trimmed_end.len() - trimmed_end.trim_start_matches([' ', '\t']).len();
    let trimmed = &trimmed_end[indent..];
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "---" || trimmed == "..." {
        return None;
    }
    let body = trimmed.strip_prefix("- ").unwrap_or(trimmed).trim_start();
    let colon = body.find(':')?;
    let key = body[..colon].trim().trim_matches('"').trim_matches('\'');
    if key.is_empty() || key.contains(' ') {
        return None;
    }
    let after = &body[colon + 1..];
    // Ensure colon is key separator (end of line or followed by whitespace)
    if !after.is_empty() && !after.starts_with([' ', '\t']) {
        return None;
    }
    Some((indent, key, after.trim()))
}

struct LineSignals {
    has_tekton_api: bool,
    has_argo_api: bool,
    kind_tekton: bool,
    kind_argo: bool,
    kind_pipeline: bool,
    drone_type: bool,
    has_task_spec_or_ref: bool,
    has_templates_or_entrypoint: bool,
    top_version_circleci: bool,
    top_workflows: bool,
    top_jobs: bool,
    top_orbs: bool,
    top_pipelines: bool,
    top_on: bool,
    top_when: bool,
    top_steps: bool,
    top_stages: bool,
    top_pool: bool,
    top_trigger: bool,
    top_workflow: bool,
    top_default: bool,
    top_include: bool,
    top_before_script: bool,
    has_vm_image: bool,
    has_azure_step_or_stage: bool,
    has_bb_section: bool,
    has_runs_on: bool,
    has_uses: bool,
    has_steps: bool,
    has_image: bool,
    has_commands: bool,
    has_script: bool,
    has_before_script: bool,
    has_rules: bool,
    has_artifacts: bool,
    has_stage_key: bool,
    has_only_or_except: bool,
    has_gitlab_ci_vars: bool,
    has_jenkins_pipeline_block: bool,
    has_jenkins_node_block: bool,
    has_jenkins_stages_block: bool,
    has_jenkins_stage_or_steps: bool,
}

fn collect_signals(sample: &str) -> LineSignals {
    let mut sig = LineSignals {
        has_tekton_api: false,
        has_argo_api: false,
        kind_tekton: false,
        kind_argo: false,
        kind_pipeline: false,
        drone_type: false,
        has_task_spec_or_ref: false,
        has_templates_or_entrypoint: false,
        top_version_circleci: false,
        top_workflows: false,
        top_jobs: false,
        top_orbs: false,
        top_pipelines: false,
        top_on: false,
        top_when: false,
        top_steps: false,
        top_stages: false,
        top_pool: false,
        top_trigger: false,
        top_workflow: false,
        top_default: false,
        top_include: false,
        top_before_script: false,
        has_vm_image: false,
        has_azure_step_or_stage: false,
        has_bb_section: false,
        has_runs_on: false,
        has_uses: false,
        has_steps: false,
        has_image: false,
        has_commands: false,
        has_script: false,
        has_before_script: false,
        has_rules: false,
        has_artifacts: false,
        has_stage_key: false,
        has_only_or_except: false,
        has_gitlab_ci_vars: false,
        has_jenkins_pipeline_block: false,
        has_jenkins_node_block: false,
        has_jenkins_stages_block: false,
        has_jenkins_stage_or_steps: false,
    };

    for raw_line in sample.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with("/*") {
            continue;
        }

        // Jenkins Groovy DSL checks (skip YAML comments)
        if !trimmed.starts_with('#') {
            if trimmed.starts_with("pipeline {") || trimmed.starts_with("pipeline{") {
                sig.has_jenkins_pipeline_block = true;
            }
            if trimmed.starts_with("node {")
                || trimmed.starts_with("node{")
                || trimmed.starts_with("node(")
            {
                sig.has_jenkins_node_block = true;
            }
            if trimmed.starts_with("stages {") || trimmed.starts_with("stages{") {
                sig.has_jenkins_stages_block = true;
            }
            if trimmed.starts_with("stage(")
                || trimmed.starts_with("steps {")
                || trimmed.starts_with("steps{")
                || trimmed.starts_with("agent ")
                || trimmed.starts_with("agent{")
            {
                sig.has_jenkins_stage_or_steps = true;
            }
        }

        if raw_line.contains("$CI_COMMIT_")
            || raw_line.contains("$CI_PIPELINE_")
            || raw_line.contains("${CI_COMMIT_")
            || raw_line.contains("${CI_PIPELINE_")
        {
            sig.has_gitlab_ci_vars = true;
        }

        if let Some((indent, key, val_raw)) = parse_yaml_kv_line(raw_line) {
            let val = clean_yaml_scalar(val_raw);
            let val_lower = val.to_ascii_lowercase();
            let is_top = indent == 0 && !trimmed.starts_with("- ");

            match key {
                "apiVersion" => {
                    if val_lower.contains("tekton.dev/") {
                        sig.has_tekton_api = true;
                    }
                    if val_lower.contains("argoproj.io/") {
                        sig.has_argo_api = true;
                    }
                }
                "kind" => match val.as_str() {
                    "Pipeline" | "PipelineRun" | "Task" | "TaskRun" => sig.kind_tekton = true,
                    "Workflow" | "CronWorkflow" | "WorkflowTemplate"
                    | "ClusterWorkflowTemplate" => sig.kind_argo = true,
                    _ if val_lower == "pipeline" => sig.kind_pipeline = true,
                    _ => {}
                },
                "type" => {
                    if matches!(
                        val_lower.as_str(),
                        "docker" | "kubernetes" | "exec" | "ssh" | "digitalocean" | "vm"
                    ) {
                        sig.drone_type = true;
                    }
                }
                "taskSpec" | "taskRef" | "pipelineSpec" | "pipelineRef" => {
                    sig.has_task_spec_or_ref = true;
                }
                "templates" | "workflowSpec" | "entrypoint" => {
                    sig.has_templates_or_entrypoint = true;
                }
                "version" if is_top => {
                    if matches!(val.as_str(), "2" | "2.0" | "2.1") {
                        sig.top_version_circleci = true;
                    }
                }
                "workflows" if is_top => sig.top_workflows = true,
                "jobs" if is_top => sig.top_jobs = true,
                "orbs" if is_top => sig.top_orbs = true,
                "pipelines" if is_top => sig.top_pipelines = true,
                "on" if is_top => sig.top_on = true,
                "when" if is_top => sig.top_when = true,
                "steps" => {
                    sig.has_steps = true;
                    if is_top {
                        sig.top_steps = true;
                    }
                }
                "stages" if is_top => sig.top_stages = true,
                "pool" if is_top => sig.top_pool = true,
                "trigger" if is_top => sig.top_trigger = true,
                "workflow" if is_top => sig.top_workflow = true,
                "default" => {
                    if is_top {
                        sig.top_default = true;
                    } else {
                        sig.has_bb_section = true;
                    }
                }
                "include" if is_top => sig.top_include = true,
                "vmImage" => sig.has_vm_image = true,
                "task" | "displayName" | "job" | "deployment" => {
                    if trimmed.starts_with("- ") || key == "displayName" {
                        sig.has_azure_step_or_stage = true;
                    }
                }
                "stage" => {
                    if trimmed.starts_with("- ") {
                        sig.has_azure_step_or_stage = true;
                    } else {
                        sig.has_stage_key = true;
                    }
                }
                "branches" | "pull-requests" | "tags" | "custom" if !is_top => {
                    sig.has_bb_section = true;
                }
                "runs-on" => sig.has_runs_on = true,
                "uses" => sig.has_uses = true,
                "image" => sig.has_image = true,
                "commands" => sig.has_commands = true,
                "script" => sig.has_script = true,
                "before_script" => {
                    sig.has_before_script = true;
                    if is_top {
                        sig.top_before_script = true;
                    }
                }
                "rules" => sig.has_rules = true,
                "artifacts" => sig.has_artifacts = true,
                "only" | "except" => sig.has_only_or_except = true,
                _ => {}
            }
        }
    }

    sig
}

fn matched(
    platform: Platform,
    confidence: &str,
    reason_en: &str,
    reason_de: &str,
) -> DetectPlatformResponse {
    DetectPlatformResponse {
        detected: true,
        platform: Some(platform.id().to_string()),
        confidence: confidence.to_string(),
        reason_en: reason_en.to_string(),
        reason_de: reason_de.to_string(),
    }
}

fn unmatched(reason_en: &str, reason_de: &str) -> DetectPlatformResponse {
    DetectPlatformResponse {
        detected: false,
        platform: None,
        confidence: "none".to_string(),
        reason_en: reason_en.to_string(),
        reason_de: reason_de.to_string(),
    }
}

/// Purely static local auto-detector for all 12 supported CI/CD platforms.
/// Never executes any code and safely bounds large inputs.
pub fn detect_platform(input: &str, filename: Option<&str>) -> DetectPlatformResponse {
    if input.trim().is_empty() {
        return unmatched(
            "Input is empty; paste or load a CI/CD pipeline configuration to auto-detect its platform.",
            "Die Eingabe ist leer; fügen Sie eine CI/CD-Pipeline-Konfiguration ein oder laden Sie eine Datei zur automatischen Plattform-Erkennung.",
        );
    }

    let sample = bounded_slice(input);
    let lower = sample.to_ascii_lowercase();
    let fn_hint = filename_platform_hint(filename);
    let sig = collect_signals(sample);

    // 1. Tekton Pipelines (Kubernetes CRD)
    if sig.has_tekton_api || (sig.kind_tekton && sig.has_task_spec_or_ref) {
        return matched(
            Platform::Tekton,
            "high",
            "Detected Tekton Pipelines Kubernetes CRD ('apiVersion: tekton.dev/*' or 'kind: Pipeline/PipelineRun' with taskSpec/taskRef).",
            "Tekton-Pipelines-Kubernetes-CRD erkannt ('apiVersion: tekton.dev/*' oder 'kind: Pipeline/PipelineRun' mit taskSpec/taskRef).",
        );
    }

    // 2. Argo Workflows (Kubernetes CRD)
    if sig.has_argo_api || (sig.kind_argo && sig.has_templates_or_entrypoint) {
        return matched(
            Platform::ArgoWorkflows,
            "high",
            "Detected Argo Workflows Kubernetes CRD ('apiVersion: argoproj.io/*' or 'kind: Workflow/CronWorkflow' with templates).",
            "Argo-Workflows-Kubernetes-CRD erkannt ('apiVersion: argoproj.io/*' oder 'kind: Workflow/CronWorkflow' mit templates).",
        );
    }

    // 3. Jenkins Declarative / Scripted Groovy DSL
    if fn_hint == Some(Platform::JenkinsDeclarative)
        || sig.has_jenkins_pipeline_block
        || (sig.has_jenkins_node_block && sig.has_jenkins_stage_or_steps)
        || (sig.has_jenkins_stages_block && sig.has_jenkins_stage_or_steps)
    {
        return matched(
            Platform::JenkinsDeclarative,
            "high",
            "Detected Jenkinsfile Groovy DSL ('pipeline { ... }', 'stages { ... }', or Jenkinsfile filename).",
            "Jenkinsfile-Groovy-DSL erkannt ('pipeline { ... }', 'stages { ... }' oder Jenkinsfile-Dateiname).",
        );
    }

    // 4. CircleCI
    if sig.top_version_circleci && (sig.top_workflows || sig.top_jobs || sig.top_orbs) {
        return matched(
            Platform::CircleCi,
            "high",
            "Detected CircleCI configuration (top-level 'version: 2/2.1' with 'workflows:'/'jobs:').",
            "CircleCI-Konfiguration erkannt (Top-Level 'version: 2/2.1' mit 'workflows:'/'jobs:').",
        );
    }

    // 5. Bitbucket Pipelines
    if sig.top_pipelines && (sig.has_bb_section || sig.has_script || sig.has_steps) {
        return matched(
            Platform::BitbucketPipelines,
            "high",
            "Detected Bitbucket Pipelines configuration (top-level 'pipelines:' with branch/default step definitions).",
            "Bitbucket-Pipelines-Konfiguration erkannt (Top-Level 'pipelines:' mit Branch- oder Default-Schrittdefinitionen).",
        );
    }

    // 6. Drone CI
    if sig.kind_pipeline && sig.drone_type && sig.has_steps {
        return matched(
            Platform::DroneCi,
            "high",
            "Detected Drone CI configuration ('kind: pipeline' with 'type: docker/kubernetes/exec' and 'steps:').",
            "Drone-CI-Konfiguration erkannt ('kind: pipeline' mit 'type: docker/kubernetes/exec' und 'steps:').",
        );
    }
    if sig.kind_pipeline && sig.has_steps {
        return matched(
            Platform::DroneCi,
            "medium",
            "Detected Drone CI style pipeline ('kind: pipeline' with 'steps:').",
            "Drone-CI-Pipeline-Struktur erkannt ('kind: pipeline' mit 'steps:').",
        );
    }

    // 7. Azure DevOps Pipelines
    if (sig.has_vm_image || sig.top_pool)
        && (sig.top_stages || sig.top_jobs || sig.has_steps || sig.top_trigger || sig.has_azure_step_or_stage)
    {
        return matched(
            Platform::AzurePipelines,
            "high",
            "Detected Azure DevOps Pipelines configuration ('pool:'/'vmImage:' with stages, jobs, steps, or trigger).",
            "Azure-DevOps-Pipelines-Konfiguration erkannt ('pool:'/'vmImage:' mit Stages, Jobs, Steps oder Trigger).",
        );
    }
    if sig.top_trigger && sig.has_azure_step_or_stage {
        return matched(
            Platform::AzurePipelines,
            "high",
            "Detected Azure DevOps Pipelines configuration ('trigger:' with stage/job/task definitions).",
            "Azure-DevOps-Pipelines-Konfiguration erkannt ('trigger:' mit Stage-, Job- oder Task-Definitionen).",
        );
    }

    // 8. Woodpecker CI
    if !sig.kind_pipeline
        && !sig.top_jobs
        && !sig.top_pipelines
        && sig.top_steps
        && (sig.has_image || sig.has_commands)
    {
        if sig.top_when {
            return matched(
                Platform::WoodpeckerCi,
                "high",
                "Detected Woodpecker CI configuration (top-level 'when:' and 'steps:' with 'image:'/'commands:').",
                "Woodpecker-CI-Konfiguration erkannt (Top-Level 'when:' und 'steps:' mit 'image:'/'commands:').",
            );
        }
        if sig.has_image && sig.has_commands {
            return matched(
                Platform::WoodpeckerCi,
                "medium",
                "Detected Woodpecker CI style configuration (top-level 'steps:' with 'image:' and 'commands:').",
                "Woodpecker-CI-Struktur erkannt (Top-Level 'steps:' mit 'image:' und 'commands:').",
            );
        }
    }

    // 9. Actions family: Forgejo Actions / Gitea Actions / GitHub Actions
    let is_actions_syntax = (sig.top_on && sig.top_jobs)
        || (sig.top_jobs && (sig.has_runs_on || sig.has_uses));

    if is_actions_syntax {
        // Explicit workflow directory filename hint wins for Actions variants
        match fn_hint {
            Some(Platform::ForgejoActions) => {
                return matched(
                    Platform::ForgejoActions,
                    "high",
                    "Detected Forgejo Actions workflow ('.forgejo/workflows/' path with Actions syntax).",
                    "Forgejo-Actions-Workflow erkannt (Pfad '.forgejo/workflows/' mit Actions-Syntax).",
                );
            }
            Some(Platform::GiteaActions) => {
                return matched(
                    Platform::GiteaActions,
                    "high",
                    "Detected Gitea Actions workflow ('.gitea/workflows/' path with Actions syntax).",
                    "Gitea-Actions-Workflow erkannt (Pfad '.gitea/workflows/' mit Actions-Syntax).",
                );
            }
            Some(Platform::GithubActions) => {
                return matched(
                    Platform::GithubActions,
                    "high",
                    "Detected GitHub Actions workflow ('.github/workflows/' path with 'on:'/'jobs:' syntax).",
                    "GitHub-Actions-Workflow erkannt (Pfad '.github/workflows/' mit 'on:'/'jobs:'-Syntax).",
                );
            }
            _ => {}
        }

        // Content-based disambiguation for Forgejo / Gitea / GitHub Actions
        if lower.contains("code.forgejo.org")
            || lower.contains("codeberg.org")
            || lower.contains("forgejo.")
            || lower.contains("forgejo-")
            || lower.contains("forgejo_")
            || lower.contains("forgejo")
        {
            let conf = if lower.contains("code.forgejo.org")
                || lower.contains("codeberg.org")
                || lower.contains("forgejo.")
                || lower.contains("forgejo-")
                || lower.contains("forgejo_")
            {
                "high"
            } else {
                "medium"
            };
            return matched(
                Platform::ForgejoActions,
                conf,
                "Detected Forgejo Actions workflow (Actions 'on:'/'jobs:' syntax referencing Forgejo or Codeberg).",
                "Forgejo-Actions-Workflow erkannt (Actions-'on:'/'jobs:'-Syntax mit Verweis auf Forgejo oder Codeberg).",
            );
        }

        if lower.contains("gitea.com")
            || lower.contains("gitea.")
            || lower.contains("gitea-")
            || lower.contains("gitea_")
            || lower.contains("gitea")
        {
            let conf = if lower.contains("gitea.com")
                || lower.contains("gitea.")
                || lower.contains("gitea-")
                || lower.contains("gitea_")
            {
                "high"
            } else {
                "medium"
            };
            return matched(
                Platform::GiteaActions,
                conf,
                "Detected Gitea Actions workflow (Actions 'on:'/'jobs:' syntax referencing Gitea).",
                "Gitea-Actions-Workflow erkannt (Actions-'on:'/'jobs:'-Syntax mit Verweis auf Gitea).",
            );
        }

        let conf = if sig.top_on && sig.top_jobs && (sig.has_runs_on || sig.has_uses) {
            "high"
        } else {
            "medium"
        };
        return matched(
            Platform::GithubActions,
            conf,
            "Detected GitHub Actions workflow ('on:', 'jobs:', and 'runs-on:'/'uses:' syntax).",
            "GitHub-Actions-Workflow erkannt ('on:', 'jobs:' und 'runs-on:'/'uses:'-Syntax).",
        );
    }

    // 10. GitLab CI/CD
    if (sig.top_stages
        || sig.top_workflow
        || sig.top_default
        || sig.top_before_script
        || sig.top_include
        || sig.has_gitlab_ci_vars)
        && (sig.has_script
            || sig.has_before_script
            || sig.has_rules
            || sig.has_artifacts
            || sig.has_stage_key)
    {
        return matched(
            Platform::GitlabCi,
            "high",
            "Detected GitLab CI/CD configuration ('stages:'/'workflow:' with 'script:'/'rules:'/'artifacts:').",
            "GitLab-CI/CD-Konfiguration erkannt ('stages:'/'workflow:' mit 'script:'/'rules:'/'artifacts:').",
        );
    }

    if sig.has_script
        && (sig.has_stage_key
            || sig.has_rules
            || sig.has_artifacts
            || sig.has_before_script
            || sig.has_only_or_except)
    {
        return matched(
            Platform::GitlabCi,
            "medium",
            "Detected GitLab CI/CD job structure ('script:' with 'stage:'/'rules:'/'artifacts:').",
            "GitLab-CI/CD-Jobstruktur erkannt ('script:' mit 'stage:'/'rules:'/'artifacts:').",
        );
    }

    // 11. Unambiguous filename fallback for minimal configurations
    if let Some(platform) = fn_hint {
        return match platform {
            Platform::CircleCi => matched(
                Platform::CircleCi,
                "high",
                "Detected CircleCI configuration from '.circleci/config.yml' filename.",
                "CircleCI-Konfiguration anhand des Dateinamens '.circleci/config.yml' erkannt.",
            ),
            Platform::BitbucketPipelines => matched(
                Platform::BitbucketPipelines,
                "high",
                "Detected Bitbucket Pipelines configuration from 'bitbucket-pipelines.yml' filename.",
                "Bitbucket-Pipelines-Konfiguration anhand des Dateinamens 'bitbucket-pipelines.yml' erkannt.",
            ),
            Platform::AzurePipelines => matched(
                Platform::AzurePipelines,
                "high",
                "Detected Azure DevOps Pipelines configuration from 'azure-pipelines.yml' filename.",
                "Azure-DevOps-Pipelines-Konfiguration anhand des Dateinamens 'azure-pipelines.yml' erkannt.",
            ),
            Platform::DroneCi => matched(
                Platform::DroneCi,
                "high",
                "Detected Drone CI configuration from '.drone.yml' filename.",
                "Drone-CI-Konfiguration anhand des Dateinamens '.drone.yml' erkannt.",
            ),
            Platform::WoodpeckerCi => matched(
                Platform::WoodpeckerCi,
                "high",
                "Detected Woodpecker CI configuration from '.woodpecker.yml' filename.",
                "Woodpecker-CI-Konfiguration anhand des Dateinamens '.woodpecker.yml' erkannt.",
            ),
            Platform::GitlabCi => matched(
                Platform::GitlabCi,
                "high",
                "Detected GitLab CI/CD configuration from '.gitlab-ci.yml' filename.",
                "GitLab-CI/CD-Konfiguration anhand des Dateinamens '.gitlab-ci.yml' erkannt.",
            ),
            Platform::ForgejoActions => matched(
                Platform::ForgejoActions,
                "high",
                "Detected Forgejo Actions workflow from '.forgejo/workflows/' path.",
                "Forgejo-Actions-Workflow anhand des Pfads '.forgejo/workflows/' erkannt.",
            ),
            Platform::GiteaActions => matched(
                Platform::GiteaActions,
                "high",
                "Detected Gitea Actions workflow from '.gitea/workflows/' path.",
                "Gitea-Actions-Workflow anhand des Pfads '.gitea/workflows/' erkannt.",
            ),
            Platform::GithubActions => matched(
                Platform::GithubActions,
                "high",
                "Detected GitHub Actions workflow from '.github/workflows/' path.",
                "GitHub-Actions-Workflow anhand des Pfads '.github/workflows/' erkannt.",
            ),
            Platform::JenkinsDeclarative => matched(
                Platform::JenkinsDeclarative,
                "high",
                "Detected Jenkinsfile from filename.",
                "Jenkinsfile anhand des Dateinamens erkannt.",
            ),
            Platform::Tekton => matched(
                Platform::Tekton,
                "medium",
                "Detected Tekton Pipelines configuration from filename.",
                "Tekton-Pipelines-Konfiguration anhand des Dateinamens erkannt.",
            ),
            Platform::ArgoWorkflows => matched(
                Platform::ArgoWorkflows,
                "medium",
                "Detected Argo Workflows configuration from filename.",
                "Argo-Workflows-Konfiguration anhand des Dateinamens erkannt.",
            ),
        };
    }

    unmatched(
        "Could not confidently identify a supported CI/CD platform from the input; select the source platform manually.",
        "Es konnte keine unterstützte CI/CD-Plattform eindeutig erkannt werden; wählen Sie die Quell-Plattform manuell aus.",
    )
}

/// Auto-detect CI/CD platform from a JSON request `{"input": "...", "filename": "..."}`.
pub fn detect_platform_json(req_json: &str) -> String {
    let resp = match serde_json::from_str::<DetectPlatformRequest>(req_json) {
        Ok(req) => detect_platform(&req.input, req.filename.as_deref()),
        Err(e) => unmatched(
            &format!("Invalid JSON request: {}", e),
            &format!("Ungültige JSON-Anfrage: {}", e),
        ),
    };
    serde_json::to_string(&resp).unwrap_or_else(|_| {
        "{\"detected\":false,\"platform\":null,\"confidence\":\"none\",\"reason_en\":\"Serialization error\",\"reason_de\":\"Serialisierungsfehler\"}"
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_huge_inputs_are_safe() {
        let empty = detect_platform("   \n\t ", None);
        assert!(!empty.detected);
        assert_eq!(empty.platform, None);
        assert_eq!(empty.confidence, "none");

        let huge = format!("apiVersion: tekton.dev/v1\nkind: Pipeline\n# {}", "x".repeat(400_000));
        let res = detect_platform(&huge, None);
        assert!(res.detected);
        assert_eq!(res.platform.as_deref(), Some("tekton"));
        assert_eq!(res.confidence, "high");
    }

    #[test]
    fn detect_json_contract() {
        let json = serde_json::json!({
            "input": "pipeline {\n  agent any\n  stages {\n    stage('Build') { steps { sh 'echo ok' } }\n  }\n}\n",
            "filename": "Jenkinsfile"
        })
        .to_string();
        let out = detect_platform_json(&json);
        let parsed: DetectPlatformResponse = serde_json::from_str(&out).unwrap();
        assert!(parsed.detected);
        assert_eq!(parsed.platform.as_deref(), Some("jenkins-declarative"));
        assert_eq!(parsed.confidence, "high");
        assert!(!parsed.reason_de.contains('ß'));
    }
}
