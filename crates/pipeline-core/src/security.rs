use std::collections::{HashMap, HashSet};

use crate::ir::{PinState, PipelineIr, StepKind, Trigger};
use crate::model::{ConvertOptions, Diagnostic, FeatureStatus, Platform, Severity};
use crate::yaml_safe::LineIndex;

pub fn analyze_security_and_governance(
    ir: &PipelineIr,
    target: Platform,
    options: &ConvertOptions,
    line_index: &LineIndex,
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();

    // 1. DAG cycle detection
    detect_dag_cycles(ir, &mut diags);

    // 2. Token permissions loss
    check_permissions(ir, target, line_index, &mut diags);

    // 3. Approval gates & protected environments
    check_approval_gates(ir, target, &mut diags);

    // 4. Supply-chain pinning (Actions SHA pins, mutable tags, container image digests)
    check_supply_chain_pins(ir, target, options, &mut diags);

    // 5. Includes & reusable workflows (never fetched remotely)
    check_includes(ir, target, &mut diags);

    // 6. Concurrency differences
    check_concurrency(ir, target, line_index, &mut diags);

    // 7. Platform-specific Actions/Plugins portability
    check_plugins_and_actions(ir, target, &mut diags);

    diags
}

fn detect_dag_cycles(ir: &PipelineIr, diags: &mut Vec<Diagnostic>) {
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    let job_ids: HashSet<&str> = ir.jobs.iter().map(|j| j.id.as_str()).collect();

    for job in &ir.jobs {
        let deps: Vec<&str> = job
            .needs
            .iter()
            .filter(|d| job_ids.contains(d.as_str()))
            .map(|d| d.as_str())
            .collect();
        adj.insert(job.id.as_str(), deps);
    }

    // 0 = unvisited, 1 = visiting, 2 = visited
    let mut state: HashMap<&str, u8> = HashMap::new();

    fn dfs<'a>(
        node: &'a str,
        adj: &HashMap<&'a str, Vec<&'a str>>,
        state: &mut HashMap<&'a str, u8>,
        stack: &mut Vec<&'a str>,
    ) -> Option<Vec<String>> {
        state.insert(node, 1);
        stack.push(node);
        if let Some(neighbors) = adj.get(node) {
            for &next in neighbors {
                match state.get(next).copied().unwrap_or(0) {
                    1 => {
                        let pos = stack.iter().position(|&n| n == next).unwrap_or(0);
                        let mut cycle: Vec<String> =
                            stack[pos..].iter().map(|s| s.to_string()).collect();
                        cycle.push(next.to_string());
                        return Some(cycle);
                    }
                    0 => {
                        if let Some(cycle) = dfs(next, adj, state, stack) {
                            return Some(cycle);
                        }
                    }
                    _ => {}
                }
            }
        }
        stack.pop();
        state.insert(node, 2);
        None
    }

    for job in &ir.jobs {
        if state.get(job.id.as_str()).copied().unwrap_or(0) == 0 {
            let mut stack = Vec::new();
            if let Some(cycle) = dfs(job.id.as_str(), &adj, &mut state, &mut stack) {
                let chain = cycle.join(" -> ");
                diags.push(Diagnostic {
                    code: "PL-DAG-CYCLE".to_string(),
                    severity: Severity::Blocker,
                    status: FeatureStatus::Blocked,
                    feature: "dag".to_string(),
                    source_line: job.source_line,
                    source_path: format!("jobs.{}.needs", job.id),
                    message_en: format!(
                        "Cyclic job dependency detected in pipeline DAG: {}.",
                        chain
                    ),
                    message_de: format!(
                        "Zyklische Job-Abhängigkeit im Pipeline-DAG erkannt: {}.",
                        chain
                    ),
                    manual_step_en:
                        "Break the dependency cycle in 'needs'/'depends_on' so the job graph forms a valid DAG."
                            .to_string(),
                    manual_step_de:
                        "Brechen Sie den Abhängigkeitszyklus in 'needs'/'depends_on' auf, damit der Job-Graph ein gültiger DAG ist."
                            .to_string(),
                });
                break;
            }
        }
    }
}

