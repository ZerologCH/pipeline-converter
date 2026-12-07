use regex::Regex;
use std::sync::OnceLock;

use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};

#[derive(Debug, Clone)]
pub struct ExprTranslation {
    pub value: String,
    pub partial: bool,
    pub reason: Option<String>,
}

struct ExprRegexes {
    gha_expr: Regex,
    gha_secret: Regex,
    gha_env: Regex,
    gha_matrix: Regex,
    gitlab_var: Regex,
    azure_macro: Regex,
}

fn regexes() -> &'static ExprRegexes {
    static RE: OnceLock<ExprRegexes> = OnceLock::new();
    RE.get_or_init(|| ExprRegexes {
        gha_expr: Regex::new(r"\$\{\{\s*([^}]+?)\s*\}\}").unwrap(),
        gha_secret: Regex::new(r"^secrets\.([A-Za-z_][A-Za-z0-9_]*)$").unwrap(),
        gha_env: Regex::new(r"^env\.([A-Za-z_][A-Za-z0-9_]*)$").unwrap(),
        gha_matrix: Regex::new(r"^matrix\.([A-Za-z_][A-Za-z0-9_-]*)$").unwrap(),
        gitlab_var: Regex::new(r"\$\{?([A-Z][A-Z0-9_]*)\}?").unwrap(),
        azure_macro: Regex::new(r"\$\(([A-Za-z_][A-Za-z0-9_]*)\)").unwrap(),
    })
}

fn normalize_actions_context(input: &str) -> String {
    let mut out = input.to_string();
    for (src, dst) in [
        ("gitea.sha", "github.sha"),
        ("gitea.ref_name", "github.ref_name"),
        ("gitea.ref_type", "github.ref_type"),
        ("gitea.ref", "github.ref"),
        ("gitea.repository", "github.repository"),
        ("gitea.actor", "github.actor"),
        ("gitea.event_name", "github.event_name"),
        ("gitea.event", "github.event"),
        ("gitea.run_id", "github.run_id"),
        ("gitea.run_number", "github.run_number"),
        ("gitea.workspace", "github.workspace"),
        ("gitea.token", "github.token"),
        ("forgejo.sha", "github.sha"),
        ("forgejo.ref_name", "github.ref_name"),
        ("forgejo.ref_type", "github.ref_type"),
        ("forgejo.ref", "github.ref"),
        ("forgejo.repository", "github.repository"),
        ("forgejo.actor", "github.actor"),
        ("forgejo.event_name", "github.event_name"),
        ("forgejo.event", "github.event"),
        ("forgejo.run_id", "github.run_id"),
        ("forgejo.run_number", "github.run_number"),
        ("forgejo.workspace", "github.workspace"),
        ("forgejo.token", "github.token"),
    ] {
        if out.contains(src) {
            out = out.replace(src, dst);
        }
    }
    out
}

