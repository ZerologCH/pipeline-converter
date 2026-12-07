use std::collections::{BTreeMap, BTreeSet};

use crate::ir::{EnvValue, PipelineIr, StepKind};
use crate::model::{Platform, SecretChecklist, SecretChecklistItem};
use crate::secrets;
use crate::validator;

/// Sanitize a secret identifier for safe insertion into `.env.example` and CLI templates.
fn sanitize_secret_identifier(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        "REDACTED_SECRET".to_string()
    } else if trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("SECRET_{}", trimmed)
    } else {
        trimmed
    }
}

fn record_env_secrets(
    env: &indexmap::IndexMap<String, EnvValue>,
    scope_label: &str,
    usage: &mut BTreeMap<String, BTreeSet<String>>,
) {
    for val in env.values() {
        match val {
            EnvValue::SecretRef(name) => {
                let clean = sanitize_secret_identifier(name);
                usage.entry(clean).or_default().insert(scope_label.to_string());
            }
            EnvValue::Expression(expr) | EnvValue::Literal(expr) => {
                let mut refs = BTreeSet::new();
                secrets::extract_gha_secret_refs(expr, &mut refs);
                for r in refs {
                    let clean = sanitize_secret_identifier(&r);
                    usage.entry(clean).or_default().insert(scope_label.to_string());
                }
            }
        }
    }
}

