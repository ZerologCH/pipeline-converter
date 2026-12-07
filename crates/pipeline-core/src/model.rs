use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

pub const ENGINE_VERSION: &str = "0.9.0";
pub const IR_SCHEMA_VERSION: &str = "pipeline-ir/v1";
pub const MANIFEST_SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    GithubActions,
    GitlabCi,
    ForgejoActions,
    WoodpeckerCi,
    JenkinsDeclarative,
    GiteaActions,
    DroneCi,
    AzurePipelines,
    BitbucketPipelines,
    CircleCi,
    Tekton,
    ArgoWorkflows,
}

impl Platform {
    pub const ALL: [Platform; 12] = [
        Platform::GithubActions,
        Platform::GitlabCi,
        Platform::ForgejoActions,
        Platform::WoodpeckerCi,
        Platform::JenkinsDeclarative,
        Platform::GiteaActions,
        Platform::DroneCi,
        Platform::AzurePipelines,
        Platform::BitbucketPipelines,
        Platform::CircleCi,
        Platform::Tekton,
        Platform::ArgoWorkflows,
    ];

    pub fn all() -> &'static [Platform] {
        &Self::ALL
    }

    pub fn id(self) -> &'static str {
        match self {
            Platform::GithubActions => "github-actions",
            Platform::GitlabCi => "gitlab-ci",
            Platform::ForgejoActions => "forgejo-actions",
            Platform::WoodpeckerCi => "woodpecker-ci",
            Platform::JenkinsDeclarative => "jenkins-declarative",
            Platform::GiteaActions => "gitea-actions",
            Platform::DroneCi => "drone-ci",
            Platform::AzurePipelines => "azure-pipelines",
            Platform::BitbucketPipelines => "bitbucket-pipelines",
            Platform::CircleCi => "circleci",
            Platform::Tekton => "tekton",
            Platform::ArgoWorkflows => "argo-workflows",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Platform::GithubActions => "GitHub Actions",
            Platform::GitlabCi => "GitLab CI/CD",
            Platform::ForgejoActions => "Forgejo Actions",
            Platform::WoodpeckerCi => "Woodpecker CI",
            Platform::JenkinsDeclarative => "Jenkins (Declarative)",
            Platform::GiteaActions => "Gitea Actions",
            Platform::DroneCi => "Drone CI",
            Platform::AzurePipelines => "Azure DevOps Pipelines",
            Platform::BitbucketPipelines => "Bitbucket Pipelines",
            Platform::CircleCi => "CircleCI",
            Platform::Tekton => "Tekton Pipelines",
            Platform::ArgoWorkflows => "Argo Workflows",
        }
    }

    pub fn default_filename(self) -> &'static str {
        match self {
            Platform::GithubActions => ".github/workflows/converted.yml",
            Platform::GitlabCi => ".gitlab-ci.yml",
            Platform::ForgejoActions => ".forgejo/workflows/converted.yml",
            Platform::WoodpeckerCi => ".woodpecker.yml",
            Platform::JenkinsDeclarative => "Jenkinsfile",
            Platform::GiteaActions => ".gitea/workflows/converted.yml",
            Platform::DroneCi => ".drone.yml",
            Platform::AzurePipelines => "azure-pipelines.yml",
            Platform::BitbucketPipelines => "bitbucket-pipelines.yml",
            Platform::CircleCi => ".circleci/config.yml",
            Platform::Tekton => "pipeline.yaml",
            Platform::ArgoWorkflows => "workflow.yaml",
        }
    }

    pub fn native_linter(self) -> &'static str {
        match self {
            Platform::GithubActions => "actionlint",
            Platform::GitlabCi => "gitlab-ci.schema.json",
            Platform::ForgejoActions => "actionlint",
            Platform::WoodpeckerCi => "woodpecker-cli lint",
            Platform::JenkinsDeclarative => "Jenkins Declarative static validator",
            Platform::GiteaActions => "actionlint",
            Platform::DroneCi => "Drone CI static schema & DAG validator",
            Platform::AzurePipelines => "Azure Pipelines static schema & DAG validator",
            Platform::BitbucketPipelines => "Bitbucket Pipelines static schema & DAG validator",
            Platform::CircleCi => "CircleCI static schema & workflow validator",
            Platform::Tekton => "Tekton Pipelines CRD & DAG validator",
            Platform::ArgoWorkflows => "Argo Workflows CRD & DAG validator",
        }
    }

    pub fn supports_actions_syntax(self) -> bool {
        matches!(
            self,
            Platform::GithubActions | Platform::ForgejoActions | Platform::GiteaActions
        )
    }

    pub fn supports_granular_token_permissions(self) -> bool {
        matches!(
            self,
            Platform::GithubActions | Platform::ForgejoActions | Platform::GiteaActions
        )
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

impl FromStr for Platform {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "github-actions" | "github" | "gha" => Ok(Platform::GithubActions),
            "gitlab-ci" | "gitlab" => Ok(Platform::GitlabCi),
            "forgejo-actions" | "forgejo" => Ok(Platform::ForgejoActions),
            "woodpecker-ci" | "woodpecker" => Ok(Platform::WoodpeckerCi),
            "jenkins-declarative" | "jenkins" | "jenkinsfile" => Ok(Platform::JenkinsDeclarative),
            "gitea-actions" | "gitea" => Ok(Platform::GiteaActions),
            "drone-ci" | "drone" => Ok(Platform::DroneCi),
            "azure-pipelines" | "azure" | "ado" | "azure-devops" => Ok(Platform::AzurePipelines),
            "bitbucket-pipelines" | "bitbucket" | "bb" => Ok(Platform::BitbucketPipelines),
            "circleci" | "circle" | "circle-ci" => Ok(Platform::CircleCi),
            "tekton" | "tekton-pipelines" | "tkn" => Ok(Platform::Tekton),
            "argo-workflows" | "argo" | "argoworkflows" => Ok(Platform::ArgoWorkflows),
            other => Err(format!(
                "Unsupported platform '{}'. Supported platforms: github-actions, gitlab-ci, forgejo-actions, woodpecker-ci, jenkins-declarative, gitea-actions, drone-ci, azure-pipelines, bitbucket-pipelines, circleci, tekton, argo-workflows",
                other
            )),
        }
    }
}