/// Translate inline variable/expression tokens inside command strings or scalar values.
pub fn translate_inline_expressions(
    input: &str,
    source: Platform,
    target: Platform,
) -> ExprTranslation {
    if source.supports_actions_syntax() && target.supports_actions_syntax() {
        return ExprTranslation {
            value: normalize_actions_context(input),
            partial: false,
            reason: None,
        };
    }

    let re = regexes();
    let mut partial = false;
    let mut reason: Option<String> = None;

    if source.supports_actions_syntax() && !target.supports_actions_syntax() {
        // GitHub/Forgejo/Gitea Actions -> GitLab CI, Woodpecker CI, Drone CI, or Jenkins
        let mut out = input.to_string();
        for cap in re.gha_expr.captures_iter(input) {
            let full = cap.get(0).unwrap().as_str();
            let inner = cap.get(1).unwrap().as_str().trim();
            let mapped = map_gha_token_to_shell(inner, target);
            match mapped {
                Some(replacement) => {
                    out = out.replace(full, &replacement);
                }
                None => {
                    partial = true;
                    reason = Some(format!(
                        "Complex Actions expression '{}' requires manual review",
                        inner
                    ));
                    out = out.replace(full, "UNTRANSLATED_EXPRESSION");
                }
            }
        }
        return ExprTranslation {
            value: out,
            partial,
            reason,
        };
    }

    if !source.supports_actions_syntax() && target.supports_actions_syntax() {
        // GitLab CI, Woodpecker CI, Drone CI, or Jenkins -> GitHub/Forgejo/Gitea Actions
        let mut out = input.to_string();
        let mappings: &[(&str, &str)] = match source {
            Platform::GitlabCi => &[
                ("${CI_COMMIT_SHA}", "${{ github.sha }}"),
                ("$CI_COMMIT_SHA", "${{ github.sha }}"),
                ("${CI_COMMIT_SHORT_SHA}", "${{ github.sha }}"),
                ("$CI_COMMIT_SHORT_SHA", "${{ github.sha }}"),
                ("${CI_COMMIT_REF_SLUG}", "${{ github.ref_name }}"),
                ("$CI_COMMIT_REF_SLUG", "${{ github.ref_name }}"),
                ("${CI_COMMIT_REF_NAME}", "${{ github.ref_name }}"),
                ("$CI_COMMIT_REF_NAME", "${{ github.ref_name }}"),
                ("${CI_COMMIT_BRANCH}", "${{ github.ref_name }}"),
                ("$CI_COMMIT_BRANCH", "${{ github.ref_name }}"),
                ("${CI_COMMIT_TAG}", "${{ github.ref_name }}"),
                ("$CI_COMMIT_TAG", "${{ github.ref_name }}"),
                ("${CI_PROJECT_PATH}", "${{ github.repository }}"),
                ("$CI_PROJECT_PATH", "${{ github.repository }}"),
                ("${GITLAB_USER_LOGIN}", "${{ github.actor }}"),
                ("$GITLAB_USER_LOGIN", "${{ github.actor }}"),
                ("${CI_PIPELINE_ID}", "${{ github.run_id }}"),
                ("$CI_PIPELINE_ID", "${{ github.run_id }}"),
                ("${CI_PIPELINE_IID}", "${{ github.run_number }}"),
                ("$CI_PIPELINE_IID", "${{ github.run_number }}"),
                ("${CI_PROJECT_DIR}", "${{ github.workspace }}"),
                ("$CI_PROJECT_DIR", "${{ github.workspace }}"),
            ],
            Platform::WoodpeckerCi => &[
                ("${CI_COMMIT_SHA}", "${{ github.sha }}"),
                ("$CI_COMMIT_SHA", "${{ github.sha }}"),
                ("${CI_COMMIT_BRANCH}", "${{ github.ref_name }}"),
                ("$CI_COMMIT_BRANCH", "${{ github.ref_name }}"),
                ("${CI_COMMIT_TAG}", "${{ github.ref_name }}"),
                ("$CI_COMMIT_TAG", "${{ github.ref_name }}"),
                ("${CI_COMMIT_REF}", "${{ github.ref }}"),
                ("$CI_COMMIT_REF", "${{ github.ref }}"),
                ("${CI_REPO}", "${{ github.repository }}"),
                ("$CI_REPO", "${{ github.repository }}"),
                ("${CI_COMMIT_AUTHOR}", "${{ github.actor }}"),
                ("$CI_COMMIT_AUTHOR", "${{ github.actor }}"),
                ("${CI_PIPELINE_NUMBER}", "${{ github.run_number }}"),
                ("$CI_PIPELINE_NUMBER", "${{ github.run_number }}"),
                ("${CI_WORKSPACE}", "${{ github.workspace }}"),
                ("$CI_WORKSPACE", "${{ github.workspace }}"),
            ],
            Platform::DroneCi => &[
                ("${DRONE_COMMIT_SHA}", "${{ github.sha }}"),
                ("$DRONE_COMMIT_SHA", "${{ github.sha }}"),
                ("${DRONE_COMMIT_BRANCH}", "${{ github.ref_name }}"),
                ("$DRONE_COMMIT_BRANCH", "${{ github.ref_name }}"),
                ("${DRONE_BRANCH}", "${{ github.ref_name }}"),
                ("$DRONE_BRANCH", "${{ github.ref_name }}"),
                ("${DRONE_TAG}", "${{ github.ref_name }}"),
                ("$DRONE_TAG", "${{ github.ref_name }}"),
                ("${DRONE_COMMIT_REF}", "${{ github.ref }}"),
                ("$DRONE_COMMIT_REF", "${{ github.ref }}"),
                ("${DRONE_REPO}", "${{ github.repository }}"),
                ("$DRONE_REPO", "${{ github.repository }}"),
                ("${DRONE_COMMIT_AUTHOR}", "${{ github.actor }}"),
                ("$DRONE_COMMIT_AUTHOR", "${{ github.actor }}"),
                ("${DRONE_BUILD_NUMBER}", "${{ github.run_number }}"),
                ("$DRONE_BUILD_NUMBER", "${{ github.run_number }}"),
                ("${DRONE_WORKSPACE}", "${{ github.workspace }}"),
                ("$DRONE_WORKSPACE", "${{ github.workspace }}"),
            ],
            Platform::JenkinsDeclarative => &[
                ("${GIT_COMMIT}", "${{ github.sha }}"),
                ("$GIT_COMMIT", "${{ github.sha }}"),
                ("${BRANCH_NAME}", "${{ github.ref_name }}"),
                ("$BRANCH_NAME", "${{ github.ref_name }}"),
                ("${JOB_NAME}", "${{ github.repository }}"),
                ("$JOB_NAME", "${{ github.repository }}"),
                ("${BUILD_NUMBER}", "${{ github.run_number }}"),
                ("$BUILD_NUMBER", "${{ github.run_number }}"),
                ("${WORKSPACE}", "${{ github.workspace }}"),
                ("$WORKSPACE", "${{ github.workspace }}"),
            ],
            Platform::AzurePipelines => &[
                ("$(Build.SourceVersion)", "${{ github.sha }}"),
                ("$(Build.SourceBranchName)", "${{ github.ref_name }}"),
                ("$(Build.SourceBranch)", "${{ github.ref }}"),
                ("$(Build.Repository.Name)", "${{ github.repository }}"),
                ("$(System.PullRequest.SourceBranch)", "${{ github.head_ref }}"),
                ("$(Agent.OS)", "${{ runner.os }}"),
                ("$(Build.BuildId)", "${{ github.run_id }}"),
                ("$(Build.BuildNumber)", "${{ github.run_number }}"),
                ("$(Build.SourcesDirectory)", "${{ github.workspace }}"),
                ("$(System.DefaultWorkingDirectory)", "${{ github.workspace }}"),
                ("${BUILD_SOURCEVERSION}", "${{ github.sha }}"),
                ("$BUILD_SOURCEVERSION", "${{ github.sha }}"),
                ("${BUILD_SOURCEBRANCHNAME}", "${{ github.ref_name }}"),
                ("$BUILD_SOURCEBRANCHNAME", "${{ github.ref_name }}"),
                ("${BUILD_SOURCEBRANCH}", "${{ github.ref }}"),
                ("$BUILD_SOURCEBRANCH", "${{ github.ref }}"),
                ("${BUILD_REPOSITORY_NAME}", "${{ github.repository }}"),
                ("$BUILD_REPOSITORY_NAME", "${{ github.repository }}"),
                ("${AGENT_OS}", "${{ runner.os }}"),
                ("$AGENT_OS", "${{ runner.os }}"),
            ],
            Platform::BitbucketPipelines => &[
                ("${BITBUCKET_COMMIT}", "${{ github.sha }}"),
                ("$BITBUCKET_COMMIT", "${{ github.sha }}"),
                ("${BITBUCKET_BRANCH}", "${{ github.ref_name }}"),
                ("$BITBUCKET_BRANCH", "${{ github.ref_name }}"),
                ("${BITBUCKET_TAG}", "${{ github.ref_name }}"),
                ("$BITBUCKET_TAG", "${{ github.ref_name }}"),
                ("${BITBUCKET_REPO_SLUG}", "${{ github.repository }}"),
                ("$BITBUCKET_REPO_SLUG", "${{ github.repository }}"),
                ("${BITBUCKET_PR_ID}", "${{ github.event.pull_request.number }}"),
                ("$BITBUCKET_PR_ID", "${{ github.event.pull_request.number }}"),
                ("${BITBUCKET_BUILD_NUMBER}", "${{ github.run_number }}"),
                ("$BITBUCKET_BUILD_NUMBER", "${{ github.run_number }}"),
                ("${BITBUCKET_CLONE_DIR}", "${{ github.workspace }}"),
                ("$BITBUCKET_CLONE_DIR", "${{ github.workspace }}"),
            ],
            Platform::CircleCi => &[
                ("${CIRCLE_SHA1}", "${{ github.sha }}"),
                ("$CIRCLE_SHA1", "${{ github.sha }}"),
                ("${CIRCLE_BRANCH}", "${{ github.ref_name }}"),
                ("$CIRCLE_BRANCH", "${{ github.ref_name }}"),
                ("${CIRCLE_TAG}", "${{ github.ref_name }}"),
                ("$CIRCLE_TAG", "${{ github.ref_name }}"),
                ("${CIRCLE_PROJECT_REPONAME}", "${{ github.repository }}"),
                ("$CIRCLE_PROJECT_REPONAME", "${{ github.repository }}"),
                ("${CIRCLE_PR_NUMBER}", "${{ github.event.pull_request.number }}"),
                ("$CIRCLE_PR_NUMBER", "${{ github.event.pull_request.number }}"),
                ("${CIRCLE_BUILD_NUM}", "${{ github.run_number }}"),
                ("$CIRCLE_BUILD_NUM", "${{ github.run_number }}"),
                ("${CIRCLE_WORKING_DIRECTORY}", "${{ github.workspace }}"),
                ("$CIRCLE_WORKING_DIRECTORY", "${{ github.workspace }}"),
            ],
            Platform::Tekton => &[
                ("$(params.git-revision)", "${{ github.sha }}"),
                ("$(params.git-branch)", "${{ github.ref_name }}"),
                ("$(context.pipelineRun.name)", "${{ github.run_number }}"),
                ("$(workspaces.source.path)", "${{ github.workspace }}"),
            ],
            Platform::ArgoWorkflows => &[
                ("{{workflow.parameters.revision}}", "${{ github.sha }}"),
                ("{{workflow.parameters.branch}}", "${{ github.ref_name }}"),
                ("{{workflow.name}}", "${{ github.run_number }}"),
            ],
            _ => &[],
        };
        for (src_var, dst_expr) in mappings {
            if out.contains(src_var) {
                out = out.replace(src_var, dst_expr);
            }
        }
        if source == Platform::AzurePipelines {
            out = re.azure_macro.replace_all(&out, "${$1}").to_string();
        }
        return ExprTranslation {
            value: out,
            partial: false,
            reason: None,
        };
    }

    // Non-Actions <-> Non-Actions (GitLab CI, Woodpecker CI, Drone CI, Jenkins Declarative)
    let mut out = input.to_string();
    let pairs: &[(&str, &str)] = match (source, target) {
        (Platform::GitlabCi, Platform::WoodpeckerCi) => &[
            ("${CI_COMMIT_REF_SLUG}", "${CI_COMMIT_BRANCH}"),
            ("$CI_COMMIT_REF_SLUG", "${CI_COMMIT_BRANCH}"),
            ("${CI_COMMIT_REF_NAME}", "${CI_COMMIT_BRANCH}"),
            ("$CI_COMMIT_REF_NAME", "${CI_COMMIT_BRANCH}"),
            ("${CI_PROJECT_PATH}", "${CI_REPO}"),
            ("$CI_PROJECT_PATH", "${CI_REPO}"),
            ("${GITLAB_USER_LOGIN}", "${CI_COMMIT_AUTHOR}"),
            ("$GITLAB_USER_LOGIN", "${CI_COMMIT_AUTHOR}"),
            ("${CI_PIPELINE_IID}", "${CI_PIPELINE_NUMBER}"),
            ("$CI_PIPELINE_IID", "${CI_PIPELINE_NUMBER}"),
            ("${CI_PROJECT_DIR}", "${CI_WORKSPACE}"),
            ("$CI_PROJECT_DIR", "${CI_WORKSPACE}"),
        ],
        (Platform::GitlabCi, Platform::DroneCi) => &[
            ("${CI_COMMIT_SHA}", "${DRONE_COMMIT_SHA}"),
            ("$CI_COMMIT_SHA", "${DRONE_COMMIT_SHA}"),
            ("${CI_COMMIT_SHORT_SHA}", "${DRONE_COMMIT_SHA}"),
            ("$CI_COMMIT_SHORT_SHA", "${DRONE_COMMIT_SHA}"),
            ("${CI_COMMIT_REF_SLUG}", "${DRONE_COMMIT_BRANCH}"),
            ("$CI_COMMIT_REF_SLUG", "${DRONE_COMMIT_BRANCH}"),
            ("${CI_COMMIT_REF_NAME}", "${DRONE_COMMIT_BRANCH}"),
            ("$CI_COMMIT_REF_NAME", "${DRONE_COMMIT_BRANCH}"),
            ("${CI_COMMIT_BRANCH}", "${DRONE_COMMIT_BRANCH}"),
            ("$CI_COMMIT_BRANCH", "${DRONE_COMMIT_BRANCH}"),
            ("${CI_COMMIT_TAG}", "${DRONE_TAG}"),
            ("$CI_COMMIT_TAG", "${DRONE_TAG}"),
            ("${CI_PROJECT_PATH}", "${DRONE_REPO}"),
            ("$CI_PROJECT_PATH", "${DRONE_REPO}"),
            ("${GITLAB_USER_LOGIN}", "${DRONE_COMMIT_AUTHOR}"),
            ("$GITLAB_USER_LOGIN", "${DRONE_COMMIT_AUTHOR}"),
            ("${CI_PIPELINE_IID}", "${DRONE_BUILD_NUMBER}"),
            ("$CI_PIPELINE_IID", "${DRONE_BUILD_NUMBER}"),
            ("${CI_PROJECT_DIR}", "${DRONE_WORKSPACE}"),
            ("$CI_PROJECT_DIR", "${DRONE_WORKSPACE}"),
        ],
        (Platform::WoodpeckerCi, Platform::GitlabCi) => &[
            ("${CI_REPO}", "$CI_PROJECT_PATH"),
            ("$CI_REPO", "$CI_PROJECT_PATH"),
            ("${CI_COMMIT_AUTHOR}", "$GITLAB_USER_LOGIN"),
            ("$CI_COMMIT_AUTHOR", "$GITLAB_USER_LOGIN"),
            ("${CI_PIPELINE_NUMBER}", "$CI_PIPELINE_IID"),
            ("$CI_PIPELINE_NUMBER", "$CI_PIPELINE_IID"),
            ("${CI_WORKSPACE}", "$CI_PROJECT_DIR"),
            ("$CI_WORKSPACE", "$CI_PROJECT_DIR"),
            ("${CI_COMMIT_REF}", "$CI_COMMIT_REF_NAME"),
            ("$CI_COMMIT_REF", "$CI_COMMIT_REF_NAME"),
        ],
        (Platform::WoodpeckerCi, Platform::DroneCi) => &[
            ("${CI_COMMIT_SHA}", "${DRONE_COMMIT_SHA}"),
            ("$CI_COMMIT_SHA", "${DRONE_COMMIT_SHA}"),
            ("${CI_COMMIT_BRANCH}", "${DRONE_COMMIT_BRANCH}"),
            ("$CI_COMMIT_BRANCH", "${DRONE_COMMIT_BRANCH}"),
            ("${CI_COMMIT_TAG}", "${DRONE_TAG}"),
            ("$CI_COMMIT_TAG", "${DRONE_TAG}"),
            ("${CI_COMMIT_REF}", "${DRONE_COMMIT_REF}"),
            ("$CI_COMMIT_REF", "${DRONE_COMMIT_REF}"),
            ("${CI_REPO}", "${DRONE_REPO}"),
            ("$CI_REPO", "${DRONE_REPO}"),
            ("${CI_COMMIT_AUTHOR}", "${DRONE_COMMIT_AUTHOR}"),
            ("$CI_COMMIT_AUTHOR", "${DRONE_COMMIT_AUTHOR}"),
            ("${CI_PIPELINE_NUMBER}", "${DRONE_BUILD_NUMBER}"),
            ("$CI_PIPELINE_NUMBER", "${DRONE_BUILD_NUMBER}"),
            ("${CI_WORKSPACE}", "${DRONE_WORKSPACE}"),
            ("$CI_WORKSPACE", "${DRONE_WORKSPACE}"),
        ],
        (Platform::DroneCi, Platform::GitlabCi) => &[
            ("${DRONE_COMMIT_SHA}", "$CI_COMMIT_SHA"),
            ("$DRONE_COMMIT_SHA", "$CI_COMMIT_SHA"),
            ("${DRONE_COMMIT_BRANCH}", "$CI_COMMIT_BRANCH"),
            ("$DRONE_COMMIT_BRANCH", "$CI_COMMIT_BRANCH"),
            ("${DRONE_BRANCH}", "$CI_COMMIT_BRANCH"),
            ("$DRONE_BRANCH", "$CI_COMMIT_BRANCH"),
            ("${DRONE_TAG}", "$CI_COMMIT_TAG"),
            ("$DRONE_TAG", "$CI_COMMIT_TAG"),
            ("${DRONE_COMMIT_REF}", "$CI_COMMIT_REF_NAME"),
            ("$DRONE_COMMIT_REF", "$CI_COMMIT_REF_NAME"),
            ("${DRONE_REPO}", "$CI_PROJECT_PATH"),
            ("$DRONE_REPO", "$CI_PROJECT_PATH"),
            ("${DRONE_COMMIT_AUTHOR}", "$GITLAB_USER_LOGIN"),
            ("$DRONE_COMMIT_AUTHOR", "$GITLAB_USER_LOGIN"),
            ("${DRONE_BUILD_NUMBER}", "$CI_PIPELINE_IID"),
            ("$DRONE_BUILD_NUMBER", "$CI_PIPELINE_IID"),
            ("${DRONE_WORKSPACE}", "$CI_PROJECT_DIR"),
            ("$DRONE_WORKSPACE", "$CI_PROJECT_DIR"),
        ],
        (Platform::DroneCi, Platform::WoodpeckerCi) => &[
            ("${DRONE_COMMIT_SHA}", "${CI_COMMIT_SHA}"),
            ("$DRONE_COMMIT_SHA", "${CI_COMMIT_SHA}"),
            ("${DRONE_COMMIT_BRANCH}", "${CI_COMMIT_BRANCH}"),
            ("$DRONE_COMMIT_BRANCH", "${CI_COMMIT_BRANCH}"),
            ("${DRONE_BRANCH}", "${CI_COMMIT_BRANCH}"),
            ("$DRONE_BRANCH", "${CI_COMMIT_BRANCH}"),
            ("${DRONE_TAG}", "${CI_COMMIT_TAG}"),
            ("$DRONE_TAG", "${CI_COMMIT_TAG}"),
            ("${DRONE_COMMIT_REF}", "${CI_COMMIT_REF}"),
            ("$DRONE_COMMIT_REF", "${CI_COMMIT_REF}"),
            ("${DRONE_REPO}", "${CI_REPO}"),
            ("$DRONE_REPO", "${CI_REPO}"),
            ("${DRONE_COMMIT_AUTHOR}", "${CI_COMMIT_AUTHOR}"),
            ("$DRONE_COMMIT_AUTHOR", "${CI_COMMIT_AUTHOR}"),
            ("${DRONE_BUILD_NUMBER}", "${CI_PIPELINE_NUMBER}"),
            ("$DRONE_BUILD_NUMBER", "${CI_PIPELINE_NUMBER}"),
            ("${DRONE_WORKSPACE}", "${CI_WORKSPACE}"),
            ("$DRONE_WORKSPACE", "${CI_WORKSPACE}"),
        ],
        (Platform::DroneCi, Platform::JenkinsDeclarative) => &[
            ("${DRONE_COMMIT_SHA}", "${GIT_COMMIT}"),
            ("$DRONE_COMMIT_SHA", "$GIT_COMMIT"),
            ("${DRONE_COMMIT_BRANCH}", "${BRANCH_NAME}"),
            ("$DRONE_COMMIT_BRANCH", "$BRANCH_NAME"),
            ("${DRONE_BRANCH}", "${BRANCH_NAME}"),
            ("$DRONE_BRANCH", "$BRANCH_NAME"),
            ("${DRONE_TAG}", "${TAG_NAME}"),
            ("$DRONE_TAG", "$TAG_NAME"),
            ("${DRONE_REPO}", "${JOB_NAME}"),
            ("$DRONE_REPO", "$JOB_NAME"),
            ("${DRONE_WORKSPACE}", "${WORKSPACE}"),
            ("$DRONE_WORKSPACE", "$WORKSPACE"),
            ("${DRONE_BUILD_NUMBER}", "${BUILD_NUMBER}"),
            ("$DRONE_BUILD_NUMBER", "$BUILD_NUMBER"),
        ],
        (Platform::GitlabCi, Platform::JenkinsDeclarative) => &[
            ("${CI_COMMIT_SHA}", "${GIT_COMMIT}"),
            ("$CI_COMMIT_SHA", "$GIT_COMMIT"),
            ("${CI_COMMIT_BRANCH}", "${BRANCH_NAME}"),
            ("$CI_COMMIT_BRANCH", "$BRANCH_NAME"),
            ("${CI_COMMIT_REF_NAME}", "${BRANCH_NAME}"),
            ("$CI_COMMIT_REF_NAME", "$BRANCH_NAME"),
            ("${CI_PROJECT_DIR}", "${WORKSPACE}"),
            ("$CI_PROJECT_DIR", "$WORKSPACE"),
            ("${CI_PIPELINE_IID}", "${BUILD_NUMBER}"),
            ("$CI_PIPELINE_IID", "$BUILD_NUMBER"),
        ],
        (Platform::WoodpeckerCi, Platform::JenkinsDeclarative) => &[
            ("${CI_COMMIT_SHA}", "${GIT_COMMIT}"),
            ("$CI_COMMIT_SHA", "$GIT_COMMIT"),
            ("${CI_COMMIT_BRANCH}", "${BRANCH_NAME}"),
            ("$CI_COMMIT_BRANCH", "$BRANCH_NAME"),
            ("${CI_WORKSPACE}", "${WORKSPACE}"),
            ("$CI_WORKSPACE", "$WORKSPACE"),
            ("${CI_PIPELINE_NUMBER}", "${BUILD_NUMBER}"),
            ("$CI_PIPELINE_NUMBER", "$BUILD_NUMBER"),
        ],
        (Platform::JenkinsDeclarative, Platform::GitlabCi) => &[
            ("${GIT_COMMIT}", "$CI_COMMIT_SHA"),
            ("$GIT_COMMIT", "$CI_COMMIT_SHA"),
            ("${BRANCH_NAME}", "$CI_COMMIT_REF_NAME"),
            ("$BRANCH_NAME", "$CI_COMMIT_REF_NAME"),
            ("${WORKSPACE}", "$CI_PROJECT_DIR"),
            ("$WORKSPACE", "$CI_PROJECT_DIR"),
            ("${BUILD_NUMBER}", "$CI_PIPELINE_IID"),
            ("$BUILD_NUMBER", "$CI_PIPELINE_IID"),
        ],
        (Platform::JenkinsDeclarative, Platform::WoodpeckerCi) => &[
            ("${GIT_COMMIT}", "${CI_COMMIT_SHA}"),
            ("$GIT_COMMIT", "${CI_COMMIT_SHA}"),
            ("${BRANCH_NAME}", "${CI_COMMIT_BRANCH}"),
            ("$BRANCH_NAME", "${CI_COMMIT_BRANCH}"),
            ("${WORKSPACE}", "${CI_WORKSPACE}"),
            ("$WORKSPACE", "${CI_WORKSPACE}"),
            ("${BUILD_NUMBER}", "${CI_PIPELINE_NUMBER}"),
            ("$BUILD_NUMBER", "${CI_PIPELINE_NUMBER}"),
        ],
        (Platform::JenkinsDeclarative, Platform::DroneCi) => &[
            ("${GIT_COMMIT}", "${DRONE_COMMIT_SHA}"),
            ("$GIT_COMMIT", "${DRONE_COMMIT_SHA}"),
            ("${BRANCH_NAME}", "${DRONE_COMMIT_BRANCH}"),
            ("$BRANCH_NAME", "${DRONE_COMMIT_BRANCH}"),
            ("${WORKSPACE}", "${DRONE_WORKSPACE}"),
            ("$WORKSPACE", "${DRONE_WORKSPACE}"),
            ("${BUILD_NUMBER}", "${DRONE_BUILD_NUMBER}"),
            ("$BUILD_NUMBER", "${DRONE_BUILD_NUMBER}"),
        ],
        _ => &[],
    };
    for (src_var, dst_var) in pairs {
        if out.contains(src_var) {
            out = out.replace(src_var, dst_var);
        }
    }

    // Canonical variable translation when either side is Azure, Bitbucket, CircleCI, Tekton, or Argo Workflows
    if matches!(
        source,
        Platform::AzurePipelines
            | Platform::BitbucketPipelines
            | Platform::CircleCi
            | Platform::Tekton
            | Platform::ArgoWorkflows
    ) || matches!(
        target,
        Platform::AzurePipelines
            | Platform::BitbucketPipelines
            | Platform::CircleCi
            | Platform::Tekton
            | Platform::ArgoWorkflows
    ) {
        out = translate_via_canonical_vars(&out, source, target);
    }

    // Check if unmapped GitLab-specific $CI_MERGE_REQUEST_* vars remain when going to Woodpecker or Drone
    if source == Platform::GitlabCi && matches!(target, Platform::WoodpeckerCi | Platform::DroneCi)
    {
        for cap in re.gitlab_var.captures_iter(&out) {
            let v = cap.get(1).unwrap().as_str();
            if v.starts_with("CI_MERGE_REQUEST_") || v.starts_with("CI_REGISTRY_") {
                partial = true;
                reason = Some(format!(
                    "GitLab-specific CI variable '{}' has no direct built-in equivalent in {}",
                    v,
                    target.display_name()
                ));
                break;
            }
        }
    }

    ExprTranslation {
        value: out,
        partial,
        reason,
    }
}