fn target_cli_template(target: Platform, secret_name: &str) -> (String, String, String) {
    let lower = secret_name.to_ascii_lowercase();
    match target {
        Platform::GithubActions => (
            format!("gh secret set {} --body \"${{{}}}\"", secret_name, secret_name),
            format!(
                "Store '{}' under Repository (or Environment) Settings -> Secrets and variables -> Actions.",
                secret_name
            ),
            format!(
                "Speichern Sie '{}' unter Repository- (oder Environment-)Einstellungen -> Secrets and variables -> Actions.",
                secret_name
            ),
        ),
        Platform::GitlabCi => (
            format!(
                "glab variable set {} \"${{{}}}\" --masked --protected",
                secret_name, secret_name
            ),
            format!(
                "Create masked & protected CI/CD variable '{}' in Settings -> CI/CD -> Variables.",
                secret_name
            ),
            format!(
                "Legen Sie die maskierte & geschützte CI/CD-Variable '{}' unter Einstellungen -> CI/CD -> Variablen an.",
                secret_name
            ),
        ),
        Platform::ForgejoActions => (
            format!(
                "# Forgejo UI: Settings -> Actions -> Secrets -> Add '{}' (no value echoed)",
                secret_name
            ),
            format!(
                "Create Actions secret '{}' in Forgejo Repository or Organization Settings -> Actions -> Secrets.",
                secret_name
            ),
            format!(
                "Legen Sie das Actions-Secret '{}' in den Forgejo-Repository- oder Organisations-Einstellungen unter Actions -> Secrets an.",
                secret_name
            ),
        ),
        Platform::GiteaActions => (
            format!(
                "# Gitea UI: Settings -> Actions -> Secrets -> Add '{}' (no value echoed)",
                secret_name
            ),
            format!(
                "Create Actions secret '{}' in Gitea Repository or Organization Settings -> Actions -> Secrets.",
                secret_name
            ),
            format!(
                "Legen Sie das Actions-Secret '{}' in den Gitea-Repository- oder Organisations-Einstellungen unter Actions -> Secrets an.",
                secret_name
            ),
        ),
        Platform::WoodpeckerCi => (
            format!(
                "woodpecker-cli secret add --repository <owner/repo> --name {} --value \"${{{}}}\"",
                lower, secret_name
            ),
            format!(
                "Add Woodpecker secret '{}' (referenced via from_secret: {}) and restrict events/images.",
                lower, lower
            ),
            format!(
                "Fügen Sie das Woodpecker-Secret '{}' (referenziert via from_secret: {}) hinzu und schränken Sie Events/Images ein.",
                lower, lower
            ),
        ),
        Platform::DroneCi => (
            format!(
                "drone secret add --repository <owner/repo> --name {} --data \"${{{}}}\"",
                lower, secret_name
            ),
            format!(
                "Add Drone CI secret '{}' (referenced via from_secret: {}) with pull-request exposure disabled.",
                lower, lower
            ),
            format!(
                "Fügen Sie das Drone-CI-Secret '{}' (referenziert via from_secret: {}) ohne Pull-Request-Freigabe hinzu.",
                lower, lower
            ),
        ),
        Platform::JenkinsDeclarative => (
            format!(
                "# Jenkins UI: Manage Jenkins -> Credentials -> Add 'Secret text' with ID '{}'",
                secret_name
            ),
            format!(
                "Create a Jenkins 'Secret text' credential with ID '{}' scoped to the pipeline folder.",
                secret_name
            ),
            format!(
                "Erstellen Sie eine Jenkins-Credential vom Typ 'Secret text' mit der ID '{}' im Pipeline-Ordner.",
                secret_name
            ),
        ),
        Platform::AzurePipelines => (
            format!(
                "az pipelines variable create --name {} --secret true --pipeline-name <PIPELINE> --value \"${{{}}}\"",
                secret_name, secret_name
            ),
            format!(
                "Add secret pipeline variable '{}' in Azure DevOps Pipelines Library or Key Vault variable group.",
                secret_name
            ),
            format!(
                "Fügen Sie die geheime Pipeline-Variable '{}' in der Azure-DevOps-Library oder einer Key-Vault-Variablengruppe hinzu.",
                secret_name
            ),
        ),
        Platform::BitbucketPipelines => (
            format!(
                "# Bitbucket UI: Repository settings -> Pipelines -> Repository variables -> Add '{}' (Secured)",
                secret_name
            ),
            format!(
                "Create a Secured Repository or Deployment variable '{}' in Bitbucket Pipelines settings.",
                secret_name
            ),
            format!(
                "Erstellen Sie eine geschützte Repository- oder Deployment-Variable '{}' in den Bitbucket-Pipelines-Einstellungen.",
                secret_name
            ),
        ),
        Platform::CircleCi => (
            format!(
                "circleci context store-secret <ORG_SLUG> <CONTEXT_NAME> {} <<< \"${{{}}}\"",
                secret_name, secret_name
            ),
            format!(
                "Store '{}' in a restricted CircleCI Context or Project Environment Variables.",
                secret_name
            ),
            format!(
                "Speichern Sie '{}' in einem eingeschränkten CircleCI-Context oder in den Projekt-Umgebungsvariablen.",
                secret_name
            ),
        ),
        Platform::Tekton => (
            format!(
                "kubectl create secret generic pipeline-secrets --from-literal={}=\"${{{}}}\" --dry-run=client -o yaml | kubectl apply -f -",
                secret_name, secret_name
            ),
            format!(
                "Provision Kubernetes Secret key '{}' in the target Tekton namespace with least-privilege RBAC.",
                secret_name
            ),
            format!(
                "Stellen Sie den Kubernetes-Secret-Schlüssel '{}' im Ziel-Tekton-Namespace mit minimalen RBAC-Rechten bereit.",
                secret_name
            ),
        ),
        Platform::ArgoWorkflows => (
            format!(
                "kubectl create secret generic argo-pipeline-secrets --from-literal={}=\"${{{}}}\" --dry-run=client -o yaml | kubectl apply -f -",
                secret_name, secret_name
            ),
            format!(
                "Provision Kubernetes Secret key '{}' in the Argo Workflows namespace and bind via secretKeyRef.",
                secret_name
            ),
            format!(
                "Stellen Sie den Kubernetes-Secret-Schlüssel '{}' im Argo-Workflows-Namespace bereit und binden Sie ihn via secretKeyRef ein.",
                secret_name
            ),
        ),
    }
}