fn check_permissions(
    ir: &PipelineIr,
    target: Platform,
    line_index: &LineIndex,
    diags: &mut Vec<Diagnostic>,
) {
    let mut perm_entries: Vec<(String, String, Option<usize>)> = Vec::new();

    if let Some(ref p) = ir.permissions {
        perm_entries.push((
            "permissions".to_string(),
            p.describe_scopes(),
            line_index.find_key("permissions", 1),
        ));
    }
    for job in &ir.jobs {
        if let Some(ref p) = job.permissions {
            perm_entries.push((
                format!("jobs.{}.permissions", job.id),
                p.describe_scopes(),
                line_index
                    .find_key("permissions", job.source_line.unwrap_or(1))
                    .or(job.source_line),
            ));
        }
    }

    if perm_entries.is_empty() || ir.source_platform == target {
        return;
    }

    if !target.supports_granular_token_permissions() {
        let (manual_en, manual_de) = match target {
            Platform::GitlabCi => (
                "Configure GitLab CI/CD Job Token Scope (Settings > CI/CD > Token Access), use scoped Project Access Tokens, and declare 'id_tokens:' explicitly for OIDC workloads.",
                "Konfigurieren Sie den GitLab CI/CD Job Token Scope (Settings > CI/CD > Token Access), nutzen Sie eng begrenzte Project Access Tokens und deklarieren Sie 'id_tokens:' explizit für OIDC-Workloads.",
            ),
            Platform::WoodpeckerCi => (
                "Restrict repository Forge token scopes and isolate privileged credentials into dedicated Woodpecker repository/org secrets with explicit event filters.",
                "Schränken Sie die Forge-Token-Berechtigungen ein und isolieren Sie privilegierte Zugangsdaten in dedizierten Woodpecker-Secrets mit expliziten Event-Filtern.",
            ),
            Platform::DroneCi => (
                "Restrict repository Git forge token scopes and isolate privileged credentials in Drone encrypted repository/organization secrets with explicit event/branch rules.",
                "Schränken Sie die Git-Forge-Token-Berechtigungen ein und isolieren Sie privilegierte Zugangsdaten in verschlüsselten Drone-Repository- oder Organisations-Secrets mit expliziten Event- und Branch-Regeln.",
            ),
            Platform::JenkinsDeclarative => (
                "Configure Jenkins Folder-level RBAC, scope credentials to specific folders/jobs via the Credentials Binding plugin, and avoid global admin tokens.",
                "Konfigurieren Sie Jenkins Folder-basiertes RBAC, beschränken Sie Zugangsdaten über das Credentials-Binding-Plugin auf spezifische Ordner/Jobs und vermeiden Sie globale Admin-Tokens.",
            ),
            Platform::AzurePipelines => (
                "Restrict Azure DevOps job authorization scope (Project Settings > Pipelines > Settings), keep 'persistCredentials: false' on checkout, and restrict Service Connection / Variable Group pipeline permissions.",
                "Beschränken Sie den Azure-DevOps-Job-Authorization-Scope (Project Settings > Pipelines > Settings), belassen Sie 'persistCredentials: false' beim Checkout und beschränken Sie Service-Connection- sowie Variable-Group-Berechtigungen.",
            ),
            Platform::BitbucketPipelines => (
                "Enable Bitbucket Pipelines 'oidc: true' where cloud OIDC is supported, isolate secrets into scoped Deployment/Repository Variables, and restrict workspace App Passwords or Access Tokens.",
                "Aktivieren Sie Bitbucket Pipelines 'oidc: true' wo Cloud-OIDC unterstützt wird, isolieren Sie Secrets in eng begrenzten Deployment-/Repository-Variablen und beschränken Sie Workspace-Access-Tokens.",
            ),
            Platform::CircleCi => (
                "Use CircleCI OIDC v2 tokens ($CIRCLE_OIDC_TOKEN_V2) with strict cloud trust policies, isolate credentials into Restricted Contexts bound to specific security groups, and restrict project API tokens.",
                "Nutzen Sie CircleCI-OIDC-v2-Tokens ($CIRCLE_OIDC_TOKEN_V2) mit strikten Cloud-Trust-Policies, isolieren Sie Zugangsdaten in Restricted Contexts für autorisierte Sicherheitsgruppen und beschränken Sie Projekt-API-Tokens.",
            ),
            Platform::Tekton => (
                "Bind a dedicated least-privilege Kubernetes ServiceAccount with narrow RBAC Roles to the Tekton PipelineRun, use Workload Identity / OIDC federation, and restrict cluster-level Secret access.",
                "Binden Sie einen dedizierten Kubernetes-ServiceAccount nach dem Least-Privilege-Prinzip mit eng begrenzten RBAC-Rollen an den Tekton-PipelineRun, nutzen Sie Workload-Identity/OIDC und beschränken Sie Cluster-Secret-Zugriffe.",
            ),
            Platform::ArgoWorkflows => (
                "Assign a dedicated least-privilege Kubernetes ServiceAccount (`spec.serviceAccountName`) with narrow RBAC Roles to the Argo Workflow, disable automounting unused tokens, and use OIDC / Workload Identity.",
                "Weisen Sie dem Argo-Workflow einen dedizierten Least-Privilege-Kubernetes-ServiceAccount (`spec.serviceAccountName`) mit eng begrenzten RBAC-Rollen zu, deaktivieren Sie ungenutzte Token-Mounts und nutzen Sie OIDC/Workload-Identity.",
            ),
            _ => ("", ""),
        };

        for (path, scopes, line) in perm_entries {
            diags.push(Diagnostic {
                code: "PL-SEC-PERMISSIONS-LOSS".to_string(),
                severity: Severity::Blocker,
                status: FeatureStatus::Blocked,
                feature: "permissions".to_string(),
                source_line: line,
                source_path: path,
                message_en: format!(
                    "Granular token permissions ({}) cannot be enforced natively in {} YAML; least-privilege token scoping would be lost without manual platform configuration.",
                    scopes,
                    target.display_name()
                ),
                message_de: format!(
                    "Granulare Token-Berechtigungen ({}) können im {}-YAML nicht nativ erzwungen werden; das Least-Privilege-Scoping ginge ohne manuelle Plattform-Konfiguration verloren.",
                    scopes,
                    target.display_name()
                ),
                manual_step_en: manual_en.to_string(),
                manual_step_de: manual_de.to_string(),
            });
        }
    } else if matches!(
        ir.source_platform,
        Platform::GithubActions | Platform::BitbucketPipelines
    ) && matches!(target, Platform::ForgejoActions | Platform::GiteaActions)
    {
        // Check for OIDC id-token: write difference on Forgejo / Gitea
        for (path, scopes, line) in perm_entries {
            if scopes.contains("id-token") {
                diags.push(Diagnostic {
                    code: "PL-SEC-OIDC-DIFF".to_string(),
                    severity: Severity::Warning,
                    status: FeatureStatus::EquivalentWithConditions,
                    feature: "permissions".to_string(),
                    source_line: line,
                    source_path: path,
                    message_en: format!(
                        "Workflow requests 'id-token' OIDC permission; verify {} instance OIDC support and trust-policy issuer URL.",
                        target.display_name()
                    ),
                    message_de: format!(
                        "Der Workflow verlangt die OIDC-Berechtigung 'id-token'; prüfen Sie die OIDC-Unterstützung und Issuer-URL Ihrer {}-Instanz.",
                        target.display_name()
                    ),
                    manual_step_en: format!(
                        "Verify {} OIDC token support or replace OIDC login with short-lived scoped credentials.",
                        target.display_name()
                    ),
                    manual_step_de: format!(
                        "Prüfen Sie die OIDC-Token-Unterstützung von {} oder ersetzen Sie den OIDC-Login durch kurzlebige, eng begrenzte Zugangsdaten.",
                        target.display_name()
                    ),
                });
            }
        }
    }
}