/// Two-step canonical variable translation supporting Azure DevOps Pipelines and Bitbucket Pipelines
/// against all non-Actions CI platforms without an NxN table explosion.
fn translate_via_canonical_vars(input: &str, source: Platform, target: Platform) -> String {
    const TOK_SHA: &str = "__PL_VAR_SHA__";
    const TOK_BRANCH: &str = "__PL_VAR_BRANCH__";
    const TOK_REF: &str = "__PL_VAR_REF__";
    const TOK_REPO: &str = "__PL_VAR_REPO__";
    const TOK_PR_BRANCH: &str = "__PL_VAR_PR_BRANCH__";
    const TOK_PR_ID: &str = "__PL_VAR_PR_ID__";
    const TOK_TAG: &str = "__PL_VAR_TAG__";
    const TOK_OS: &str = "__PL_VAR_OS__";
    const TOK_RUN_NUM: &str = "__PL_VAR_RUN_NUM__";
    const TOK_WORKSPACE: &str = "__PL_VAR_WORKSPACE__";

    let mut s = input.to_string();
    let from_maps: &[(&str, &str)] = match source {
        Platform::AzurePipelines => &[
            ("$(Build.SourceVersion)", TOK_SHA),
            ("$(Build.SourceBranchName)", TOK_BRANCH),
            ("$(Build.SourceBranch)", TOK_REF),
            ("$(Build.Repository.Name)", TOK_REPO),
            ("$(System.PullRequest.SourceBranch)", TOK_PR_BRANCH),
            ("$(System.PullRequest.PullRequestId)", TOK_PR_ID),
            ("$(Agent.OS)", TOK_OS),
            ("$(Build.BuildNumber)", TOK_RUN_NUM),
            ("$(Build.BuildId)", TOK_RUN_NUM),
            ("$(Build.SourcesDirectory)", TOK_WORKSPACE),
            ("$(System.DefaultWorkingDirectory)", TOK_WORKSPACE),
            ("${BUILD_SOURCEVERSION}", TOK_SHA),
            ("$BUILD_SOURCEVERSION", TOK_SHA),
            ("${BUILD_SOURCEBRANCHNAME}", TOK_BRANCH),
            ("$BUILD_SOURCEBRANCHNAME", TOK_BRANCH),
            ("${BUILD_SOURCEBRANCH}", TOK_REF),
            ("$BUILD_SOURCEBRANCH", TOK_REF),
            ("${BUILD_REPOSITORY_NAME}", TOK_REPO),
            ("$BUILD_REPOSITORY_NAME", TOK_REPO),
            ("${AGENT_OS}", TOK_OS),
            ("$AGENT_OS", TOK_OS),
        ],
        Platform::BitbucketPipelines => &[
            ("${BITBUCKET_COMMIT}", TOK_SHA),
            ("$BITBUCKET_COMMIT", TOK_SHA),
            ("${BITBUCKET_BRANCH}", TOK_BRANCH),
            ("$BITBUCKET_BRANCH", TOK_BRANCH),
            ("${BITBUCKET_TAG}", TOK_TAG),
            ("$BITBUCKET_TAG", TOK_TAG),
            ("${BITBUCKET_REPO_SLUG}", TOK_REPO),
            ("$BITBUCKET_REPO_SLUG", TOK_REPO),
            ("${BITBUCKET_PR_ID}", TOK_PR_ID),
            ("$BITBUCKET_PR_ID", TOK_PR_ID),
            ("${BITBUCKET_BUILD_NUMBER}", TOK_RUN_NUM),
            ("$BITBUCKET_BUILD_NUMBER", TOK_RUN_NUM),
            ("${BITBUCKET_CLONE_DIR}", TOK_WORKSPACE),
            ("$BITBUCKET_CLONE_DIR", TOK_WORKSPACE),
        ],
        Platform::GitlabCi => &[
            ("${CI_COMMIT_SHA}", TOK_SHA),
            ("$CI_COMMIT_SHA", TOK_SHA),
            ("${CI_COMMIT_SHORT_SHA}", TOK_SHA),
            ("$CI_COMMIT_SHORT_SHA", TOK_SHA),
            ("${CI_COMMIT_BRANCH}", TOK_BRANCH),
            ("$CI_COMMIT_BRANCH", TOK_BRANCH),
            ("${CI_COMMIT_REF_NAME}", TOK_BRANCH),
            ("$CI_COMMIT_REF_NAME", TOK_BRANCH),
            ("${CI_COMMIT_REF_SLUG}", TOK_BRANCH),
            ("$CI_COMMIT_REF_SLUG", TOK_BRANCH),
            ("${CI_COMMIT_TAG}", TOK_TAG),
            ("$CI_COMMIT_TAG", TOK_TAG),
            ("${CI_PROJECT_PATH}", TOK_REPO),
            ("$CI_PROJECT_PATH", TOK_REPO),
            ("${CI_MERGE_REQUEST_SOURCE_BRANCH_NAME}", TOK_PR_BRANCH),
            ("$CI_MERGE_REQUEST_SOURCE_BRANCH_NAME", TOK_PR_BRANCH),
            ("${CI_MERGE_REQUEST_IID}", TOK_PR_ID),
            ("$CI_MERGE_REQUEST_IID", TOK_PR_ID),
            ("${CI_PIPELINE_IID}", TOK_RUN_NUM),
            ("$CI_PIPELINE_IID", TOK_RUN_NUM),
            ("${CI_PROJECT_DIR}", TOK_WORKSPACE),
            ("$CI_PROJECT_DIR", TOK_WORKSPACE),
        ],
        Platform::WoodpeckerCi => &[
            ("${CI_COMMIT_SHA}", TOK_SHA),
            ("$CI_COMMIT_SHA", TOK_SHA),
            ("${CI_COMMIT_BRANCH}", TOK_BRANCH),
            ("$CI_COMMIT_BRANCH", TOK_BRANCH),
            ("${CI_COMMIT_REF}", TOK_REF),
            ("$CI_COMMIT_REF", TOK_REF),
            ("${CI_COMMIT_TAG}", TOK_TAG),
            ("$CI_COMMIT_TAG", TOK_TAG),
            ("${CI_REPO}", TOK_REPO),
            ("$CI_REPO", TOK_REPO),
            ("${CI_COMMIT_SOURCE_BRANCH}", TOK_PR_BRANCH),
            ("$CI_COMMIT_SOURCE_BRANCH", TOK_PR_BRANCH),
            ("${CI_COMMIT_PULL_REQUEST}", TOK_PR_ID),
            ("$CI_COMMIT_PULL_REQUEST", TOK_PR_ID),
            ("${CI_PIPELINE_NUMBER}", TOK_RUN_NUM),
            ("$CI_PIPELINE_NUMBER", TOK_RUN_NUM),
            ("${CI_WORKSPACE}", TOK_WORKSPACE),
            ("$CI_WORKSPACE", TOK_WORKSPACE),
        ],
        Platform::DroneCi => &[
            ("${DRONE_COMMIT_SHA}", TOK_SHA),
            ("$DRONE_COMMIT_SHA", TOK_SHA),
            ("${DRONE_COMMIT_BRANCH}", TOK_BRANCH),
            ("$DRONE_COMMIT_BRANCH", TOK_BRANCH),
            ("${DRONE_BRANCH}", TOK_BRANCH),
            ("$DRONE_BRANCH", TOK_BRANCH),
            ("${DRONE_COMMIT_REF}", TOK_REF),
            ("$DRONE_COMMIT_REF", TOK_REF),
            ("${DRONE_TAG}", TOK_TAG),
            ("$DRONE_TAG", TOK_TAG),
            ("${DRONE_REPO}", TOK_REPO),
            ("$DRONE_REPO", TOK_REPO),
            ("${DRONE_SOURCE_BRANCH}", TOK_PR_BRANCH),
            ("$DRONE_SOURCE_BRANCH", TOK_PR_BRANCH),
            ("${DRONE_PULL_REQUEST}", TOK_PR_ID),
            ("$DRONE_PULL_REQUEST", TOK_PR_ID),
            ("${DRONE_BUILD_NUMBER}", TOK_RUN_NUM),
            ("$DRONE_BUILD_NUMBER", TOK_RUN_NUM),
            ("${DRONE_WORKSPACE}", TOK_WORKSPACE),
            ("$DRONE_WORKSPACE", TOK_WORKSPACE),
        ],
        Platform::JenkinsDeclarative => &[
            ("${GIT_COMMIT}", TOK_SHA),
            ("$GIT_COMMIT", TOK_SHA),
            ("${BRANCH_NAME}", TOK_BRANCH),
            ("$BRANCH_NAME", TOK_BRANCH),
            ("${TAG_NAME}", TOK_TAG),
            ("$TAG_NAME", TOK_TAG),
            ("${JOB_NAME}", TOK_REPO),
            ("$JOB_NAME", TOK_REPO),
            ("${CHANGE_BRANCH}", TOK_PR_BRANCH),
            ("$CHANGE_BRANCH", TOK_PR_BRANCH),
            ("${CHANGE_ID}", TOK_PR_ID),
            ("$CHANGE_ID", TOK_PR_ID),
            ("${BUILD_NUMBER}", TOK_RUN_NUM),
            ("$BUILD_NUMBER", TOK_RUN_NUM),
            ("${WORKSPACE}", TOK_WORKSPACE),
            ("$WORKSPACE", TOK_WORKSPACE),
        ],
        Platform::CircleCi => &[
            ("${CIRCLE_SHA1}", TOK_SHA),
            ("$CIRCLE_SHA1", TOK_SHA),
            ("${CIRCLE_BRANCH}", TOK_BRANCH),
            ("$CIRCLE_BRANCH", TOK_BRANCH),
            ("${CIRCLE_TAG}", TOK_TAG),
            ("$CIRCLE_TAG", TOK_TAG),
            ("${CIRCLE_PROJECT_REPONAME}", TOK_REPO),
            ("$CIRCLE_PROJECT_REPONAME", TOK_REPO),
            ("${CIRCLE_PR_NUMBER}", TOK_PR_ID),
            ("$CIRCLE_PR_NUMBER", TOK_PR_ID),
            ("${CIRCLE_BUILD_NUM}", TOK_RUN_NUM),
            ("$CIRCLE_BUILD_NUM", TOK_RUN_NUM),
            ("${CIRCLE_WORKING_DIRECTORY}", TOK_WORKSPACE),
            ("$CIRCLE_WORKING_DIRECTORY", TOK_WORKSPACE),
        ],
        Platform::Tekton => &[
            ("$(params.git-revision)", TOK_SHA),
            ("$(params.git-branch)", TOK_BRANCH),
            ("$(context.pipelineRun.name)", TOK_RUN_NUM),
            ("$(workspaces.source.path)", TOK_WORKSPACE),
        ],
        Platform::ArgoWorkflows => &[
            ("{{workflow.parameters.revision}}", TOK_SHA),
            ("{{workflow.parameters.branch}}", TOK_BRANCH),
            ("{{workflow.name}}", TOK_RUN_NUM),
        ],
        _ => &[],
    };

    for (src_var, tok) in from_maps {
        if s.contains(src_var) {
            s = s.replace(src_var, tok);
        }
    }

    // Convert remaining Azure $(VAR_NAME) macros to shell ${VAR_NAME} when leaving Azure Pipelines
    if source == Platform::AzurePipelines && target != Platform::AzurePipelines {
        s = regexes().azure_macro.replace_all(&s, "${$1}").to_string();
    }

    let to_maps: &[(&str, &str)] = match target {
        Platform::AzurePipelines => &[
            (TOK_SHA, "$(Build.SourceVersion)"),
            (TOK_BRANCH, "$(Build.SourceBranchName)"),
            (TOK_REF, "$(Build.SourceBranch)"),
            (TOK_TAG, "$(Build.SourceBranchName)"),
            (TOK_REPO, "$(Build.Repository.Name)"),
            (TOK_PR_BRANCH, "$(System.PullRequest.SourceBranch)"),
            (TOK_PR_ID, "$(System.PullRequest.PullRequestId)"),
            (TOK_OS, "$(Agent.OS)"),
            (TOK_RUN_NUM, "$(Build.BuildNumber)"),
            (TOK_WORKSPACE, "$(Build.SourcesDirectory)"),
        ],
        Platform::BitbucketPipelines => &[
            (TOK_SHA, "${BITBUCKET_COMMIT}"),
            (TOK_BRANCH, "${BITBUCKET_BRANCH}"),
            (TOK_REF, "${BITBUCKET_BRANCH}"),
            (TOK_TAG, "${BITBUCKET_TAG}"),
            (TOK_REPO, "${BITBUCKET_REPO_SLUG}"),
            (TOK_PR_BRANCH, "${BITBUCKET_BRANCH}"),
            (TOK_PR_ID, "${BITBUCKET_PR_ID}"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "${BITBUCKET_BUILD_NUMBER}"),
            (TOK_WORKSPACE, "${BITBUCKET_CLONE_DIR}"),
        ],
        Platform::GitlabCi => &[
            (TOK_SHA, "$CI_COMMIT_SHA"),
            (TOK_BRANCH, "$CI_COMMIT_BRANCH"),
            (TOK_REF, "$CI_COMMIT_REF_NAME"),
            (TOK_TAG, "$CI_COMMIT_TAG"),
            (TOK_REPO, "$CI_PROJECT_PATH"),
            (TOK_PR_BRANCH, "$CI_MERGE_REQUEST_SOURCE_BRANCH_NAME"),
            (TOK_PR_ID, "$CI_MERGE_REQUEST_IID"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "$CI_PIPELINE_IID"),
            (TOK_WORKSPACE, "$CI_PROJECT_DIR"),
        ],
        Platform::WoodpeckerCi => &[
            (TOK_SHA, "${CI_COMMIT_SHA}"),
            (TOK_BRANCH, "${CI_COMMIT_BRANCH}"),
            (TOK_REF, "${CI_COMMIT_REF}"),
            (TOK_TAG, "${CI_COMMIT_TAG}"),
            (TOK_REPO, "${CI_REPO}"),
            (TOK_PR_BRANCH, "${CI_COMMIT_SOURCE_BRANCH}"),
            (TOK_PR_ID, "${CI_COMMIT_PULL_REQUEST}"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "${CI_PIPELINE_NUMBER}"),
            (TOK_WORKSPACE, "${CI_WORKSPACE}"),
        ],
        Platform::DroneCi => &[
            (TOK_SHA, "${DRONE_COMMIT_SHA}"),
            (TOK_BRANCH, "${DRONE_COMMIT_BRANCH}"),
            (TOK_REF, "${DRONE_COMMIT_REF}"),
            (TOK_TAG, "${DRONE_TAG}"),
            (TOK_REPO, "${DRONE_REPO}"),
            (TOK_PR_BRANCH, "${DRONE_SOURCE_BRANCH}"),
            (TOK_PR_ID, "${DRONE_PULL_REQUEST}"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "${DRONE_BUILD_NUMBER}"),
            (TOK_WORKSPACE, "${DRONE_WORKSPACE}"),
        ],
        Platform::JenkinsDeclarative => &[
            (TOK_SHA, "${GIT_COMMIT}"),
            (TOK_BRANCH, "${BRANCH_NAME}"),
            (TOK_REF, "${BRANCH_NAME}"),
            (TOK_TAG, "${TAG_NAME}"),
            (TOK_REPO, "${JOB_NAME}"),
            (TOK_PR_BRANCH, "${CHANGE_BRANCH}"),
            (TOK_PR_ID, "${CHANGE_ID}"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "${BUILD_NUMBER}"),
            (TOK_WORKSPACE, "${WORKSPACE}"),
        ],
        Platform::CircleCi => &[
            (TOK_SHA, "${CIRCLE_SHA1}"),
            (TOK_BRANCH, "${CIRCLE_BRANCH}"),
            (TOK_REF, "${CIRCLE_BRANCH}"),
            (TOK_TAG, "${CIRCLE_TAG}"),
            (TOK_REPO, "${CIRCLE_PROJECT_REPONAME}"),
            (TOK_PR_BRANCH, "${CIRCLE_BRANCH}"),
            (TOK_PR_ID, "${CIRCLE_PR_NUMBER}"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "${CIRCLE_BUILD_NUM}"),
            (TOK_WORKSPACE, "${CIRCLE_WORKING_DIRECTORY}"),
        ],
        Platform::Tekton => &[
            (TOK_SHA, "$(params.git-revision)"),
            (TOK_BRANCH, "$(params.git-branch)"),
            (TOK_REF, "$(params.git-branch)"),
            (TOK_TAG, "$(params.git-branch)"),
            (TOK_REPO, "$(context.pipeline.name)"),
            (TOK_PR_BRANCH, "$(params.git-branch)"),
            (TOK_PR_ID, "$(context.pipelineRun.name)"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "$(context.pipelineRun.name)"),
            (TOK_WORKSPACE, "$(workspaces.source.path)"),
        ],
        Platform::ArgoWorkflows => &[
            (TOK_SHA, "{{workflow.parameters.revision}}"),
            (TOK_BRANCH, "{{workflow.parameters.branch}}"),
            (TOK_REF, "{{workflow.parameters.branch}}"),
            (TOK_TAG, "{{workflow.parameters.branch}}"),
            (TOK_REPO, "{{workflow.name}}"),
            (TOK_PR_BRANCH, "{{workflow.parameters.branch}}"),
            (TOK_PR_ID, "{{workflow.name}}"),
            (TOK_OS, "Linux"),
            (TOK_RUN_NUM, "{{workflow.name}}"),
            (TOK_WORKSPACE, "/workspace"),
        ],
        _ => &[],
    };

    for (tok, dst_var) in to_maps {
        if s.contains(tok) {
            s = s.replace(tok, dst_var);
        }
    }
    s
}

