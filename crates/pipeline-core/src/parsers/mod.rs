pub mod argo;
pub mod azure;
pub mod bitbucket;
pub mod circleci;
pub mod drone;
pub mod gha_forgejo;
pub mod gitlab;
pub mod jenkins;
pub mod tekton;
pub mod woodpecker;

use crate::ir::PipelineIr;
use crate::model::{Diagnostic, Platform};
use crate::yaml_safe::ParsedYaml;

pub struct ParseOutput {
    pub ir: PipelineIr,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn parse_pipeline(platform: Platform, parsed: &ParsedYaml) -> Result<ParseOutput, String> {
    match platform {
        Platform::GithubActions | Platform::ForgejoActions | Platform::GiteaActions => {
            gha_forgejo::parse(platform, parsed)
        }
        Platform::GitlabCi => gitlab::parse(parsed),
        Platform::WoodpeckerCi => woodpecker::parse(parsed),
        Platform::DroneCi => drone::parse(parsed),
        Platform::JenkinsDeclarative => Err(
            "JenkinsDeclarative must be parsed via parsers::jenkins::parse on raw Jenkinsfile text"
                .to_string(),
        ),
        Platform::AzurePipelines => azure::parse(parsed),
        Platform::BitbucketPipelines => bitbucket::parse(parsed),
        Platform::CircleCi => circleci::parse(parsed),
        Platform::Tekton => tekton::parse(parsed),
        Platform::ArgoWorkflows => argo::parse(parsed),
    }
}