fn check_approval_gates(ir: &PipelineIr, target: Platform, diags: &mut Vec<Diagnostic>) {
    let mut emitted_any = false;

    for job in &ir.jobs {
        if job.environment.is_none() && !job.manual_approval {
            continue;
        }
        emitted_any = true;
        let env_label = job
            .environment
            .as_ref()
            .map(|e| e.name.as_str())
            .unwrap_or("manual-gate");
        let line = job
            .environment
            .as_ref()
            .and_then(|e| e.source_line)
            .or(job.source_line);

        let (manual_en, manual_de) = match target {
            Platform::GithubActions => (
                format!(
                    "In GitHub Repository Settings > Environments > '{}', enable 'Required reviewers' and restrict deployment branches before activating this workflow.",
                    env_label
                ),
                format!(
                    "Aktivieren Sie unter GitHub Repository Settings > Environments > '{}' zwingend 'Required reviewers' und beschränken Sie die Deployment-Branches vor Aktivierung dieses Workflows.",
                    env_label
                ),
            ),
            Platform::ForgejoActions => (
                format!(
                    "Configure deployment protection and manual approval rules in Forgejo for environment '{}' and restrict runner/secret access before running deployments.",
                    env_label
                ),
                format!(
                    "Konfigurieren Sie Deployment-Schutz und manuelle Freigaberegeln in Forgejo für die Umgebung '{}' und beschränken Sie Runner- sowie Secret-Zugriffe vor Deployments.",
                    env_label
                ),
            ),
            Platform::GiteaActions => (
                format!(
                    "Configure deployment environment protection and manual approval rules in Gitea for environment '{}' and restrict runner/secret access before running deployments.",
                    env_label
                ),
                format!(
                    "Konfigurieren Sie Deployment-Umgebungsschutz und manuelle Freigaberegeln in Gitea für die Umgebung '{}' und beschränken Sie Runner- sowie Secret-Zugriffe vor Deployments.",
                    env_label
                ),
            ),
            Platform::GitlabCi => (
                format!(
                    "In GitLab Settings > CI/CD > Protected Environments, protect environment '{}' with required approval rules and allowed deployers.",
                    env_label
                ),
                format!(
                    "Schützen Sie die Umgebung '{}' unter GitLab Settings > CI/CD > Protected Environments mit erforderlichen Freigaberegeln und autorisierten Deployern.",
                    env_label
                ),
            ),
            Platform::WoodpeckerCi => (
                format!(
                    "Enable Woodpecker CI pipeline approval ('Gated' repository setting) and restrict deployment event triggers for environment '{}' before production use.",
                    env_label
                ),
                format!(
                    "Aktivieren Sie die Woodpecker-CI-Freigabe ('Gated' Repository-Einstellung) und beschränken Sie Deployment-Event-Trigger für die Umgebung '{}' vor dem Produktiveinsatz.",
                    env_label
                ),
            ),
            Platform::DroneCi => (
                format!(
                    "Restrict Drone CI 'promote' deployment permissions to authorized maintainers, protect repository secrets from pull requests, and enforce manual promotion review for environment '{}'.",
                    env_label
                ),
                format!(
                    "Beschränken Sie Drone-CI-'promote'-Deployment-Berechtigungen auf autorisierte Maintainer, schützen Sie Repository-Secrets vor Pull-Requests und erzwingen Sie eine manuelle Promotion-Freigabe für die Umgebung '{}'.",
                    env_label
                ),
            ),
            Platform::JenkinsDeclarative => (
                format!(
                    "Configure the Jenkins 'input' step for '{}' with an explicit 'submitter' RBAC group and Jenkins Authorization Matrix permissions before production deployments.",
                    env_label
                ),
                format!(
                    "Konfigurieren Sie den Jenkins-'input'-Schritt für '{}' mit einer expliziten 'submitter'-RBAC-Gruppe und Jenkins-Authorization-Matrix-Berechtigungen vor Produktiv-Deployments.",
                    env_label
                ),
            ),
            Platform::AzurePipelines => (
                format!(
                    "In Azure DevOps Pipelines > Environments > '{}' > Approvals and checks, require explicit approvers and branch control checks before enabling deployments.",
                    env_label
                ),
                format!(
                    "Aktivieren Sie unter Azure DevOps Pipelines > Environments > '{}' > Approvals and checks zwingend manuelle Freigaben und Branch-Kontrollen vor dem Produktiveinsatz.",
                    env_label
                ),
            ),
            Platform::BitbucketPipelines => (
                format!(
                    "In Bitbucket Repository Settings > Deployments > '{}', restrict deployment permissions to authorized admins/branches and require manual trigger approval.",
                    env_label
                ),
                format!(
                    "Beschränken Sie unter Bitbucket Repository Settings > Deployments > '{}' die Deployment-Berechtigungen auf autorisierte Admins/Branches und erzwingen Sie manuelle Freigaben.",
                    env_label
                ),
            ),
            Platform::CircleCi => (
                format!(
                    "Bind the CircleCI 'type: approval' job for '{}' to a Restricted Context limited to authorized security groups and enable branch restrictions.",
                    env_label
                ),
                format!(
                    "Verknüpfen Sie den CircleCI-'type: approval'-Job für '{}' mit einem Restricted Context für autorisierte Sicherheitsgruppen und aktivieren Sie Branch-Beschränkungen.",
                    env_label
                ),
            ),
            Platform::Tekton => (
                format!(
                    "Tekton Pipelines YAML has no built-in reviewer approval gate for '{}'; integrate Tekton CustomRun/ApprovalTask (e.g. Manual Approval Gate controller) with Kubernetes RBAC before production deployments.",
                    env_label
                ),
                format!(
                    "Tekton-Pipelines-YAML besitzt kein eingebautes Reviewer-Approval-Gate für '{}'; binden Sie einen Tekton-CustomRun/ApprovalTask mit Kubernetes-RBAC vor Produktiv-Deployments ein.",
                    env_label
                ),
            ),
            Platform::ArgoWorkflows => (
                format!(
                    "Restrict Kubernetes RBAC 'workflows/resume' permissions for the Argo 'suspend: {{}}' approval gate on '{}' to authorized reviewers before production deployments.",
                    env_label
                ),
                format!(
                    "Beschränken Sie Kubernetes-RBAC-'workflows/resume'-Berechtigungen für das Argo-'suspend: {{}}'-Approval-Gate von '{}' auf autorisierte Reviewer vor Produktiv-Deployments.",
                    env_label
                ),
            ),
        };

        diags.push(Diagnostic {
            code: "PL-SEC-APPROVAL-GATE".to_string(),
            severity: Severity::Blocker,
            status: FeatureStatus::Blocked,
            feature: "approval_gates".to_string(),
            source_line: line,
            source_path: format!("jobs.{}.environment", job.id),
            message_en: format!(
                "Job '{}' uses a deployment environment / manual approval gate ('{}'). Target {} YAML alone cannot guarantee required-reviewer or protected-environment enforcement.",
                job.id,
                env_label,
                target.display_name()
            ),
            message_de: format!(
                "Job '{}' nutzt eine Deployment-Umgebung bzw. ein manuelles Approval-Gate ('{}'). Das {}-YAML allein kann erforderliche Reviewer oder geschützte Umgebungen nicht garantieren.",
                job.id,
                env_label,
                target.display_name()
            ),
            manual_step_en: manual_en,
            manual_step_de: manual_de,
        });
    }

    if !emitted_any {
        for trig in &ir.triggers {
            if let Trigger::Deployment { environments } = trig {
                let env_label = environments
                    .first()
                    .map(|s| s.as_str())
                    .unwrap_or("production");
                diags.push(Diagnostic {
                    code: "PL-SEC-APPROVAL-GATE".to_string(),
                    severity: Severity::Blocker,
                    status: FeatureStatus::Blocked,
                    feature: "approval_gates".to_string(),
                    source_line: Some(1),
                    source_path: "triggers.deployment".to_string(),
                    message_en: format!(
                        "Pipeline uses deployment trigger ('{}'). Protected-environment approval rules must be configured manually in {}.",
                        env_label,
                        target.display_name()
                    ),
                    message_de: format!(
                        "Die Pipeline nutzt einen Deployment-Trigger ('{}'). Freigaberegeln für geschützte Umgebungen müssen manuell in {} konfiguriert werden.",
                        env_label,
                        target.display_name()
                    ),
                    manual_step_en: format!(
                        "Configure required reviewers and protected deployment rules for '{}' in {} settings before enabling.",
                        env_label,
                        target.display_name()
                    ),
                    manual_step_de: format!(
                        "Konfigurieren Sie erforderliche Reviewer und geschützte Deployment-Regeln für '{}' in den {}-Einstellungen vor der Aktivierung.",
                        env_label,
                        target.display_name()
                    ),
                });
            }
        }
    }
}