/// Translate inline CI variables inside shell commands safely (avoiding ${{ }} injection in GHA shellcheck where possible).
pub fn translate_shell_command(cmd: &str, source: Platform, target: Platform) -> ExprTranslation {
    if source.supports_actions_syntax() && target.supports_actions_syntax() {
        let mut out = normalize_actions_context(cmd);
        if source == Platform::GiteaActions && target != Platform::GiteaActions {
            for (a, b) in [
                ("${GITEA_SHA}", "${GITHUB_SHA}"),
                ("$GITEA_SHA", "$GITHUB_SHA"),
                ("${GITEA_REF_NAME}", "${GITHUB_REF_NAME}"),
                ("$GITEA_REF_NAME", "$GITHUB_REF_NAME"),
                ("${GITEA_REF}", "${GITHUB_REF}"),
                ("$GITEA_REF", "$GITHUB_REF"),
                ("${GITEA_REPOSITORY}", "${GITHUB_REPOSITORY}"),
                ("$GITEA_REPOSITORY", "$GITHUB_REPOSITORY"),
                ("${GITEA_ACTOR}", "${GITHUB_ACTOR}"),
                ("$GITEA_ACTOR", "$GITHUB_ACTOR"),
                ("${GITEA_WORKSPACE}", "${GITHUB_WORKSPACE}"),
                ("$GITEA_WORKSPACE", "$GITHUB_WORKSPACE"),
            ] {
                if out.contains(a) {
                    out = out.replace(a, b);
                }
            }
        }
        return ExprTranslation {
            value: out,
            partial: false,
            reason: None,
        };
    }

    if source.supports_actions_syntax() && !target.supports_actions_syntax() {
        let mut tr = translate_inline_expressions(cmd, source, target);
        let gha_shell_maps: &[(&str, &str)] = match target {
            Platform::GitlabCi => &[
                ("${GITHUB_SHA}", "${CI_COMMIT_SHA}"),
                ("$GITHUB_SHA", "$CI_COMMIT_SHA"),
                ("${GITEA_SHA}", "${CI_COMMIT_SHA}"),
                ("$GITEA_SHA", "$CI_COMMIT_SHA"),
                ("${GITHUB_REF_NAME}", "${CI_COMMIT_REF_NAME}"),
                ("$GITHUB_REF_NAME", "$CI_COMMIT_REF_NAME"),
                ("${GITEA_REF_NAME}", "${CI_COMMIT_REF_NAME}"),
                ("$GITEA_REF_NAME", "$CI_COMMIT_REF_NAME"),
                ("${GITHUB_REF}", "${CI_COMMIT_REF_NAME}"),
                ("$GITHUB_REF", "$CI_COMMIT_REF_NAME"),
                ("${GITEA_REF}", "${CI_COMMIT_REF_NAME}"),
                ("$GITEA_REF", "$CI_COMMIT_REF_NAME"),
                ("${GITHUB_REPOSITORY}", "${CI_PROJECT_PATH}"),
                ("$GITHUB_REPOSITORY", "$CI_PROJECT_PATH"),
                ("${GITEA_REPOSITORY}", "${CI_PROJECT_PATH}"),
                ("$GITEA_REPOSITORY", "$CI_PROJECT_PATH"),
                ("${GITHUB_ACTOR}", "${GITLAB_USER_LOGIN}"),
                ("$GITHUB_ACTOR", "$GITLAB_USER_LOGIN"),
                ("${GITEA_ACTOR}", "${GITLAB_USER_LOGIN}"),
                ("$GITEA_ACTOR", "$GITLAB_USER_LOGIN"),
                ("${GITHUB_WORKSPACE}", "${CI_PROJECT_DIR}"),
                ("$GITHUB_WORKSPACE", "$CI_PROJECT_DIR"),
                ("${GITEA_WORKSPACE}", "${CI_PROJECT_DIR}"),
                ("$GITEA_WORKSPACE", "$CI_PROJECT_DIR"),
            ],
            Platform::WoodpeckerCi => &[
                ("${GITHUB_SHA}", "${CI_COMMIT_SHA}"),
                ("$GITHUB_SHA", "$CI_COMMIT_SHA"),
                ("${GITEA_SHA}", "${CI_COMMIT_SHA}"),
                ("$GITEA_SHA", "$CI_COMMIT_SHA"),
                ("${GITHUB_REF_NAME}", "${CI_COMMIT_BRANCH}"),
                ("$GITHUB_REF_NAME", "${CI_COMMIT_BRANCH}"),
                ("${GITEA_REF_NAME}", "${CI_COMMIT_BRANCH}"),
                ("$GITEA_REF_NAME", "${CI_COMMIT_BRANCH}"),
                ("${GITHUB_REF}", "${CI_COMMIT_REF}"),
                ("$GITHUB_REF", "${CI_COMMIT_REF}"),
                ("${GITEA_REF}", "${CI_COMMIT_REF}"),
                ("$GITEA_REF", "${CI_COMMIT_REF}"),
                ("${GITHUB_REPOSITORY}", "${CI_REPO}"),
                ("$GITHUB_REPOSITORY", "${CI_REPO}"),
                ("${GITEA_REPOSITORY}", "${CI_REPO}"),
                ("$GITEA_REPOSITORY", "${CI_REPO}"),
                ("${GITHUB_ACTOR}", "${CI_COMMIT_AUTHOR}"),
                ("$GITHUB_ACTOR", "${CI_COMMIT_AUTHOR}"),
                ("${GITEA_ACTOR}", "${CI_COMMIT_AUTHOR}"),
                ("$GITEA_ACTOR", "${CI_COMMIT_AUTHOR}"),
                ("${GITHUB_WORKSPACE}", "${CI_WORKSPACE}"),
                ("$GITHUB_WORKSPACE", "${CI_WORKSPACE}"),
                ("${GITEA_WORKSPACE}", "${CI_WORKSPACE}"),
                ("$GITEA_WORKSPACE", "${CI_WORKSPACE}"),
            ],
            Platform::DroneCi => &[
                ("${GITHUB_SHA}", "${DRONE_COMMIT_SHA}"),
                ("$GITHUB_SHA", "$DRONE_COMMIT_SHA"),
                ("${GITEA_SHA}", "${DRONE_COMMIT_SHA}"),
                ("$GITEA_SHA", "$DRONE_COMMIT_SHA"),
                ("${GITHUB_REF_NAME}", "${DRONE_COMMIT_BRANCH}"),
                ("$GITHUB_REF_NAME", "$DRONE_COMMIT_BRANCH"),
                ("${GITEA_REF_NAME}", "${DRONE_COMMIT_BRANCH}"),
                ("$GITEA_REF_NAME", "$DRONE_COMMIT_BRANCH"),
                ("${GITHUB_REF}", "${DRONE_COMMIT_REF}"),
                ("$GITHUB_REF", "$DRONE_COMMIT_REF"),
                ("${GITEA_REF}", "${DRONE_COMMIT_REF}"),
                ("$GITEA_REF", "$DRONE_COMMIT_REF"),
                ("${GITHUB_REPOSITORY}", "${DRONE_REPO}"),
                ("$GITHUB_REPOSITORY", "$DRONE_REPO"),
                ("${GITEA_REPOSITORY}", "${DRONE_REPO}"),
                ("$GITEA_REPOSITORY", "$DRONE_REPO"),
                ("${GITHUB_ACTOR}", "${DRONE_COMMIT_AUTHOR}"),
                ("$GITHUB_ACTOR", "$DRONE_COMMIT_AUTHOR"),
                ("${GITEA_ACTOR}", "${DRONE_COMMIT_AUTHOR}"),
                ("$GITEA_ACTOR", "$DRONE_COMMIT_AUTHOR"),
                ("${GITHUB_RUN_NUMBER}", "${DRONE_BUILD_NUMBER}"),
                ("$GITHUB_RUN_NUMBER", "$DRONE_BUILD_NUMBER"),
                ("${GITHUB_WORKSPACE}", "${DRONE_WORKSPACE}"),
                ("$GITHUB_WORKSPACE", "$DRONE_WORKSPACE"),
                ("${GITEA_WORKSPACE}", "${DRONE_WORKSPACE}"),
                ("$GITEA_WORKSPACE", "$DRONE_WORKSPACE"),
            ],
            Platform::JenkinsDeclarative => &[
                ("${GITHUB_SHA}", "${GIT_COMMIT}"),
                ("$GITHUB_SHA", "$GIT_COMMIT"),
                ("${GITEA_SHA}", "${GIT_COMMIT}"),
                ("$GITEA_SHA", "$GIT_COMMIT"),
                ("${GITHUB_REF_NAME}", "${BRANCH_NAME}"),
                ("$GITHUB_REF_NAME", "$BRANCH_NAME"),
                ("${GITEA_REF_NAME}", "${BRANCH_NAME}"),
                ("$GITEA_REF_NAME", "$BRANCH_NAME"),
                ("${GITHUB_REF}", "${BRANCH_NAME}"),
                ("$GITHUB_REF", "$BRANCH_NAME"),
                ("${GITEA_REF}", "${BRANCH_NAME}"),
                ("$GITEA_REF", "$BRANCH_NAME"),
                ("${GITHUB_REPOSITORY}", "${JOB_NAME}"),
                ("$GITHUB_REPOSITORY", "$JOB_NAME"),
                ("${GITEA_REPOSITORY}", "${JOB_NAME}"),
                ("$GITEA_REPOSITORY", "$JOB_NAME"),
                ("${GITHUB_WORKSPACE}", "${WORKSPACE}"),
                ("$GITHUB_WORKSPACE", "$WORKSPACE"),
                ("${GITEA_WORKSPACE}", "${WORKSPACE}"),
                ("$GITEA_WORKSPACE", "$WORKSPACE"),
            ],
            Platform::AzurePipelines => &[
                ("${GITHUB_SHA}", "$(Build.SourceVersion)"),
                ("$GITHUB_SHA", "$(Build.SourceVersion)"),
                ("${GITEA_SHA}", "$(Build.SourceVersion)"),
                ("$GITEA_SHA", "$(Build.SourceVersion)"),
                ("${GITHUB_REF_NAME}", "$(Build.SourceBranchName)"),
                ("$GITHUB_REF_NAME", "$(Build.SourceBranchName)"),
                ("${GITEA_REF_NAME}", "$(Build.SourceBranchName)"),
                ("$GITEA_REF_NAME", "$(Build.SourceBranchName)"),
                ("${GITHUB_REF}", "$(Build.SourceBranch)"),
                ("$GITHUB_REF", "$(Build.SourceBranch)"),
                ("${GITEA_REF}", "$(Build.SourceBranch)"),
                ("$GITEA_REF", "$(Build.SourceBranch)"),
                ("${GITHUB_REPOSITORY}", "$(Build.Repository.Name)"),
                ("$GITHUB_REPOSITORY", "$(Build.Repository.Name)"),
                ("${GITEA_REPOSITORY}", "$(Build.Repository.Name)"),
                ("$GITEA_REPOSITORY", "$(Build.Repository.Name)"),
                ("${GITHUB_HEAD_REF}", "$(System.PullRequest.SourceBranch)"),
                ("$GITHUB_HEAD_REF", "$(System.PullRequest.SourceBranch)"),
                ("${RUNNER_OS}", "$(Agent.OS)"),
                ("$RUNNER_OS", "$(Agent.OS)"),
                ("${GITHUB_WORKSPACE}", "$(Build.SourcesDirectory)"),
                ("$GITHUB_WORKSPACE", "$(Build.SourcesDirectory)"),
            ],
            Platform::BitbucketPipelines => &[
                ("${GITHUB_SHA}", "${BITBUCKET_COMMIT}"),
                ("$GITHUB_SHA", "$BITBUCKET_COMMIT"),
                ("${GITEA_SHA}", "${BITBUCKET_COMMIT}"),
                ("$GITEA_SHA", "$BITBUCKET_COMMIT"),
                ("${GITHUB_REF_NAME}", "${BITBUCKET_BRANCH}"),
                ("$GITHUB_REF_NAME", "$BITBUCKET_BRANCH"),
                ("${GITEA_REF_NAME}", "${BITBUCKET_BRANCH}"),
                ("$GITEA_REF_NAME", "$BITBUCKET_BRANCH"),
                ("${GITHUB_REF}", "${BITBUCKET_BRANCH}"),
                ("$GITHUB_REF", "$BITBUCKET_BRANCH"),
                ("${GITEA_REF}", "${BITBUCKET_BRANCH}"),
                ("$GITEA_REF", "$BITBUCKET_BRANCH"),
                ("${GITHUB_REPOSITORY}", "${BITBUCKET_REPO_SLUG}"),
                ("$GITHUB_REPOSITORY", "$BITBUCKET_REPO_SLUG"),
                ("${GITEA_REPOSITORY}", "${BITBUCKET_REPO_SLUG}"),
                ("$GITEA_REPOSITORY", "$BITBUCKET_REPO_SLUG"),
                ("${GITHUB_RUN_NUMBER}", "${BITBUCKET_BUILD_NUMBER}"),
                ("$GITHUB_RUN_NUMBER", "$BITBUCKET_BUILD_NUMBER"),
                ("${GITHUB_WORKSPACE}", "${BITBUCKET_CLONE_DIR}"),
                ("$GITHUB_WORKSPACE", "$BITBUCKET_CLONE_DIR"),
            ],
            Platform::CircleCi => &[
                ("${GITHUB_SHA}", "${CIRCLE_SHA1}"),
                ("$GITHUB_SHA", "$CIRCLE_SHA1"),
                ("${GITEA_SHA}", "${CIRCLE_SHA1}"),
                ("$GITEA_SHA", "$CIRCLE_SHA1"),
                ("${GITHUB_REF_NAME}", "${CIRCLE_BRANCH}"),
                ("$GITHUB_REF_NAME", "$CIRCLE_BRANCH"),
                ("${GITEA_REF_NAME}", "${CIRCLE_BRANCH}"),
                ("$GITEA_REF_NAME", "$CIRCLE_BRANCH"),
                ("${GITHUB_REF}", "${CIRCLE_BRANCH}"),
                ("$GITHUB_REF", "$CIRCLE_BRANCH"),
                ("${GITEA_REF}", "${CIRCLE_BRANCH}"),
                ("$GITEA_REF", "$CIRCLE_BRANCH"),
                ("${GITHUB_REPOSITORY}", "${CIRCLE_PROJECT_REPONAME}"),
                ("$GITHUB_REPOSITORY", "$CIRCLE_PROJECT_REPONAME"),
                ("${GITEA_REPOSITORY}", "${CIRCLE_PROJECT_REPONAME}"),
                ("$GITEA_REPOSITORY", "$CIRCLE_PROJECT_REPONAME"),
                ("${GITHUB_RUN_NUMBER}", "${CIRCLE_BUILD_NUM}"),
                ("$GITHUB_RUN_NUMBER", "$CIRCLE_BUILD_NUM"),
                ("${GITHUB_WORKSPACE}", "${CIRCLE_WORKING_DIRECTORY}"),
                ("$GITHUB_WORKSPACE", "$CIRCLE_WORKING_DIRECTORY"),
            ],
            Platform::Tekton => &[
                ("${GITHUB_SHA}", "$(params.git-revision)"),
                ("$GITHUB_SHA", "$(params.git-revision)"),
                ("${GITEA_SHA}", "$(params.git-revision)"),
                ("$GITEA_SHA", "$(params.git-revision)"),
                ("${GITHUB_REF_NAME}", "$(params.git-branch)"),
                ("$GITHUB_REF_NAME", "$(params.git-branch)"),
                ("${GITEA_REF_NAME}", "$(params.git-branch)"),
                ("$GITEA_REF_NAME", "$(params.git-branch)"),
                ("${GITHUB_REF}", "$(params.git-branch)"),
                ("$GITHUB_REF", "$(params.git-branch)"),
                ("${GITHUB_RUN_NUMBER}", "$(context.pipelineRun.name)"),
                ("$GITHUB_RUN_NUMBER", "$(context.pipelineRun.name)"),
                ("${GITHUB_WORKSPACE}", "$(workspaces.source.path)"),
                ("$GITHUB_WORKSPACE", "$(workspaces.source.path)"),
            ],
            Platform::ArgoWorkflows => &[
                ("${GITHUB_SHA}", "{{workflow.parameters.revision}}"),
                ("$GITHUB_SHA", "{{workflow.parameters.revision}}"),
                ("${GITEA_SHA}", "{{workflow.parameters.revision}}"),
                ("$GITEA_SHA", "{{workflow.parameters.revision}}"),
                ("${GITHUB_REF_NAME}", "{{workflow.parameters.branch}}"),
                ("$GITHUB_REF_NAME", "{{workflow.parameters.branch}}"),
                ("${GITEA_REF_NAME}", "{{workflow.parameters.branch}}"),
                ("$GITEA_REF_NAME", "{{workflow.parameters.branch}}"),
                ("${GITHUB_REF}", "{{workflow.parameters.branch}}"),
                ("$GITHUB_REF", "{{workflow.parameters.branch}}"),
                ("${GITHUB_RUN_NUMBER}", "{{workflow.name}}"),
                ("$GITHUB_RUN_NUMBER", "{{workflow.name}}"),
            ],
            _ => &[],
        };
        for (a, b) in gha_shell_maps {
            if tr.value.contains(a) {
                tr.value = tr.value.replace(a, b);
            }
        }
        return tr;
    }

    if !source.supports_actions_syntax() && target.supports_actions_syntax() {
        // In shell commands targeting GHA/Forgejo/Gitea, map CI vars to standard $GITHUB_* env vars (safe for shellcheck & actionlint!)
        let mut out = cmd.to_string();
        let shell_maps: &[(&str, &str)] = match source {
            Platform::GitlabCi => &[
                ("${CI_COMMIT_SHA}", "${GITHUB_SHA}"),
                ("$CI_COMMIT_SHA", "$GITHUB_SHA"),
                ("${CI_COMMIT_SHORT_SHA}", "${GITHUB_SHA}"),
                ("$CI_COMMIT_SHORT_SHA", "$GITHUB_SHA"),
                ("${CI_COMMIT_REF_SLUG}", "${GITHUB_REF_NAME}"),
                ("$CI_COMMIT_REF_SLUG", "$GITHUB_REF_NAME"),
                ("${CI_COMMIT_REF_NAME}", "${GITHUB_REF_NAME}"),
                ("$CI_COMMIT_REF_NAME", "$GITHUB_REF_NAME"),
                ("${CI_COMMIT_BRANCH}", "${GITHUB_REF_NAME}"),
                ("$CI_COMMIT_BRANCH", "$GITHUB_REF_NAME"),
                ("${CI_COMMIT_TAG}", "${GITHUB_REF_NAME}"),
                ("$CI_COMMIT_TAG", "$GITHUB_REF_NAME"),
                ("${CI_PROJECT_PATH}", "${GITHUB_REPOSITORY}"),
                ("$CI_PROJECT_PATH", "$GITHUB_REPOSITORY"),
                ("${GITLAB_USER_LOGIN}", "${GITHUB_ACTOR}"),
                ("$GITLAB_USER_LOGIN", "$GITHUB_ACTOR"),
                ("${CI_PIPELINE_ID}", "${GITHUB_RUN_ID}"),
                ("$CI_PIPELINE_ID", "$GITHUB_RUN_ID"),
                ("${CI_PIPELINE_IID}", "${GITHUB_RUN_NUMBER}"),
                ("$CI_PIPELINE_IID", "$GITHUB_RUN_NUMBER"),
                ("${CI_PROJECT_DIR}", "${GITHUB_WORKSPACE}"),
                ("$CI_PROJECT_DIR", "$GITHUB_WORKSPACE"),
            ],
            Platform::WoodpeckerCi => &[
                ("${CI_COMMIT_SHA}", "${GITHUB_SHA}"),
                ("$CI_COMMIT_SHA", "$GITHUB_SHA"),
                ("${CI_COMMIT_BRANCH}", "${GITHUB_REF_NAME}"),
                ("$CI_COMMIT_BRANCH", "$GITHUB_REF_NAME"),
                ("${CI_COMMIT_TAG}", "${GITHUB_REF_NAME}"),
                ("$CI_COMMIT_TAG", "$GITHUB_REF_NAME"),
                ("${CI_COMMIT_REF}", "${GITHUB_REF}"),
                ("$CI_COMMIT_REF", "$GITHUB_REF"),
                ("${CI_REPO}", "${GITHUB_REPOSITORY}"),
                ("$CI_REPO", "$GITHUB_REPOSITORY"),
                ("${CI_COMMIT_AUTHOR}", "${GITHUB_ACTOR}"),
                ("$CI_COMMIT_AUTHOR", "$GITHUB_ACTOR"),
                ("${CI_PIPELINE_NUMBER}", "${GITHUB_RUN_NUMBER}"),
                ("$CI_PIPELINE_NUMBER", "$GITHUB_RUN_NUMBER"),
                ("${CI_WORKSPACE}", "${GITHUB_WORKSPACE}"),
                ("$CI_WORKSPACE", "$GITHUB_WORKSPACE"),
            ],
            Platform::DroneCi => &[
                ("${DRONE_COMMIT_SHA}", "${GITHUB_SHA}"),
                ("$DRONE_COMMIT_SHA", "$GITHUB_SHA"),
                ("${DRONE_COMMIT_BRANCH}", "${GITHUB_REF_NAME}"),
                ("$DRONE_COMMIT_BRANCH", "$GITHUB_REF_NAME"),
                ("${DRONE_BRANCH}", "${GITHUB_REF_NAME}"),
                ("$DRONE_BRANCH", "$GITHUB_REF_NAME"),
                ("${DRONE_TAG}", "${GITHUB_REF_NAME}"),
                ("$DRONE_TAG", "$GITHUB_REF_NAME"),
                ("${DRONE_COMMIT_REF}", "${GITHUB_REF}"),
                ("$DRONE_COMMIT_REF", "$GITHUB_REF"),
                ("${DRONE_REPO}", "${GITHUB_REPOSITORY}"),
                ("$DRONE_REPO", "$GITHUB_REPOSITORY"),
                ("${DRONE_COMMIT_AUTHOR}", "${GITHUB_ACTOR}"),
                ("$DRONE_COMMIT_AUTHOR", "$GITHUB_ACTOR"),
                ("${DRONE_BUILD_NUMBER}", "${GITHUB_RUN_NUMBER}"),
                ("$DRONE_BUILD_NUMBER", "$GITHUB_RUN_NUMBER"),
                ("${DRONE_WORKSPACE}", "${GITHUB_WORKSPACE}"),
                ("$DRONE_WORKSPACE", "$GITHUB_WORKSPACE"),
            ],
            Platform::JenkinsDeclarative => &[
                ("${GIT_COMMIT}", "${GITHUB_SHA}"),
                ("$GIT_COMMIT", "$GITHUB_SHA"),
                ("${BRANCH_NAME}", "${GITHUB_REF_NAME}"),
                ("$BRANCH_NAME", "$GITHUB_REF_NAME"),
                ("${JOB_NAME}", "${GITHUB_REPOSITORY}"),
                ("$JOB_NAME", "$GITHUB_REPOSITORY"),
                ("${BUILD_NUMBER}", "${GITHUB_RUN_NUMBER}"),
                ("$BUILD_NUMBER", "$GITHUB_RUN_NUMBER"),
                ("${WORKSPACE}", "${GITHUB_WORKSPACE}"),
                ("$WORKSPACE", "$GITHUB_WORKSPACE"),
            ],
            Platform::AzurePipelines => &[
                ("$(Build.SourceVersion)", "${GITHUB_SHA}"),
                ("$(Build.SourceBranchName)", "${GITHUB_REF_NAME}"),
                ("$(Build.SourceBranch)", "${GITHUB_REF}"),
                ("$(Build.Repository.Name)", "${GITHUB_REPOSITORY}"),
                ("$(System.PullRequest.SourceBranch)", "${GITHUB_HEAD_REF}"),
                ("$(Agent.OS)", "${RUNNER_OS}"),
                ("$(Build.BuildId)", "${GITHUB_RUN_ID}"),
                ("$(Build.BuildNumber)", "${GITHUB_RUN_NUMBER}"),
                ("$(Build.SourcesDirectory)", "${GITHUB_WORKSPACE}"),
                ("$(System.DefaultWorkingDirectory)", "${GITHUB_WORKSPACE}"),
                ("${BUILD_SOURCEVERSION}", "${GITHUB_SHA}"),
                ("$BUILD_SOURCEVERSION", "$GITHUB_SHA"),
                ("${BUILD_SOURCEBRANCHNAME}", "${GITHUB_REF_NAME}"),
                ("$BUILD_SOURCEBRANCHNAME", "$GITHUB_REF_NAME"),
                ("${BUILD_SOURCEBRANCH}", "${GITHUB_REF}"),
                ("$BUILD_SOURCEBRANCH", "$GITHUB_REF"),
                ("${BUILD_REPOSITORY_NAME}", "${GITHUB_REPOSITORY}"),
                ("$BUILD_REPOSITORY_NAME", "$GITHUB_REPOSITORY"),
                ("${AGENT_OS}", "${RUNNER_OS}"),
                ("$AGENT_OS", "$RUNNER_OS"),
            ],
            Platform::BitbucketPipelines => &[
                ("${BITBUCKET_COMMIT}", "${GITHUB_SHA}"),
                ("$BITBUCKET_COMMIT", "$GITHUB_SHA"),
                ("${BITBUCKET_BRANCH}", "${GITHUB_REF_NAME}"),
                ("$BITBUCKET_BRANCH", "$GITHUB_REF_NAME"),
                ("${BITBUCKET_TAG}", "${GITHUB_REF_NAME}"),
                ("$BITBUCKET_TAG", "$GITHUB_REF_NAME"),
                ("${BITBUCKET_REPO_SLUG}", "${GITHUB_REPOSITORY}"),
                ("$BITBUCKET_REPO_SLUG", "$GITHUB_REPOSITORY"),
                ("${BITBUCKET_PR_ID}", "${GITHUB_REF_NAME}"),
                ("$BITBUCKET_PR_ID", "$GITHUB_REF_NAME"),
                ("${BITBUCKET_BUILD_NUMBER}", "${GITHUB_RUN_NUMBER}"),
                ("$BITBUCKET_BUILD_NUMBER", "$GITHUB_RUN_NUMBER"),
                ("${BITBUCKET_CLONE_DIR}", "${GITHUB_WORKSPACE}"),
                ("$BITBUCKET_CLONE_DIR", "$GITHUB_WORKSPACE"),
            ],
            Platform::CircleCi => &[
                ("${CIRCLE_SHA1}", "${GITHUB_SHA}"),
                ("$CIRCLE_SHA1", "$GITHUB_SHA"),
                ("${CIRCLE_BRANCH}", "${GITHUB_REF_NAME}"),
                ("$CIRCLE_BRANCH", "$GITHUB_REF_NAME"),
                ("${CIRCLE_TAG}", "${GITHUB_REF_NAME}"),
                ("$CIRCLE_TAG", "$GITHUB_REF_NAME"),
                ("${CIRCLE_PROJECT_REPONAME}", "${GITHUB_REPOSITORY}"),
                ("$CIRCLE_PROJECT_REPONAME", "$GITHUB_REPOSITORY"),
                ("${CIRCLE_PR_NUMBER}", "${GITHUB_REF_NAME}"),
                ("$CIRCLE_PR_NUMBER", "$GITHUB_REF_NAME"),
                ("${CIRCLE_BUILD_NUM}", "${GITHUB_RUN_NUMBER}"),
                ("$CIRCLE_BUILD_NUM", "$GITHUB_RUN_NUMBER"),
                ("${CIRCLE_WORKING_DIRECTORY}", "${GITHUB_WORKSPACE}"),
                ("$CIRCLE_WORKING_DIRECTORY", "$GITHUB_WORKSPACE"),
            ],
            Platform::Tekton => &[
                ("$(params.git-revision)", "${GITHUB_SHA}"),
                ("$(params.git-branch)", "${GITHUB_REF_NAME}"),
                ("$(context.pipelineRun.name)", "${GITHUB_RUN_NUMBER}"),
                ("$(workspaces.source.path)", "${GITHUB_WORKSPACE}"),
            ],
            Platform::ArgoWorkflows => &[
                ("{{workflow.parameters.revision}}", "${GITHUB_SHA}"),
                ("{{workflow.parameters.branch}}", "${GITHUB_REF_NAME}"),
                ("{{workflow.name}}", "${GITHUB_RUN_NUMBER}"),
            ],
            _ => &[],
        };
        for (a, b) in shell_maps {
            if out.contains(a) {
                out = out.replace(a, b);
            }
        }
        if source == Platform::AzurePipelines {
            out = regexes().azure_macro.replace_all(&out, "${$1}").to_string();
        }
        return ExprTranslation {
            value: out,
            partial: false,
            reason: None,
        };
    }

    translate_inline_expressions(cmd, source, target)
}

