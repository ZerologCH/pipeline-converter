use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::model::Platform;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineIr {
    pub name: Option<String>,
    pub source_platform: Platform,
    pub triggers: Vec<Trigger>,
    pub permissions: Option<Permissions>,
    pub concurrency: Option<Concurrency>,
    pub env: IndexMap<String, EnvValue>,
    pub secrets_referenced: BTreeSet<String>,
    pub stages: Vec<String>,
    pub default_image: Option<String>,
    pub default_services: Vec<Service>,
    pub default_before_script: Vec<String>,
    pub default_after_script: Vec<String>,
    pub default_cache: Option<CacheConfig>,
    pub includes: Vec<IncludeRef>,
    pub top_level_matrix: Option<MatrixStrategy>,
    pub top_level_labels: IndexMap<String, String>,
    pub jobs: Vec<Job>,
}

impl PipelineIr {
    pub fn new(source_platform: Platform) -> Self {
        Self {
            name: None,
            source_platform,
            triggers: Vec::new(),
            permissions: None,
            concurrency: None,
            env: IndexMap::new(),
            secrets_referenced: BTreeSet::new(),
            stages: Vec::new(),
            default_image: None,
            default_services: Vec::new(),
            default_before_script: Vec::new(),
            default_after_script: Vec::new(),
            default_cache: None,
            includes: Vec::new(),
            top_level_matrix: None,
            top_level_labels: IndexMap::new(),
            jobs: Vec::new(),
        }
    }