fn check_supply_chain_pins(
    ir: &PipelineIr,
    target: Platform,
    options: &ConvertOptions,
    diags: &mut Vec<Diagnostic>,
) {
    let strict = options.strict_supply_chain_pins;

    for job in &ir.jobs {
        // Check job container image pinning
        if let Some(ref img) = job.container_image {
            check_image_pin(
                img,
                format!("jobs.{}.image", job.id),
                job.source_line,
                strict,
                diags,
            );
        }

        for (s_idx, step) in job.steps.iter().enumerate() {
            let step_path = format!("jobs.{}.steps[{}]", job.id, s_idx);
            match &step.kind {
                StepKind::Action {
                    reference,
                    pin_state,
                    ..
                } => {
                    evaluate_action_pin(
                        reference,
                        pin_state,
                        target,
                        strict,
                        step_path,
                        step.source_line,
                        diags,
                    );
                }
                StepKind::Checkout {
                    raw_ref: Some(reference),
                    pin_state: Some(pin_state),
                    ..
                } => {
                    evaluate_action_pin(
                        reference,
                        pin_state,
                        target,
                        strict,
                        step_path,
                        step.source_line,
                        diags,
                    );
                }
                StepKind::Plugin { image, .. } => {
                    check_image_pin(image, step_path, step.source_line, strict, diags);
                }
                _ => {}
            }
        }
    }
}