fn map_gha_token_to_shell(inner: &str, target: Platform) -> Option<String> {
    let re = regexes();
    if let Some(cap) = re.gha_secret.captures(inner) {
        let name = cap.get(1).unwrap().as_str();
        if target == Platform::AzurePipelines {
            return Some(format!("$({})", name));
        }
        return Some(format!("${{{}}}", name));
    }
    if let Some(cap) = re.gha_env.captures(inner) {
        let name = cap.get(1).unwrap().as_str();
        if target == Platform::AzurePipelines {
            return Some(format!("$({})", name));
        }
        return Some(format!("${{{}}}", name));
    }
    if let Some(cap) = re.gha_matrix.captures(inner) {
        let name = cap
            .get(1)
            .unwrap()
            .as_str()
            .to_ascii_uppercase()
            .replace('-', "_");
        if target == Platform::AzurePipelines {
            return Some(format!("$({})", name));
        }
        return Some(format!("${{{}}}", name));
    }
    // Map `gitea.*` and `forgejo.*` identically to `github.*`
    let normalized = inner
        .strip_prefix("gitea.")
        .or_else(|| inner.strip_prefix("forgejo."))
        .map(|rest| format!("github.{}", rest))
        .unwrap_or_else(|| inner.to_string());

    let mapped = match (normalized.as_str(), target) {
        ("github.sha", Platform::JenkinsDeclarative) => "${GIT_COMMIT}",
        ("github.sha", Platform::DroneCi) => "${DRONE_COMMIT_SHA}",
        ("github.sha", Platform::AzurePipelines) => "$(Build.SourceVersion)",
        ("github.sha", Platform::BitbucketPipelines) => "${BITBUCKET_COMMIT}",
        ("github.sha", Platform::CircleCi) => "${CIRCLE_SHA1}",
        ("github.sha", Platform::Tekton) => "$(params.git-revision)",
        ("github.sha", Platform::ArgoWorkflows) => "{{workflow.parameters.revision}}",
        ("github.sha", _) => "${CI_COMMIT_SHA}",
        ("github.ref_name", Platform::GitlabCi) => "$CI_COMMIT_REF_NAME",
        ("github.ref_name", Platform::WoodpeckerCi) => "${CI_COMMIT_BRANCH}",
        ("github.ref_name", Platform::DroneCi) => "${DRONE_COMMIT_BRANCH}",
        ("github.ref_name", Platform::JenkinsDeclarative) => "${BRANCH_NAME}",
        ("github.ref_name", Platform::AzurePipelines) => "$(Build.SourceBranchName)",
        ("github.ref_name", Platform::BitbucketPipelines) => "${BITBUCKET_BRANCH}",
        ("github.ref_name", Platform::CircleCi) => "${CIRCLE_BRANCH}",
        ("github.ref_name", Platform::Tekton) => "$(params.git-branch)",
        ("github.ref_name", Platform::ArgoWorkflows) => "{{workflow.parameters.branch}}",
        ("github.ref", Platform::GitlabCi) => "$CI_COMMIT_REF_NAME",
        ("github.ref", Platform::WoodpeckerCi) => "${CI_COMMIT_REF}",
        ("github.ref", Platform::DroneCi) => "${DRONE_COMMIT_REF}",
        ("github.ref", Platform::JenkinsDeclarative) => "${BRANCH_NAME}",
        ("github.ref", Platform::AzurePipelines) => "$(Build.SourceBranch)",
        ("github.ref", Platform::BitbucketPipelines) => "${BITBUCKET_BRANCH}",
        ("github.ref", Platform::CircleCi) => "${CIRCLE_BRANCH}",
        ("github.ref", Platform::Tekton) => "$(params.git-branch)",
        ("github.ref", Platform::ArgoWorkflows) => "{{workflow.parameters.branch}}",
        ("github.head_ref", Platform::AzurePipelines) => "$(System.PullRequest.SourceBranch)",
        ("github.head_ref", Platform::BitbucketPipelines) => "${BITBUCKET_BRANCH}",
        ("github.head_ref", Platform::CircleCi) => "${CIRCLE_BRANCH}",
        ("github.head_ref", Platform::Tekton) => "$(params.git-branch)",
        ("github.head_ref", Platform::ArgoWorkflows) => "{{workflow.parameters.branch}}",
        ("github.head_ref", Platform::GitlabCi) => "$CI_MERGE_REQUEST_SOURCE_BRANCH_NAME",
        ("github.head_ref", Platform::WoodpeckerCi) => "${CI_COMMIT_SOURCE_BRANCH}",
        ("github.head_ref", Platform::DroneCi) => "${DRONE_SOURCE_BRANCH}",
        ("github.head_ref", Platform::JenkinsDeclarative) => "${CHANGE_BRANCH}",
        ("github.repository", Platform::GitlabCi) => "$CI_PROJECT_PATH",
        ("github.repository", Platform::WoodpeckerCi) => "${CI_REPO}",
        ("github.repository", Platform::DroneCi) => "${DRONE_REPO}",
        ("github.repository", Platform::JenkinsDeclarative) => "${JOB_NAME}",
        ("github.repository", Platform::AzurePipelines) => "$(Build.Repository.Name)",
        ("github.repository", Platform::BitbucketPipelines) => "${BITBUCKET_REPO_SLUG}",
        ("github.repository", Platform::CircleCi) => "${CIRCLE_PROJECT_REPONAME}",
        ("github.repository", Platform::Tekton) => "$(context.pipeline.name)",
        ("github.repository", Platform::ArgoWorkflows) => "{{workflow.name}}",
        ("github.actor", Platform::GitlabCi) => "$GITLAB_USER_LOGIN",
        ("github.actor", Platform::WoodpeckerCi) => "${CI_COMMIT_AUTHOR}",
        ("github.actor", Platform::DroneCi) => "${DRONE_COMMIT_AUTHOR}",
        ("github.actor", Platform::JenkinsDeclarative) => "${CHANGE_AUTHOR}",
        ("github.actor", Platform::AzurePipelines) => "$(Build.RequestedFor)",
        ("github.actor", Platform::BitbucketPipelines) => "${BITBUCKET_STEP_TRIGGERER_UUID}",
        ("github.actor", Platform::CircleCi) => "${CIRCLE_USERNAME}",
        ("github.actor", Platform::Tekton) => "$(context.pipelineRun.name)",
        ("github.actor", Platform::ArgoWorkflows) => "{{workflow.name}}",
        ("github.event_name", Platform::GitlabCi) => "$CI_PIPELINE_SOURCE",
        ("github.event_name", Platform::WoodpeckerCi) => "${CI_PIPELINE_EVENT}",
        ("github.event_name", Platform::DroneCi) => "${DRONE_BUILD_EVENT}",
        ("github.event_name", Platform::JenkinsDeclarative) => "${BUILD_CAUSE}",
        ("github.event_name", Platform::AzurePipelines) => "$(Build.Reason)",
        ("github.event_name", Platform::BitbucketPipelines) => "${BITBUCKET_PIPELINE_UUID}",
        ("github.event_name", Platform::CircleCi) => "${CIRCLE_JOB}",
        ("github.event_name", Platform::Tekton) => "$(context.pipelineRun.name)",
        ("github.event_name", Platform::ArgoWorkflows) => "{{workflow.name}}",
        ("github.event.pull_request.number", Platform::BitbucketPipelines) => "${BITBUCKET_PR_ID}",
        ("github.event.pull_request.number", Platform::CircleCi) => "${CIRCLE_PR_NUMBER}",
        ("github.event.pull_request.number", Platform::AzurePipelines) => {
            "$(System.PullRequest.PullRequestId)"
        }
        ("github.run_id", Platform::GitlabCi) => "$CI_PIPELINE_ID",
        ("github.run_id", Platform::WoodpeckerCi) => "${CI_PIPELINE_NUMBER}",
        ("github.run_id", Platform::DroneCi) => "${DRONE_BUILD_NUMBER}",
        ("github.run_id", Platform::JenkinsDeclarative) => "${BUILD_ID}",
        ("github.run_id", Platform::AzurePipelines) => "$(Build.BuildId)",
        ("github.run_id", Platform::BitbucketPipelines) => "${BITBUCKET_BUILD_NUMBER}",
        ("github.run_id", Platform::CircleCi) => "${CIRCLE_WORKFLOW_ID}",
        ("github.run_id", Platform::Tekton) => "$(context.pipelineRun.uid)",
        ("github.run_id", Platform::ArgoWorkflows) => "{{workflow.uid}}",
        ("github.run_number", Platform::GitlabCi) => "$CI_PIPELINE_IID",
        ("github.run_number", Platform::WoodpeckerCi) => "${CI_PIPELINE_NUMBER}",
        ("github.run_number", Platform::DroneCi) => "${DRONE_BUILD_NUMBER}",
        ("github.run_number", Platform::JenkinsDeclarative) => "${BUILD_NUMBER}",
        ("github.run_number", Platform::AzurePipelines) => "$(Build.BuildNumber)",
        ("github.run_number", Platform::BitbucketPipelines) => "${BITBUCKET_BUILD_NUMBER}",
        ("github.run_number", Platform::CircleCi) => "${CIRCLE_BUILD_NUM}",
        ("github.run_number", Platform::Tekton) => "$(context.pipelineRun.name)",
        ("github.run_number", Platform::ArgoWorkflows) => "{{workflow.name}}",
        ("github.workspace", Platform::GitlabCi) => "$CI_PROJECT_DIR",
        ("github.workspace", Platform::WoodpeckerCi) => "${CI_WORKSPACE}",
        ("github.workspace", Platform::DroneCi) => "${DRONE_WORKSPACE}",
        ("github.workspace", Platform::JenkinsDeclarative) => "${WORKSPACE}",
        ("github.workspace", Platform::AzurePipelines) => "$(Build.SourcesDirectory)",
        ("github.workspace", Platform::BitbucketPipelines) => "${BITBUCKET_CLONE_DIR}",
        ("github.workspace", Platform::CircleCi) => "${CIRCLE_WORKING_DIRECTORY}",
        ("github.workspace", Platform::Tekton) => "$(workspaces.source.path)",
        ("github.workspace", Platform::ArgoWorkflows) => "/workspace",
        ("runner.os", Platform::AzurePipelines) => "$(Agent.OS)",
        ("runner.os", _) => "Linux",
        _ => return None,
    };
    Some(mapped.to_string())
}