/// Build a deterministic, zero-value Secret Setup & Rotation Checklist for the target platform.
pub fn build_secret_checklist(
    ir: &PipelineIr,
    target: Platform,
    redacted_secret_names: &BTreeSet<String>,
    redacted_raw_values: &[String],
) -> SecretChecklist {
    let mut usage: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    // Seed all secrets already tracked in Pipeline IR
    for name in &ir.secrets_referenced {
        let clean = sanitize_secret_identifier(name);
        usage.entry(clean).or_default();
    }

    // Pipeline-level env & default services
    record_env_secrets(&ir.env, "pipeline", &mut usage);
    for svc in &ir.default_services {
        record_env_secrets(&svc.env, &format!("service:{}", svc.name), &mut usage);
    }

    // Job-level env, services, and steps
    for job in &ir.jobs {
        record_env_secrets(&job.env, &job.id, &mut usage);
        for svc in &job.services {
            record_env_secrets(&svc.env, &format!("{}:{}", job.id, svc.name), &mut usage);
        }
        for step in &job.steps {
            record_env_secrets(&step.env, &job.id, &mut usage);
            let mut refs = BTreeSet::new();
            match &step.kind {
                StepKind::Run { commands, .. } => {
                    for cmd in commands {
                        secrets::extract_gha_secret_refs(cmd, &mut refs);
                    }
                }
                StepKind::Action { reference, with, .. } => {
                    secrets::extract_gha_secret_refs(reference, &mut refs);
                    record_env_secrets(with, &job.id, &mut usage);
                }
                StepKind::Plugin { settings, .. } => {
                    record_env_secrets(settings, &job.id, &mut usage);
                }
                StepKind::Checkout { .. }
                | StepKind::Cache(_)
                | StepKind::ArtifactUpload(_)
                | StepKind::ArtifactDownload(_) => {}
            }
            for r in refs {
                let clean = sanitize_secret_identifier(&r);
                usage.entry(clean).or_default().insert(job.id.clone());
            }
        }
    }

    // Also include any redacted secret names (even if only found in commands)
    let normalized_redacted: BTreeSet<String> = redacted_secret_names
        .iter()
        .map(|s| sanitize_secret_identifier(s))
        .collect();
    for name in &normalized_redacted {
        usage.entry(name.clone()).or_default();
    }

    let mut items = Vec::with_capacity(usage.len());
    let mut rotation_required_count = 0usize;

    for (name, scopes) in usage {
        let was_redacted_literal = normalized_redacted.contains(&name);
        if was_redacted_literal {
            rotation_required_count += 1;
        }
        let used_in_jobs: Vec<String> = if scopes.is_empty() {
            vec!["pipeline".to_string()]
        } else {
            scopes.into_iter().collect()
        };
        let (target_cli_command, mut setup_hint_en, mut setup_hint_de) =
            target_cli_template(target, &name);

        if was_redacted_literal {
            setup_hint_en = format!(
                "ROTATE IMMEDIATELY (hardcoded literal detected in source). {}",
                setup_hint_en
            );
            setup_hint_de = format!(
                "SOFORT ROTIEREN (hartcodierter Wert in der Quelle erkannt). {}",
                setup_hint_de
            );
        }

        items.push(SecretChecklistItem {
            name,
            used_in_jobs,
            was_redacted_literal,
            target_cli_command,
            setup_hint_en,
            setup_hint_de,
        });
    }

    // Build .env.example template (NEVER contains real values)
    let mut env_lines = vec![
        format!(
            "# ZeroLog Pipeline Converter — Secret Setup Template for {}",
            target.display_name()
        ),
        "# Fill values locally before running setup commands. NEVER commit real secret values."
            .to_string(),
        String::new(),
    ];
    if items.is_empty() {
        env_lines.push("# No secret references detected in this pipeline.".to_string());
    } else {
        for item in &items {
            if item.was_redacted_literal {
                env_lines.push(format!(
                    "# ROTATION REQUIRED: '{}' was hardcoded in the source pipeline — revoke old credential first!",
                    item.name
                ));
            }
            env_lines.push(format!("{}=<SET_SECRET_VALUE_LOCALLY>", item.name));
        }
    }
    let env_example = validator::enforce_zero_secret_leak(
        &format!("{}\n", env_lines.join("\n")),
        redacted_raw_values,
    );

    // Build target-platform setup checklist script (safe, non-destructive template)
    let mut script_lines = vec![
        "#!/usr/bin/env bash".to_string(),
        "set -euo pipefail".to_string(),
        format!(
            "# ZeroLog Pipeline Converter — Target Secret Setup Checklist ({})",
            target.display_name()
        ),
        "# Export local values from your secret manager or edited .env file before running."
            .to_string(),
        "# Zero secret values are embedded in this script.".to_string(),
        String::new(),
    ];
    if items.is_empty() {
        script_lines.push("# No target secrets to configure.".to_string());
    } else {
        for item in &items {
            if item.was_redacted_literal {
                script_lines.push(format!(
                    "# [ROTATE FIRST] '{}' was hardcoded in the source pipeline!",
                    item.name
                ));
            }
            script_lines.push(format!(
                "# Scope: {} | {}",
                item.used_in_jobs.join(", "),
                item.setup_hint_en
            ));
            script_lines.push(item.target_cli_command.clone());
            script_lines.push(String::new());
        }
    }
    let setup_script = validator::enforce_zero_secret_leak(
        &format!("{}\n", script_lines.join("\n").trim_end()),
        redacted_raw_values,
    );

    SecretChecklist {
        total_secrets: items.len(),
        rotation_required_count,
        items,
        env_example,
        setup_script,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{convert_pipeline, ConvertOptions, ConvertRequest};

    #[test]
    fn checklist_covers_all_12_target_platforms_without_leaking_values() {
        let secret_val = concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef");
        let input = format!(
            "name: Secret Checklist Test\non: [push]\njobs:\n  deploy:\n    runs-on: ubuntu-24.04\n    env:\n      DEPLOY_TOKEN: ${{{{ secrets.DEPLOY_TOKEN }}}}\n      LEAKED_KEY: \"{}\"\n    steps:\n      - name: Run\n        run: echo ok\n",
            secret_val
        );

        for target in Platform::ALL {
            if target == Platform::GithubActions {
                continue;
            }
            let resp = convert_pipeline(ConvertRequest {
                source_platform: "github-actions".to_string(),
                target_platform: target.id().to_string(),
                input_yaml: input.clone(),
                filename: Some("ci.yml".to_string()),
                options: ConvertOptions::default(),
            });

            assert!(resp.ok, "conversion to {} should succeed", target.id());
            assert_eq!(resp.secret_checklist.total_secrets, 2);
            assert_eq!(resp.secret_checklist.rotation_required_count, 1);
            assert!(
                !resp.secret_checklist.env_example.contains(secret_val),
                "env_example leaked literal secret for {}",
                target.id()
            );
            assert!(
                !resp.secret_checklist.setup_script.contains(secret_val),
                "setup_script leaked literal secret for {}",
                target.id()
            );
            assert!(resp
                .secret_checklist
                .env_example
                .contains("DEPLOY_TOKEN=<SET_SECRET_VALUE_LOCALLY>"));
            assert!(resp
                .secret_checklist
                .env_example
                .contains("LEAKED_KEY=<SET_SECRET_VALUE_LOCALLY>"));
            for item in &resp.secret_checklist.items {
                assert!(
                    !item.setup_hint_de.contains('\u{00df}'),
                    "German hint for {} must not contain eszett",
                    target.id()
                );
                assert!(!item.target_cli_command.contains(secret_val));
                if item.name == "LEAKED_KEY" {
                    assert!(item.was_redacted_literal);
                } else if item.name == "DEPLOY_TOKEN" {
                    assert!(!item.was_redacted_literal);
                }
            }
        }
    }
}