fn evaluate_action_pin(
    reference: &str,
    pin_state: &PinState,
    target: Platform,
    strict: bool,
    source_path: String,
    source_line: Option<usize>,
    diags: &mut Vec<Diagnostic>,
) {
    match pin_state {
        PinState::CommitSha(_) => {
            if !target.supports_actions_syntax() {
                diags.push(Diagnostic {
                    code: "PL-SEC-SUPPLY-CHAIN-PIN".to_string(),
                    severity: if strict {
                        Severity::Blocker
                    } else {
                        Severity::Warning
                    },
                    status: if strict {
                        FeatureStatus::Blocked
                    } else {
                        FeatureStatus::EquivalentWithConditions
                    },
                    feature: "supply_chain_pinning".to_string(),
                    source_line,
                    source_path,
                    message_en: format!(
                        "Commit-SHA-pinned Action '{}' cannot execute natively on {}; pin the replacement container image using an immutable SHA-256 digest.",
                        reference,
                        target.display_name()
                    ),
                    message_de: format!(
                        "Die per Commit-SHA gepinnte Action '{}' kann auf {} nicht nativ ausgeführt werden; pinnen Sie das Ersatz-Container-Image mit einem unveränderlichen SHA-256-Digest.",
                        reference,
                        target.display_name()
                    ),
                    manual_step_en:
                        "Pin the target container image by immutable digest (for example 'image: repo/tool:1.2.3@sha256:<64-hex-digest>') to preserve supply-chain integrity."
                            .to_string(),
                    manual_step_de:
                        "Pinnen Sie das Ziel-Container-Image per unveränderlichem Digest (z. B. 'image: repo/tool:1.2.3@sha256:<64-Hex-Digest>'), um die Supply-Chain-Integrität zu erhalten."
                            .to_string(),
                });
            }
        }
        PinState::MutableTag(tag) => {
            diags.push(Diagnostic {
                code: "PL-SEC-SUPPLY-CHAIN-PIN".to_string(),
                severity: if strict {
                    Severity::Blocker
                } else {
                    Severity::Warning
                },
                status: if strict {
                    FeatureStatus::Blocked
                } else {
                    FeatureStatus::EquivalentWithConditions
                },
                feature: "supply_chain_pinning".to_string(),
                source_line,
                source_path,
                message_en: format!(
                    "Action '{}' is pinned to mutable tag '@{}' instead of an immutable 40-character commit SHA.",
                    reference, tag
                ),
                message_de: format!(
                    "Action '{}' ist auf den veränderlichen Tag '@{}' statt auf einen unveränderlichen 40-stelligen Commit-SHA gepinnt.",
                    reference, tag
                ),
                manual_step_en: if target.supports_actions_syntax() {
                    format!(
                        "Pin '{}' to a full 40-character commit SHA (e.g. 'owner/repo@<40-hex-sha> # {}').",
                        reference, tag
                    )
                } else {
                    "Replace with a container image pinned by immutable '@sha256:<digest>'.".to_string()
                },
                manual_step_de: if target.supports_actions_syntax() {
                    format!(
                        "Pinnen Sie '{}' auf einen vollständigen 40-stelligen Commit-SHA (z. B. 'owner/repo@<40-Hex-SHA> # {}').",
                        reference, tag
                    )
                } else {
                    "Ersetzen Sie den Schritt durch ein Container-Image mit unveränderlichem '@sha256:<Digest>'.".to_string()
                },
            });
        }
        PinState::BranchOrUnpinned(rev) => {
            let rev_disp = if rev.is_empty() { "none" } else { rev.as_str() };
            diags.push(Diagnostic {
                code: "PL-SEC-SUPPLY-CHAIN-PIN".to_string(),
                severity: if strict {
                    Severity::Blocker
                } else {
                    Severity::Warning
                },
                status: if strict {
                    FeatureStatus::Blocked
                } else {
                    FeatureStatus::Partial
                },
                feature: "supply_chain_pinning".to_string(),
                source_line,
                source_path,
                message_en: format!(
                    "Unpinned or branch-tracking Action '{}' (ref: '{}') poses a supply-chain integrity risk.",
                    reference, rev_disp
                ),
                message_de: format!(
                    "Ungepinnte oder Branch-verfolgende Action '{}' (Ref: '{}') stellt ein Supply-Chain-Integritätsrisiko dar.",
                    reference, rev_disp
                ),
                manual_step_en:
                    "Pin the Action to a verified 40-character commit SHA or an immutable container image '@sha256:<digest>'."
                        .to_string(),
                manual_step_de:
                    "Pinnen Sie die Action auf einen verifizierten 40-stelligen Commit-SHA oder ein unveränderliches Container-Image '@sha256:<Digest>'."
                        .to_string(),
            });
        }
        PinState::LocalOrDocker(_) => {}
    }
}