/// Return all directed `(source, target)` conversion pairs across all supported platforms.
pub fn supported_directions() -> Vec<(Platform, Platform)> {
    let mut dirs = Vec::with_capacity(Platform::ALL.len() * (Platform::ALL.len() - 1));
    for src in Platform::ALL {
        for dst in Platform::ALL {
            if src != dst {
                dirs.push((src, dst));
            }
        }
    }
    dirs
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Readiness {
    Ready,
    ReviewRequired,
    Blocked,
}

impl Readiness {
    pub fn as_str(self) -> &'static str {
        match self {
            Readiness::Ready => "ready",
            Readiness::ReviewRequired => "review_required",
            Readiness::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Blocker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureStatus {
    Exact,
    EquivalentWithConditions,
    Partial,
    Unsupported,
    Blocked,
}

impl FeatureStatus {
    pub fn rank(self) -> u8 {
        match self {
            FeatureStatus::Exact => 0,
            FeatureStatus::EquivalentWithConditions => 1,
            FeatureStatus::Partial => 2,
            FeatureStatus::Unsupported => 3,
            FeatureStatus::Blocked => 4,
        }
    }

    pub fn worst(self, other: Self) -> Self {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertOptions {
    #[serde(default)]
    pub strict_supply_chain_pins: bool,
    #[serde(default = "default_true")]
    pub annotate_yaml: bool,
    #[serde(default)]
    pub default_runner: Option<String>,
    #[serde(default)]
    pub default_image: Option<String>,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            strict_supply_chain_pins: false,
            annotate_yaml: true,
            default_runner: None,
            default_image: None,
        }
    }
}

impl ConvertOptions {
    pub fn resolved_runner(&self) -> &str {
        self.default_runner
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("ubuntu-latest")
    }

    pub fn resolved_image(&self) -> &str {
        self.default_image
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("ubuntu:24.04")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertRequest {
    pub source_platform: String,
    pub target_platform: String,
    pub input_yaml: String,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub options: ConvertOptions,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConversionSummary {
    pub jobs_total: usize,
    pub steps_total: usize,
    pub secrets_referenced: usize,
    pub secret_literals_redacted: usize,
    pub exact_count: usize,
    pub equivalent_count: usize,
    pub partial_count: usize,
    pub unsupported_count: usize,
    pub blocked_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub severity: Severity,
    pub status: FeatureStatus,
    pub feature: String,
    pub source_line: Option<usize>,
    pub source_path: String,
    pub message_en: String,
    pub message_de: String,
    pub manual_step_en: String,
    pub manual_step_de: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeatureMatrixEntry {
    pub feature: String,
    pub status: FeatureStatus,
    pub detail_en: String,
    pub detail_de: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleManifest {
    pub schema_version: String,
    pub source_platform: String,
    pub target_platform: String,
    pub target_filename: String,
    pub readiness: Readiness,
    pub secrets_referenced: usize,
    pub secret_literals_redacted: usize,
    pub local_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DagJobNode {
    pub id: String,
    pub name: String,
    pub stage: Option<String>,
    pub depends_on: Vec<String>,
    pub steps_count: usize,
    pub has_approval_gate: bool,
    pub environment: Option<String>,
    pub has_matrix: bool,
    pub secrets_count: usize,
    pub services_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DagWave {
    pub wave_index: usize, // 1-based
    pub jobs: Vec<DagJobNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct DagPreview {
    pub total_waves: usize,
    pub total_edges: usize,
    pub critical_path_len: usize,
    pub has_cycle: bool,
    pub waves: Vec<DagWave>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectPlatformResponse {
    pub detected: bool,
    pub platform: Option<String>,
    pub confidence: String, // "high" | "medium" | "none"
    pub reason_en: String,
    pub reason_de: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SupplyChainRef {
    pub kind: String,
    pub reference: String,
    pub pin_status: String,
    pub risk: String,
    pub location: String,
    pub recommendation_en: String,
    pub recommendation_de: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretChecklistItem {
    pub name: String,
    pub used_in_jobs: Vec<String>,
    pub was_redacted_literal: bool,
    pub target_cli_command: String,
    pub setup_hint_en: String,
    pub setup_hint_de: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
pub struct SecretChecklist {
    pub total_secrets: usize,
    pub rotation_required_count: usize,
    pub items: Vec<SecretChecklistItem>,
    pub env_example: String,
    pub setup_script: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvertResponse {
    pub ok: bool,
    pub error: Option<String>,
    pub ir_schema_version: String,
    pub engine_version: String,
    pub source_platform: String,
    pub target_platform: String,
    pub target_filename: String,
    pub readiness: Readiness,
    pub output_yaml: String,
    pub sanitized_source_yaml: String,
    pub summary: ConversionSummary,
    pub dag_preview: DagPreview,
    pub diagnostics: Vec<Diagnostic>,
    pub feature_matrix: Vec<FeatureMatrixEntry>,
    pub supply_chain_refs: Vec<SupplyChainRef>,
    pub secret_checklist: SecretChecklist,
    pub report_markdown_en: String,
    pub report_markdown_de: String,
    pub rollback_guide_en: String,
    pub rollback_guide_de: String,
    pub manifest: BundleManifest,
}

impl ConvertResponse {
    pub fn error_response(
        source_platform: &str,
        target_platform: &str,
        target_filename: &str,
        error_msg: String,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        let blocked_count = diagnostics
            .iter()
            .filter(|d| d.status == FeatureStatus::Blocked || d.severity == Severity::Blocker)
            .count()
            .max(1);
        let summary = ConversionSummary {
            blocked_count,
            ..Default::default()
        };
        let report_en = format!(
            "# Pipeline Conversion Blocked\n\nConversion from `{}` to `{}` could not complete.\n\n- Error: {}\n",
            source_platform, target_platform, error_msg
        );
        let report_de = format!(
            "# Pipeline-Konvertierung blockiert\n\nDie Konvertierung von `{}` nach `{}` konnte nicht abgeschlossen werden.\n\n- Fehler: {}\n",
            source_platform, target_platform, error_msg
        );
        let rollback_en = "No target pipeline file was emitted. Keep your existing source CI configuration unchanged.".to_string();
        let rollback_de = "Es wurde keine Ziel-Pipeline-Datei erzeugt. Behalten Sie Ihre bestehende Quell-CI-Konfiguration unverändert bei.".to_string();
        Self {
            ok: false,
            error: Some(error_msg),
            ir_schema_version: IR_SCHEMA_VERSION.to_string(),
            engine_version: ENGINE_VERSION.to_string(),
            source_platform: source_platform.to_string(),
            target_platform: target_platform.to_string(),
            target_filename: target_filename.to_string(),
            readiness: Readiness::Blocked,
            output_yaml: String::new(),
            sanitized_source_yaml: String::new(),
            summary,
            dag_preview: DagPreview::default(),
            diagnostics,
            feature_matrix: Vec::new(),
            supply_chain_refs: Vec::new(),
            secret_checklist: SecretChecklist::default(),
            report_markdown_en: report_en,
            report_markdown_de: report_de,
            rollback_guide_en: rollback_en,
            rollback_guide_de: rollback_de,
            manifest: BundleManifest {
                schema_version: MANIFEST_SCHEMA_VERSION.to_string(),
                source_platform: source_platform.to_string(),
                target_platform: target_platform.to_string(),
                target_filename: target_filename.to_string(),
                readiness: Readiness::Blocked,
                secrets_referenced: 0,
                secret_literals_redacted: 0,
                local_only: true,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformInfo {
    pub id: String,
    pub name: String,
    pub default_filename: String,
    pub status: String,
    pub native_linter: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineMetadata {
    pub engine_version: String,
    pub ir_schema_version: String,
    pub platforms: Vec<PlatformInfo>,
    pub directions_count: usize,
}

pub fn engine_metadata() -> EngineMetadata {
    let platforms = Platform::ALL
        .iter()
        .map(|p| PlatformInfo {
            id: p.id().to_string(),
            name: p.display_name().to_string(),
            default_filename: p.default_filename().to_string(),
            status: match p {
                Platform::JenkinsDeclarative | Platform::GiteaActions | Platform::DroneCi => {
                    "phase2".to_string()
                }
                Platform::AzurePipelines
                | Platform::BitbucketPipelines
                | Platform::CircleCi
                | Platform::Tekton
                | Platform::ArgoWorkflows => "phase3".to_string(),
                _ => "mvp".to_string(),
            },
            native_linter: p.native_linter().to_string(),
        })
        .collect();
    EngineMetadata {
        engine_version: ENGINE_VERSION.to_string(),
        ir_schema_version: IR_SCHEMA_VERSION.to_string(),
        platforms,
        directions_count: supported_directions().len(),
    }
}