/// Normalize common Azure DevOps condition expressions into GHA-style expressions so downstream
/// translators (Actions, GitLab, Woodpecker, Drone, Jenkins) handle them cleanly.
fn normalize_azure_condition(cond: &str) -> String {
    let t = cond.trim();
    // Unwrap outer `and(succeeded(), ...)`
    let inner = if let Some(rest) = t
        .strip_prefix("and(succeeded(),")
        .and_then(|s| s.strip_suffix(')'))
    {
        rest.trim()
    } else {
        t
    };

    if inner.eq_ignore_ascii_case("succeeded()") {
        return "success()".to_string();
    }
    if inner.eq_ignore_ascii_case("failed()") {
        return "failure()".to_string();
    }
    if inner.eq_ignore_ascii_case("always()") {
        return "always()".to_string();
    }
    if inner.eq_ignore_ascii_case("succeededOrFailed()") {
        return "always()".to_string();
    }

    // Match `eq(variables['Build.SourceBranch'], 'refs/heads/main')` or `ne(...)`
    for (func, op) in [("eq(", "=="), ("ne(", "!=")] {
        if let Some(body) = inner.strip_prefix(func).and_then(|s| s.strip_suffix(')')) {
            if let Some((lhs_raw, rhs_raw)) = body.split_once(',') {
                let lhs = lhs_raw.trim();
                let rhs = rhs_raw.trim();
                if lhs == "variables['Build.SourceBranch']"
                    || lhs == "variables[\"Build.SourceBranch\"]"
                {
                    return format!("github.ref {} {}", op, rhs.replace('"', "'"));
                }
                if lhs == "variables['Build.SourceBranchName']"
                    || lhs == "variables[\"Build.SourceBranchName\"]"
                {
                    return format!("github.ref_name {} {}", op, rhs.replace('"', "'"));
                }
                if lhs == "variables['Build.Reason']" || lhs == "variables[\"Build.Reason\"]" {
                    let rhs_clean = rhs.trim_matches(['\'', '"']);
                    if rhs_clean.eq_ignore_ascii_case("PullRequest") {
                        return format!("github.event_name {} 'pull_request'", op);
                    }
                    if rhs_clean.eq_ignore_ascii_case("Schedule") {
                        return format!("github.event_name {} 'schedule'", op);
                    }
                    if rhs_clean.eq_ignore_ascii_case("Manual") {
                        return format!("github.event_name {} 'workflow_dispatch'", op);
                    }
                }
            }
        }
    }

    t.to_string()
}