fn check_image_pin(
    image: &str,
    source_path: String,
    source_line: Option<usize>,
    strict: bool,
    diags: &mut Vec<Diagnostic>,
) {
    let trimmed = image.trim();
    if trimmed.is_empty() || trimmed.contains("${") || trimmed.contains('$') {
        return;
    }
    let has_digest = trimmed.contains("@sha256:");
    let is_latest = trimmed.ends_with(":latest") || !trimmed.contains(':');

    if is_latest || (strict && !has_digest) {
        diags.push(Diagnostic {
            code: "PL-SEC-SUPPLY-CHAIN-PIN".to_string(),
            severity: if strict {
                Severity::Blocker
            } else {
                Severity::Warning
            },
            status: if strict {
                FeatureStatus::Blocked
            } else {
                FeatureStatus::EquivalentWithConditions
            },
            feature: "supply_chain_pinning".to_string(),
            source_line,
            source_path,
            message_en: format!(
                "Container image '{}' is not pinned to an immutable '@sha256:<digest>'.",
                trimmed
            ),
            message_de: format!(
                "Container-Image '{}' ist nicht auf einen unveränderlichen '@sha256:<Digest>' gepinnt.",
                trimmed
            ),
            manual_step_en: format!(
                "Pin '{}' with its verified SHA-256 manifest digest (e.g. '{}@sha256:<digest>').",
                trimmed, trimmed
            ),
            manual_step_de: format!(
                "Pinnen Sie '{}' mit dem verifizierten SHA-256-Manifest-Digest (z. B. '{}@sha256:<Digest>').",
                trimmed, trimmed
            ),
        });
    }
}

fn check_includes(ir: &PipelineIr, target: Platform, diags: &mut Vec<Diagnostic>) {
    for inc in &ir.includes {
        let same_family =
            ir.source_platform.supports_actions_syntax() && target.supports_actions_syntax();
        let status = if same_family && inc.kind == "reusable_workflow" {
            FeatureStatus::Partial
        } else {
            FeatureStatus::Unsupported
        };
        diags.push(Diagnostic {
            code: "PL-INC-UNRESOLVED".to_string(),
            severity: Severity::Warning,
            status,
            feature: "includes".to_string(),
            source_line: inc.source_line,
            source_path: inc.source_path.clone(),
            message_en: format!(
                "External include / reusable workflow ({}: '{}') is never fetched remotely and must be migrated separately.",
                inc.kind, inc.reference
            ),
            message_de: format!(
                "Externes Include / wiederverwendbarer Workflow ({}: '{}') wird niemals remote nachgeladen und muss separat migriert werden.",
                inc.kind, inc.reference
            ),
            manual_step_en: format!(
                "Inspect '{}' locally and inline or recreate its jobs using native {} constructs.",
                inc.reference,
                target.display_name()
            ),
            manual_step_de: format!(
                "Prüfen Sie '{}' lokal und integrieren oder erstellen Sie die enthaltenen Jobs mit nativen {}-Konstrukten neu.",
                inc.reference,
                target.display_name()
            ),
        });
    }
}