    pub fn total_steps(&self) -> usize {
        self.jobs.iter().map(|j| j.steps.len()).sum()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Trigger {
    Push {
        branches: Vec<String>,
        branches_ignore: Vec<String>,
        tags: Vec<String>,
        paths: Vec<String>,
        paths_ignore: Vec<String>,
    },
    PullRequest {
        branches: Vec<String>,
        paths: Vec<String>,
        types: Vec<String>,
    },
    Schedule {
        crons: Vec<String>,
    },
    Manual {
        inputs: IndexMap<String, ManualInput>,
    },
    WorkflowCall,
    Tag {
        tags: Vec<String>,
    },
    Deployment {
        environments: Vec<String>,
    },
    Custom {
        name: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualInput {
    pub description: Option<String>,
    pub required: bool,
    pub default_value: Option<String>,
    pub input_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Permissions {
    ReadAll,
    WriteAll,
    None,
    Scopes(IndexMap<String, String>),
}

impl Permissions {
    pub fn describe_scopes(&self) -> String {
        match self {
            Permissions::ReadAll => "read-all".to_string(),
            Permissions::WriteAll => "write-all".to_string(),
            Permissions::None => "none ({})".to_string(),
            Permissions::Scopes(map) => map
                .iter()
                .map(|(k, v)| format!("{}: {}", k, v))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Concurrency {
    pub group: String,
    pub cancel_in_progress: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnvValue {
    Literal(String),
    SecretRef(String),
    Expression(String),
}

impl EnvValue {
    pub fn as_raw_str(&self) -> &str {
        match self {
            EnvValue::Literal(s) | EnvValue::SecretRef(s) | EnvValue::Expression(s) => s.as_str(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Service {
    pub name: String,
    pub image: String,
    pub ports: Vec<String>,
    pub env: IndexMap<String, EnvValue>,
    pub command: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncludeRef {
    pub kind: String,
    pub reference: String,
    pub source_line: Option<usize>,
    pub source_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvironmentConfig {
    pub name: String,
    pub url: Option<String>,
    pub source_line: Option<usize>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MatrixStrategy {
    pub dimensions: IndexMap<String, Vec<String>>,
    pub include: Vec<IndexMap<String, String>>,
    pub exclude: Vec<IndexMap<String, String>>,
    pub fail_fast: Option<bool>,
    pub max_parallel: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    pub key: String,
    pub restore_keys: Vec<String>,
    pub paths: Vec<String>,
    pub policy: Option<String>,
    pub source_line: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactConfig {
    pub name: String,
    pub paths: Vec<String>,
    pub retention_days: Option<u32>,
    pub expire_in: Option<String>,
    pub reports: IndexMap<String, Vec<String>>,
    pub source_line: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactDownload {
    pub name: Option<String>,
    pub path: Option<String>,
    pub source_line: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConditionRule {
    pub expr: Option<String>,
    pub when: Option<String>,
    pub allow_failure: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub original_id: String,
    pub name: Option<String>,
    pub stage: Option<String>,
    pub needs: Vec<String>,
    pub runs_on: Vec<String>,
    pub container_image: Option<String>,
    pub services: Vec<Service>,
    pub permissions: Option<Permissions>,
    pub concurrency: Option<Concurrency>,
    pub env: IndexMap<String, EnvValue>,
    pub condition: Option<String>,
    pub condition_rules: Vec<ConditionRule>,
    pub manual_approval: bool,
    pub environment: Option<EnvironmentConfig>,
    pub matrix: Option<MatrixStrategy>,
    pub caches: Vec<CacheConfig>,
    pub artifacts_upload: Vec<ArtifactConfig>,
    pub artifacts_download: Vec<ArtifactDownload>,
    pub steps: Vec<Step>,
    pub continue_on_error: bool,
    pub timeout_minutes: Option<u32>,
    pub uses_reusable_workflow: Option<String>,
    pub source_line: Option<usize>,
}

impl Job {
    pub fn new(id: String, original_id: String) -> Self {
        Self {
            id,
            original_id,
            name: None,
            stage: None,
            needs: Vec::new(),
            runs_on: Vec::new(),
            container_image: None,
            services: Vec::new(),
            permissions: None,
            concurrency: None,
            env: IndexMap::new(),
            condition: None,
            condition_rules: Vec::new(),
            manual_approval: false,
            environment: None,
            matrix: None,
            caches: Vec::new(),
            artifacts_upload: Vec::new(),
            artifacts_download: Vec::new(),
            steps: Vec::new(),
            continue_on_error: false,
            timeout_minutes: None,
            uses_reusable_workflow: None,
            source_line: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinState {
    CommitSha(String),
    MutableTag(String),
    BranchOrUnpinned(String),
    LocalOrDocker(String),
}

impl PinState {
    pub fn classify(reference: &str) -> Self {
        let trimmed = reference.trim();
        if trimmed.starts_with("./") || trimmed.starts_with("docker://") {
            return PinState::LocalOrDocker(trimmed.to_string());
        }
        let Some((_, rev)) = trimmed.rsplit_once('@') else {
            return PinState::BranchOrUnpinned(String::new());
        };
        let rev = rev.trim();
        if rev.len() == 40 && rev.chars().all(|c| c.is_ascii_hexdigit()) {
            return PinState::CommitSha(rev.to_string());
        }
        let lower = rev.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "main" | "master" | "head" | "develop" | "dev" | "trunk" | "latest" | "edge" | ""
        ) {
            return PinState::BranchOrUnpinned(rev.to_string());
        }
        PinState::MutableTag(rev.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StepKind {
    Run {
        commands: Vec<String>,
        shell: Option<String>,
    },
    Action {
        reference: String,
        pin_state: PinState,
        with: IndexMap<String, EnvValue>,
    },
    Plugin {
        image: String,
        settings: IndexMap<String, EnvValue>,
    },
    Checkout {
        fetch_depth: Option<String>,
        raw_ref: Option<String>,
        pin_state: Option<PinState>,
    },
    Cache(CacheConfig),
    ArtifactUpload(ArtifactConfig),
    ArtifactDownload(ArtifactDownload),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Step {
    pub id: Option<String>,
    pub name: Option<String>,
    pub kind: StepKind,
    pub image: Option<String>,
    pub env: IndexMap<String, EnvValue>,
    pub working_directory: Option<String>,
    pub condition: Option<String>,
    pub continue_on_error: bool,
    pub timeout_minutes: Option<u32>,
    pub source_line: Option<usize>,
}

impl Step {
    pub fn new(kind: StepKind) -> Self {
        Self {
            id: None,
            name: None,
            kind,
            image: None,
            env: IndexMap::new(),
            working_directory: None,
            condition: None,
            continue_on_error: false,
            timeout_minutes: None,
            source_line: None,
        }
    }
}

/// Sanitize a job/step identifier for GitHub Actions / Forgejo Actions (`[A-Za-z_][A-Za-z0-9_-]*`).
pub fn sanitize_id(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        return "job".to_string();
    }
    let first = out.chars().next().unwrap();
    if !(first.is_ascii_alphabetic() || first == '_') {
        format!("job_{}", out)
    } else {
        out
    }
}