/// Translate a job/step condition (`if:` / `rules.if` / `condition:`) between platforms.
/// Returns `Option<String>` valid for the target platform, plus whether translation was partial.
pub fn translate_condition(
    raw_cond: &str,
    source: Platform,
    target: Platform,
) -> (Option<String>, bool, Option<String>) {
    let trimmed = raw_cond.trim();
    if trimmed.is_empty() {
        return (None, false, None);
    }

    // Strip outer ${{ ... }} if present
    let unwrapped = trimmed
        .strip_prefix("${{")
        .and_then(|s| s.strip_suffix("}}"))
        .map(|s| s.trim())
        .unwrap_or(trimmed);

    // GHA <-> Forgejo <-> Gitea: directly compatible (normalize gitea.*/forgejo.* -> github.* for actionlint!)
    if source.supports_actions_syntax() && target.supports_actions_syntax() {
        return (Some(normalize_actions_context(unwrapped)), false, None);
    }

    // Same platform Azure -> Azure
    if source == Platform::AzurePipelines && target == Platform::AzurePipelines {
        return (Some(unwrapped.to_string()), false, None);
    }

    // Pre-normalize Azure condition syntax when leaving Azure Pipelines
    let normalized_input = if source == Platform::AzurePipelines {
        normalize_azure_condition(unwrapped)
    } else {
        unwrapped.to_string()
    };

    // Target: GitHub Actions / Forgejo Actions / Gitea Actions (MUST pass actionlint expression syntax!)
    if target.supports_actions_syntax() {
        let mut expr = normalize_actions_context(&normalized_input);
        // Translate common GitLab/Woodpecker/Drone/Bitbucket condition patterns to valid GHA expressions
        let replacements: &[(&str, &str)] = &[
            ("$CI_COMMIT_BRANCH", "github.ref_name"),
            ("${CI_COMMIT_BRANCH}", "github.ref_name"),
            ("$CI_COMMIT_REF_NAME", "github.ref_name"),
            ("${CI_COMMIT_REF_NAME}", "github.ref_name"),
            ("$CI_DEFAULT_BRANCH", "'main'"),
            ("${CI_DEFAULT_BRANCH}", "'main'"),
            ("$CI_COMMIT_TAG", "github.ref_type == 'tag' && github.ref_name"),
            ("$DRONE_COMMIT_BRANCH", "github.ref_name"),
            ("${DRONE_COMMIT_BRANCH}", "github.ref_name"),
            ("$DRONE_BRANCH", "github.ref_name"),
            ("${DRONE_BRANCH}", "github.ref_name"),
            ("$DRONE_TAG", "github.ref_type == 'tag' && github.ref_name"),
            ("${DRONE_TAG}", "github.ref_type == 'tag' && github.ref_name"),
            ("$BITBUCKET_BRANCH", "github.ref_name"),
            ("${BITBUCKET_BRANCH}", "github.ref_name"),
            ("BITBUCKET_BRANCH", "github.ref_name"),
            ("$BITBUCKET_TAG", "github.ref_type == 'tag'"),
            ("${BITBUCKET_TAG}", "github.ref_type == 'tag'"),
            ("BITBUCKET_TAG", "github.ref_type == 'tag'"),
            ("$BITBUCKET_PR_ID", "github.event_name == 'pull_request'"),
            ("${BITBUCKET_PR_ID}", "github.event_name == 'pull_request'"),
            ("BITBUCKET_PR_ID", "github.event_name == 'pull_request'"),
            ("$CI_PIPELINE_SOURCE == \"merge_request_event\"", "github.event_name == 'pull_request'"),
            ("$CI_PIPELINE_SOURCE == 'merge_request_event'", "github.event_name == 'pull_request'"),
            ("$CI_PIPELINE_SOURCE == \"push\"", "github.event_name == 'push'"),
            ("$CI_PIPELINE_SOURCE == 'push'", "github.event_name == 'push'"),
            ("$CI_PIPELINE_SOURCE == \"schedule\"", "github.event_name == 'schedule'"),
            ("$CI_PIPELINE_SOURCE == 'schedule'", "github.event_name == 'schedule'"),
            ("$CI_PIPELINE_SOURCE == \"web\"", "github.event_name == 'workflow_dispatch'"),
            ("$CI_PIPELINE_SOURCE == 'web'", "github.event_name == 'workflow_dispatch'"),
            ("$CI_PIPELINE_EVENT == \"pull_request\"", "github.event_name == 'pull_request'"),
            ("$CI_PIPELINE_EVENT == 'pull_request'", "github.event_name == 'pull_request'"),
            ("$CI_PIPELINE_EVENT == \"push\"", "github.event_name == 'push'"),
            ("$CI_PIPELINE_EVENT == 'push'", "github.event_name == 'push'"),
            ("$CI_PIPELINE_EVENT == \"tag\"", "github.ref_type == 'tag'"),
            ("$CI_PIPELINE_EVENT == 'tag'", "github.ref_type == 'tag'"),
            ("CI_PIPELINE_EVENT == 'push'", "github.event_name == 'push'"),
            ("CI_PIPELINE_EVENT == \"push\"", "github.event_name == 'push'"),
            ("CI_PIPELINE_EVENT == 'pull_request'", "github.event_name == 'pull_request'"),
            ("CI_PIPELINE_EVENT == \"pull_request\"", "github.event_name == 'pull_request'"),
            ("DRONE_BUILD_EVENT == 'push'", "github.event_name == 'push'"),
            ("DRONE_BUILD_EVENT == \"push\"", "github.event_name == 'push'"),
            ("DRONE_BUILD_EVENT == 'pull_request'", "github.event_name == 'pull_request'"),
            ("DRONE_BUILD_EVENT == \"pull_request\"", "github.event_name == 'pull_request'"),
            ("DRONE_BUILD_EVENT != 'pull_request'", "github.event_name != 'pull_request'"),
            ("DRONE_BUILD_EVENT != \"pull_request\"", "github.event_name != 'pull_request'"),
            ("DRONE_COMMIT_BRANCH", "github.ref_name"),
            ("DRONE_BRANCH", "github.ref_name"),
            ("CI_COMMIT_BRANCH", "github.ref_name"),
            ("$CIRCLE_BRANCH", "github.ref_name"),
            ("${CIRCLE_BRANCH}", "github.ref_name"),
            ("CIRCLE_BRANCH", "github.ref_name"),
            ("$CIRCLE_TAG", "github.ref_type == 'tag' && github.ref_name"),
            ("${CIRCLE_TAG}", "github.ref_type == 'tag' && github.ref_name"),
            ("CIRCLE_TAG", "github.ref_type == 'tag' && github.ref_name"),
            ("$(params.git-branch)", "github.ref_name"),
            ("$(params.branch)", "github.ref_name"),
            ("$(params.git-revision)", "github.sha"),
            ("$(params.revision)", "github.sha"),
            ("{{workflow.parameters.branch}}", "github.ref_name"),
            ("{{workflow.parameters.git-branch}}", "github.ref_name"),
            ("{{workflow.parameters.revision}}", "github.sha"),
            ("{{workflow.parameters.git-revision}}", "github.sha"),
        ];
        for (k, v) in replacements {
            expr = expr.replace(k, v);
        }
        // Convert double-quoted string literals to single-quoted string literals (GHA expression syntax uses single quotes!)
        expr = expr.replace('"', "'");

        // If the expression still contains `$`, `{{`, `}}`, `=~`, `!~`, or untranslated Azure/Tekton/Argo functions,
        // it would fail actionlint! Flag as partial and omit unsafe raw `if:` expression.
        if expr.contains('$')
            || expr.contains("{{")
            || expr.contains("}}")
            || expr.contains("$(")
            || expr.contains("=~")
            || expr.contains("!~")
            || expr.contains("variables[")
            || expr.starts_with("and(")
            || expr.starts_with("or(")
            || expr.starts_with("eq(")
            || expr.starts_with("ne(")
        {
            return (
                None,
                true,
                Some(format!(
                    "Condition '{}' uses platform-specific variables or functions that cannot be safely expressed in Actions syntax",
                    trimmed
                )),
            );
        }
        // Normalize simple standalone tag check
        if expr == "github.ref_type == 'tag' && github.ref_name" {
            expr = "github.ref_type == 'tag'".to_string();
        }
        return (Some(expr), false, None);
    }

    // Target: Azure DevOps Pipelines (`condition: ...`)
    if target == Platform::AzurePipelines {
        let mut expr = normalize_actions_context(&normalized_input).replace('"', "'");
        let direct: Option<String> = match expr.trim() {
            "always()" => Some("always()".to_string()),
            "failure()" => Some("failed()".to_string()),
            "success()" => Some("succeeded()".to_string()),
            "github.ref == 'refs/heads/main'"
            | "$CI_COMMIT_BRANCH == 'main'"
            | "CI_COMMIT_BRANCH == 'main'"
            | "DRONE_COMMIT_BRANCH == 'main'"
            | "BITBUCKET_BRANCH == 'main'"
            | "$CIRCLE_BRANCH == 'main'"
            | "${CIRCLE_BRANCH} == 'main'"
            | "$(params.git-branch) == 'main'"
            | "{{workflow.parameters.branch}} == 'main'" => {
                Some("and(succeeded(), eq(variables['Build.SourceBranch'], 'refs/heads/main'))".to_string())
            }
            "github.event_name == 'pull_request'"
            | "$CI_PIPELINE_SOURCE == 'merge_request_event'"
            | "DRONE_BUILD_EVENT == 'pull_request'"
            | "CI_PIPELINE_EVENT == 'pull_request'"
            | "BITBUCKET_PR_ID" => {
                Some("and(succeeded(), eq(variables['Build.Reason'], 'PullRequest'))".to_string())
            }
            "github.event_name != 'pull_request'"
            | "$CI_PIPELINE_SOURCE != 'merge_request_event'"
            | "DRONE_BUILD_EVENT != 'pull_request'" => {
                Some("and(succeeded(), ne(variables['Build.Reason'], 'PullRequest'))".to_string())
            }
            "github.ref_type == 'tag'"
            | "$CI_COMMIT_TAG"
            | "$DRONE_TAG"
            | "BITBUCKET_TAG"
            | "$CIRCLE_TAG"
            | "${CIRCLE_TAG}" => {
                Some("and(succeeded(), startsWith(variables['Build.SourceBranch'], 'refs/tags/'))".to_string())
            }
            _ => None,
        };
        if let Some(d) = direct {
            return (Some(d), false, None);
        }
        // Handle `<branch_var> == '<name>'`
        for prefix in [
            "github.ref_name == '",
            "$CI_COMMIT_BRANCH == '",
            "CI_COMMIT_BRANCH == '",
            "DRONE_COMMIT_BRANCH == '",
            "BITBUCKET_BRANCH == '",
            "$CIRCLE_BRANCH == '",
            "${CIRCLE_BRANCH} == '",
            "$(params.git-branch) == '",
            "{{workflow.parameters.branch}} == '",
        ] {
            if let Some(rest) = expr.strip_prefix(prefix).and_then(|s| s.strip_suffix('\'')) {
                return (
                    Some(format!(
                        "and(succeeded(), eq(variables['Build.SourceBranchName'], '{}'))",
                        rest
                    )),
                    false,
                    None,
                );
            }
        }
        // Handle `github.ref == 'refs/heads/<name>'`
        if let Some(rest) = expr
            .strip_prefix("github.ref == '")
            .and_then(|s| s.strip_suffix('\''))
        {
            return (
                Some(format!(
                    "and(succeeded(), eq(variables['Build.SourceBranch'], '{}'))",
                    rest
                )),
                false,
                None,
            );
        }
        expr = expr.trim().to_string();
        return (
            None,
            true,
            Some(format!(
                "Condition '{}' requires manual translation to Azure Pipelines expression syntax",
                expr
            )),
        );
    }

    // Target: GitLab CI (`rules: - if: ...`)
    if target == Platform::GitlabCi {
        let mut expr = normalize_actions_context(&normalized_input);
        let replacements: &[(&str, &str)] = &[
            ("github.ref == 'refs/heads/main'", "$CI_COMMIT_BRANCH == \"main\""),
            ("github.ref == \"refs/heads/main\"", "$CI_COMMIT_BRANCH == \"main\""),
            ("github.ref_name", "$CI_COMMIT_REF_NAME"),
            ("github.ref_type == 'tag'", "$CI_COMMIT_TAG"),
            ("github.event_name == 'pull_request'", "$CI_PIPELINE_SOURCE == \"merge_request_event\""),
            ("github.event_name == 'push'", "$CI_PIPELINE_SOURCE == \"push\""),
            ("github.event_name == 'schedule'", "$CI_PIPELINE_SOURCE == \"schedule\""),
            ("github.event_name == 'workflow_dispatch'", "$CI_PIPELINE_SOURCE == \"web\""),
            ("github.event_name != 'pull_request'", "$CI_PIPELINE_SOURCE != \"merge_request_event\""),
            ("github.ref", "$CI_COMMIT_REF_NAME"),
            ("github.repository", "$CI_PROJECT_PATH"),
            ("github.actor", "$GITLAB_USER_LOGIN"),
            ("CI_PIPELINE_EVENT == 'push'", "$CI_PIPELINE_SOURCE == \"push\""),
            ("CI_PIPELINE_EVENT == 'pull_request'", "$CI_PIPELINE_SOURCE == \"merge_request_event\""),
            ("DRONE_BUILD_EVENT == 'push'", "$CI_PIPELINE_SOURCE == \"push\""),
            ("DRONE_BUILD_EVENT == 'pull_request'", "$CI_PIPELINE_SOURCE == \"merge_request_event\""),
            ("DRONE_BUILD_EVENT != 'pull_request'", "$CI_PIPELINE_SOURCE != \"merge_request_event\""),
            ("$DRONE_TAG", "$CI_COMMIT_TAG"),
            ("DRONE_COMMIT_BRANCH", "$CI_COMMIT_BRANCH"),
            ("DRONE_BRANCH", "$CI_COMMIT_BRANCH"),
            ("$BITBUCKET_BRANCH", "$CI_COMMIT_BRANCH"),
            ("BITBUCKET_BRANCH", "$CI_COMMIT_BRANCH"),
            ("$BITBUCKET_TAG", "$CI_COMMIT_TAG"),
            ("BITBUCKET_TAG", "$CI_COMMIT_TAG"),
            ("BITBUCKET_PR_ID", "$CI_PIPELINE_SOURCE == \"merge_request_event\""),
            ("$CIRCLE_BRANCH", "$CI_COMMIT_BRANCH"),
            ("${CIRCLE_BRANCH}", "$CI_COMMIT_BRANCH"),
            ("$CIRCLE_TAG", "$CI_COMMIT_TAG"),
            ("${CIRCLE_TAG}", "$CI_COMMIT_TAG"),
            ("$(params.git-branch)", "$CI_COMMIT_BRANCH"),
            ("$(params.branch)", "$CI_COMMIT_BRANCH"),
            ("$(params.git-revision)", "$CI_COMMIT_SHA"),
            ("{{workflow.parameters.branch}}", "$CI_COMMIT_BRANCH"),
            ("{{workflow.parameters.git-branch}}", "$CI_COMMIT_BRANCH"),
            ("{{workflow.parameters.revision}}", "$CI_COMMIT_SHA"),
        ];
        for (k, v) in replacements {
            expr = expr.replace(k, v);
        }
        if source == Platform::WoodpeckerCi && !expr.contains("$CI_COMMIT_BRANCH") {
            expr = expr.replace("CI_COMMIT_BRANCH", "$CI_COMMIT_BRANCH");
        }
        expr = expr.replace('\'', "\"");
        if expr.contains("github.")
            || expr.contains("gitea.")
            || expr.contains("needs.")
            || expr.contains("variables[")
            || expr.contains("{{")
            || expr.contains("$(")
            || expr.contains("startsWith(")
            || expr.contains("contains(")
            || expr.contains("hashFiles(")
            || expr.contains("fromJSON(")
            || expr.contains("always()")
            || expr.contains("failure()")
            || expr.contains("success()")
        {
            return (
                None,
                true,
                Some(format!(
                    "Condition '{}' contains platform-specific functions/contexts that require manual GitLab rules authoring",
                    trimmed
                )),
            );
        }
        return (Some(expr), false, None);
    }

    // Target: Woodpecker CI / Drone CI (uses structured `when:` — complex expressions flagged as partial)
    if matches!(target, Platform::WoodpeckerCi | Platform::DroneCi) {
        let is_complex = normalized_input.contains("hashFiles(")
            || normalized_input.contains("fromJSON(")
            || normalized_input.contains("needs.")
            || normalized_input.contains("=~")
            || normalized_input.contains("variables[");
        return (
            Some(normalize_actions_context(&normalized_input)),
            is_complex,
            if is_complex {
                Some(format!(
                    "Condition '{}' cannot be directly translated to {} 'when' filters",
                    trimmed,
                    target.display_name()
                ))
            } else {
                None
            },
        );
    }

    (Some(normalize_actions_context(&normalized_input)), false, None)
}

pub fn make_expr_diagnostic(
    reason: &str,
    source_path: String,
    source_line: Option<usize>,
) -> Diagnostic {
    Diagnostic {
        code: "PL-EXPR-COMPLEX".to_string(),
        severity: Severity::Warning,
        status: FeatureStatus::Partial,
        feature: "expressions".to_string(),
        source_line,
        source_path,
        message_en: format!("{}.", reason),
        message_de: format!(
            "Komplexer Ausdruck kann nicht verlustfrei übersetzt werden ({}).",
            reason
        ),
        manual_step_en:
            "Review and adapt the condition or expression using native target platform variables and operators."
                .to_string(),
        manual_step_de:
            "Prüfen und passen Sie die Bedingung oder den Ausdruck mit nativen Variablen und Operatoren der Zielplattform an."
                .to_string(),
    }
}