fn check_concurrency(
    ir: &PipelineIr,
    target: Platform,
    line_index: &LineIndex,
    diags: &mut Vec<Diagnostic>,
) {
    let has_concurrency =
        ir.concurrency.is_some() || ir.jobs.iter().any(|j| j.concurrency.is_some());
    if !has_concurrency {
        return;
    }

    if matches!(
        target,
        Platform::WoodpeckerCi
            | Platform::DroneCi
            | Platform::BitbucketPipelines
            | Platform::Tekton
    ) {
        diags.push(Diagnostic {
            code: "PL-CONCURRENCY-UNSUPPORTED".to_string(),
            severity: Severity::Warning,
            status: FeatureStatus::Unsupported,
            feature: "concurrency".to_string(),
            source_line: line_index.find_key("concurrency", 1),
            source_path: "concurrency".to_string(),
            message_en: format!(
                "{} does not support YAML-level dynamic concurrency groups or cancel-in-progress.",
                target.display_name()
            ),
            message_de: format!(
                "{} unterstützt keine YAML-basierten dynamischen Concurrency-Gruppen oder cancel-in-progress.",
                target.display_name()
            ),
            manual_step_en: format!(
                "Configure repository-level concurrency/cancellation settings in {} or guard deployments with an external lock.",
                target.display_name()
            ),
            manual_step_de: format!(
                "Konfigurieren Sie Parallelitäts- und Abbruch-Einstellungen auf Repository-Ebene in {} oder sichern Sie Deployments mit einem externen Lock ab.",
                target.display_name()
            ),
        });
    } else if target == Platform::CircleCi {
        diags.push(Diagnostic {
            code: "PL-CONCURRENCY-DIFF".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "concurrency".to_string(),
            source_line: line_index.find_key("concurrency", 1),
            source_path: "concurrency".to_string(),
            message_en:
                "CircleCI manages redundant workflow cancellation via Project Settings ('Auto-cancel redundant workflows') rather than inline YAML concurrency groups."
                    .to_string(),
            message_de:
                "CircleCI steuert den Abbruch redundanter Workflows über die Projekteinstellungen ('Auto-cancel redundant workflows') statt über Inline-YAML-Concurrency-Gruppen."
                    .to_string(),
            manual_step_en:
                "Enable 'Auto-cancel redundant workflows' in CircleCI Project Settings > Advanced or use CircleCI serial-group/queue controls for deployments."
                    .to_string(),
            manual_step_de:
                "Aktivieren Sie 'Auto-cancel redundant workflows' unter CircleCI Project Settings > Advanced oder nutzen Sie Queue-Regeln für Deployments."
                    .to_string(),
        });
    } else if target == Platform::ArgoWorkflows {
        diags.push(Diagnostic {
            code: "PL-CONCURRENCY-DIFF".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "concurrency".to_string(),
            source_line: line_index.find_key("concurrency", 1),
            source_path: "concurrency".to_string(),
            message_en:
                "Argo Workflows controls concurrency via Kubernetes ConfigMap synchronization mutex/semaphore locks or CronWorkflow 'concurrencyPolicy'."
                    .to_string(),
            message_de:
                "Argo Workflows steuert Parallelität über Kubernetes-ConfigMap-Synchronization-Mutex/Semaphor-Locks oder CronWorkflow 'concurrencyPolicy'."
                    .to_string(),
            manual_step_en:
                "Attach a `synchronization: { mutex: { name: ... } }` block or set `concurrencyPolicy: Forbid`/`Replace` on CronWorkflow specs."
                    .to_string(),
            manual_step_de:
                "Fügen Sie einen `synchronization: { mutex: { name: ... } }`-Block hinzu oder setzen Sie `concurrencyPolicy: Forbid`/`Replace` im CronWorkflow."
                    .to_string(),
        });
    } else if target == Platform::AzurePipelines {
        diags.push(Diagnostic {
            code: "PL-CONCURRENCY-DIFF".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "concurrency".to_string(),
            source_line: line_index.find_key("concurrency", 1),
            source_path: "concurrency".to_string(),
            message_en:
                "Azure DevOps Pipelines controls concurrency via 'lockBehavior: sequential' on stages/environments and 'trigger.batch: true' rather than dynamic concurrency groups."
                    .to_string(),
            message_de:
                "Azure DevOps Pipelines steuert Parallelität über 'lockBehavior: sequential' auf Stages/Environments sowie 'trigger.batch: true' statt über dynamische Concurrency-Gruppen."
                    .to_string(),
            manual_step_en:
                "Add an Exclusive Lock check on the Azure DevOps Environment or enable 'batch: true' on CI triggers to prevent overlapping runs."
                    .to_string(),
            manual_step_de:
                "Fügen Sie einen Exclusive-Lock-Check auf der Azure-DevOps-Umgebung hinzu oder aktivieren Sie 'batch: true' bei CI-Triggern, um überlappende Läufe zu verhindern."
                    .to_string(),
        });
    } else if target == Platform::GitlabCi {
        let wants_cancel = ir
            .concurrency
            .as_ref()
            .map(|c| c.cancel_in_progress)
            .unwrap_or(false)
            || ir
                .jobs
                .iter()
                .any(|j| j.concurrency.as_ref().map(|c| c.cancel_in_progress).unwrap_or(false));
        if wants_cancel {
            diags.push(Diagnostic {
                code: "PL-CONCURRENCY-DIFF".to_string(),
                severity: Severity::Info,
                status: FeatureStatus::EquivalentWithConditions,
                feature: "concurrency".to_string(),
                source_line: line_index.find_key("concurrency", 1),
                source_path: "concurrency".to_string(),
                message_en:
                    "Mapped 'concurrency' to GitLab 'resource_group' and 'interruptible: true'; verify auto-cancel redundant pipelines in GitLab project CI/CD settings."
                        .to_string(),
                message_de:
                    "'concurrency' wurde auf GitLab 'resource_group' und 'interruptible: true' abgebildet; prüfen Sie 'Auto-cancel redundant pipelines' in den GitLab-Projekteinstellungen."
                        .to_string(),
                manual_step_en:
                    "Enable 'Auto-cancel redundant pipelines' under GitLab Settings > CI/CD > General pipelines."
                        .to_string(),
                manual_step_de:
                    "Aktivieren Sie 'Auto-cancel redundant pipelines' unter GitLab Settings > CI/CD > General pipelines."
                        .to_string(),
            });
        }
    } else if target == Platform::JenkinsDeclarative {
        diags.push(Diagnostic {
            code: "PL-CONCURRENCY-DIFF".to_string(),
            severity: Severity::Info,
            status: FeatureStatus::EquivalentWithConditions,
            feature: "concurrency".to_string(),
            source_line: line_index.find_key("concurrency", 1),
            source_path: "concurrency".to_string(),
            message_en:
                "Mapped concurrency settings to Jenkins 'options { disableConcurrentBuilds() }'; Jenkins controls concurrency per job rather than dynamic concurrency groups."
                    .to_string(),
            message_de:
                "Concurrency-Einstellungen wurden auf Jenkins 'options { disableConcurrentBuilds() }' abgebildet; Jenkins steuert Parallelität pro Job statt über dynamische Concurrency-Gruppen."
                    .to_string(),
            manual_step_en:
                "Verify whether 'disableConcurrentBuilds(abortPrevious: true)' or the Lockable Resources plugin is required for your deployment lock semantics."
                    .to_string(),
            manual_step_de:
                "Prüfen Sie, ob 'disableConcurrentBuilds(abortPrevious: true)' oder das Lockable-Resources-Plugin für Ihre Deployment-Lock-Semantik erforderlich ist."
                    .to_string(),
        });
    }
}

fn check_plugins_and_actions(ir: &PipelineIr, target: Platform, diags: &mut Vec<Diagnostic>) {
    for job in &ir.jobs {
        for (s_idx, step) in job.steps.iter().enumerate() {
            let step_path = format!("jobs.{}.steps[{}]", job.id, s_idx);
            match &step.kind {
                StepKind::Action { reference, .. } if !target.supports_actions_syntax() => {
                    diags.push(Diagnostic {
                        code: "PL-ACTION-TRANSLATE".to_string(),
                        severity: Severity::Warning,
                        status: FeatureStatus::Partial,
                        feature: "steps_actions".to_string(),
                        source_line: step.source_line,
                        source_path: step_path,
                        message_en: format!(
                            "Marketplace Action '{}' has no 1-to-1 runtime in {}; emitted an annotated replacement command/step for manual verification.",
                            reference,
                            target.display_name()
                        ),
                        message_de: format!(
                            "Die Marketplace-Action '{}' hat keine 1-zu-1-Laufzeit in {}; es wurde ein annotierter Ersatzschritt zur manuellen Prüfung erzeugt.",
                            reference,
                            target.display_name()
                        ),
                        manual_step_en: format!(
                            "Verify the equivalent CLI tool or container image for '{}' in {}.",
                            reference,
                            target.display_name()
                        ),
                        manual_step_de: format!(
                            "Prüfen Sie das entsprechende CLI-Tool oder Container-Image für '{}' in {}.",
                            reference,
                            target.display_name()
                        ),
                    });
                }
                StepKind::Plugin { image, .. }
                    if (!matches!(target, Platform::WoodpeckerCi | Platform::DroneCi)
                        && !(image.starts_with("azure-task/")
                            && target == Platform::AzurePipelines))
                        || (image.starts_with("azure-task/")
                            && target != Platform::AzurePipelines) =>
                {
                    diags.push(Diagnostic {
                        code: "PL-PLUGIN-TRANSLATE".to_string(),
                        severity: Severity::Warning,
                        status: FeatureStatus::Partial,
                        feature: "steps_plugins".to_string(),
                        source_line: step.source_line,
                        source_path: step_path,
                        message_en: format!(
                            "{} plugin/task '{}' has no 1-to-1 runtime in {}; verify container execution or replace with a native {} step.",
                            ir.source_platform.display_name(),
                            image,
                            target.display_name(),
                            target.display_name()
                        ),
                        message_de: format!(
                            "Das {}-Plugin bzw. der Task '{}' hat keine 1-zu-1-Laufzeit in {}; prüfen Sie die Container-Ausführung oder ersetzen Sie den Schritt durch ein natives {}-Konstrukt.",
                            ir.source_platform.display_name(),
                            image,
                            target.display_name(),
                            target.display_name()
                        ),
                        manual_step_en: format!(
                            "Review converted PLUGIN_* environment variables or replace '{}' with a native {} action/script.",
                            image,
                            target.display_name()
                        ),
                        manual_step_de: format!(
                            "Prüfen Sie die konvertierten PLUGIN_*-Umgebungsvariablen oder ersetzen Sie '{}' durch eine native {}-Action bzw. ein Skript.",
                            image,
                            target.display_name()
                        ),
                    });
                }
                _ => {}
            }
        }
    }
}
