use crate::model::{Diagnostic, FeatureStatus, Platform, Severity};
use crate::yaml_safe::{
    parse_yaml_safe, yaml_array, yaml_get, yaml_hash, yaml_scalar_to_string,
};

/// Verify exported YAML is syntactically valid, structurally sound for the target platform,
/// and contains zero leaked raw secret literals.
pub fn validate_output_yaml(
    target: Platform,
    output_yaml: &str,
    redacted_raw_values: &[String],
) -> Vec<Diagnostic> {
    let mut diags = Vec::new();

    // 1. Defense-in-depth secret leak verification
    for raw_secret in redacted_raw_values {
        if raw_secret.len() >= 4 && output_yaml.contains(raw_secret.as_str()) {
            diags.push(Diagnostic {
                code: "PL-SEC-LEAK-POSTCHECK".to_string(),
                severity: Severity::Blocker,
                status: FeatureStatus::Blocked,
                feature: "secrets".to_string(),
                source_line: None,
                source_path: "output_yaml".to_string(),
                message_en:
                    "Post-export verification detected a residual secret literal in output YAML; output has been scrubbed."
                        .to_string(),
                message_de:
                    "Die Post-Export-Prüfung hat einen verbliebenen Secret-Literalwert im Ziel-YAML erkannt; die Ausgabe wurde bereinigt."
                        .to_string(),
                manual_step_en:
                    "Rotate the exposed credential and verify all secret references in the target CI platform."
                        .to_string(),
                manual_step_de:
                    "Rotieren Sie das betroffene Zugangsmerkmal und prüfen Sie alle Secret-Referenzen in der Ziel-CI-Plattform."
                        .to_string(),
            });
        }
    }

    // 2. Jenkins Declarative uses Groovy DSL, not YAML — validate statically without parse_yaml_safe
    if target == Platform::JenkinsDeclarative {
        validate_jenkins_declarative_output(output_yaml, &mut diags);
        return diags;
    }

    // 3. Parse output YAML with safe parser
    let parsed = match parse_yaml_safe(output_yaml, None) {
        Ok(p) => p,
        Err(e) => {
            diags.push(Diagnostic {
                code: "PL-OUT-INVALID-YAML".to_string(),
                severity: Severity::Blocker,
                status: FeatureStatus::Blocked,
                feature: "validation".to_string(),
                source_line: e.line(),
                source_path: "output_yaml".to_string(),
                message_en: format!("Generated output YAML failed syntax validation: {}.", e),
                message_de: format!(
                    "Das erzeugte Ziel-YAML hat die Syntaxprüfung nicht bestanden: {}.",
                    e
                ),
                manual_step_en: "Inspect the generated YAML syntax and report this issue.".to_string(),
                manual_step_de: "Prüfen Sie die Syntax des erzeugten YAML und melden Sie dieses Problem.".to_string(),
            });
            return diags;
        }
    };

    let doc = &parsed.doc;

    // 4. Target-specific structural validation
    match target {
        Platform::GithubActions | Platform::ForgejoActions | Platform::GiteaActions => {
            if yaml_get(doc, "on").is_none() {
                diags.push(struct_err("Missing required top-level 'on' trigger block."));
            }
            match yaml_get(doc, "jobs").and_then(yaml_hash) {
                Some(jobs) if !jobs.is_empty() => {}
                _ => diags.push(struct_err("Missing or empty top-level 'jobs' mapping.")),
            }
        }
        Platform::GitlabCi => {
            if yaml_get(doc, "stages").and_then(yaml_array).is_none() {
                diags.push(struct_err("Missing top-level 'stages' list in GitLab CI output."));
            }
        }
        Platform::WoodpeckerCi => {
            if yaml_get(doc, "when").is_none() {
                diags.push(struct_err("Missing top-level 'when' trigger block in Woodpecker CI output."));
            }
            match yaml_get(doc, "steps").and_then(yaml_array) {
                Some(steps) if !steps.is_empty() => {}
                _ => diags.push(struct_err("Missing or empty top-level 'steps' list in Woodpecker CI output.")),
            }
        }
        Platform::DroneCi => {
            let kind = yaml_get(doc, "kind").and_then(yaml_scalar_to_string);
            if kind.as_deref() != Some("pipeline") {
                diags.push(struct_err(
                    "Missing or invalid top-level 'kind: pipeline' in Drone CI output.",
                ));
            }
            match yaml_get(doc, "steps").and_then(yaml_array) {
                Some(steps) if !steps.is_empty() => {
                    for (idx, step) in steps.iter().enumerate() {
                        let has_name = yaml_get(step, "name")
                            .and_then(yaml_scalar_to_string)
                            .map(|s| !s.trim().is_empty())
                            .unwrap_or(false);
                        let has_image = yaml_get(step, "image")
                            .and_then(yaml_scalar_to_string)
                            .map(|s| !s.trim().is_empty())
                            .unwrap_or(false);
                        if !has_name {
                            diags.push(struct_err(&format!(
                                "Drone CI step at index {} is missing a non-empty 'name'.",
                                idx
                            )));
                        }
                        if !has_image {
                            diags.push(struct_err(&format!(
                                "Drone CI step at index {} is missing a non-empty 'image'.",
                                idx
                            )));
                        }
                    }
                }
                _ => diags.push(struct_err(
                    "Missing or empty top-level 'steps' array in Drone CI output.",
                )),
            }
        }
        Platform::AzurePipelines => {
            let has_stages = yaml_get(doc, "stages")
                .and_then(yaml_array)
                .map(|a| !a.is_empty())
                .unwrap_or(false);
            let has_jobs = yaml_get(doc, "jobs")
                .and_then(yaml_array)
                .map(|a| !a.is_empty())
                .unwrap_or(false);
            let has_steps = yaml_get(doc, "steps")
                .and_then(yaml_array)
                .map(|a| !a.is_empty())
                .unwrap_or(false);
            if !has_stages && !has_jobs && !has_steps {
                diags.push(struct_err(
                    "Missing non-empty top-level 'stages', 'jobs', or 'steps' array in Azure DevOps Pipelines output.",
                ));
            }
        }
        Platform::BitbucketPipelines => {
            match yaml_get(doc, "pipelines").and_then(yaml_hash) {
                Some(pipes) if !pipes.is_empty() => {}
                _ => diags.push(struct_err(
                    "Missing or empty top-level 'pipelines' mapping in Bitbucket Pipelines output.",
                )),
            }
        }
        Platform::CircleCi => {
            if yaml_get(doc, "version").is_none() {
                diags.push(struct_err(
                    "Missing required top-level 'version' key in CircleCI output.",
                ));
            }
            match yaml_get(doc, "jobs").and_then(yaml_hash) {
                Some(jobs) if !jobs.is_empty() => {}
                _ => diags.push(struct_err(
                    "Missing or empty top-level 'jobs' mapping in CircleCI output.",
                )),
            }
            match yaml_get(doc, "workflows").and_then(yaml_hash) {
                Some(wfs) if !wfs.is_empty() => {}
                _ => diags.push(struct_err(
                    "Missing or empty top-level 'workflows' mapping in CircleCI output.",
                )),
            }
        }
        Platform::Tekton => {
            let api_version = yaml_get(doc, "apiVersion").and_then(yaml_scalar_to_string);
            if !api_version
                .as_deref()
                .map(|v| v.starts_with("tekton.dev/"))
                .unwrap_or(false)
            {
                diags.push(struct_err(
                    "Missing or invalid 'apiVersion' (expected 'tekton.dev/...') in Tekton Pipeline output.",
                ));
            }
            let kind = yaml_get(doc, "kind").and_then(yaml_scalar_to_string);
            if kind.as_deref() != Some("Pipeline") {
                diags.push(struct_err(
                    "Missing or invalid 'kind: Pipeline' in Tekton Pipeline output.",
                ));
            }
            match yaml_get(doc, "spec")
                .and_then(|s| yaml_get(s, "tasks"))
                .and_then(yaml_array)
            {
                Some(tasks) if !tasks.is_empty() => {
                    for (idx, task) in tasks.iter().enumerate() {
                        let has_name = yaml_get(task, "name")
                            .and_then(yaml_scalar_to_string)
                            .map(|s| !s.trim().is_empty())
                            .unwrap_or(false);
                        if !has_name {
                            diags.push(struct_err(&format!(
                                "Tekton Pipeline task at index {} is missing a non-empty 'name'.",
                                idx
                            )));
                        }
                    }
                }
                _ => diags.push(struct_err(
                    "Missing or empty 'spec.tasks' array in Tekton Pipeline output.",
                )),
            }
        }
        Platform::ArgoWorkflows => {
            let api_version = yaml_get(doc, "apiVersion").and_then(yaml_scalar_to_string);
            if !api_version
                .as_deref()
                .map(|v| v.starts_with("argoproj.io/"))
                .unwrap_or(false)
            {
                diags.push(struct_err(
                    "Missing or invalid 'apiVersion' (expected 'argoproj.io/...') in Argo Workflows output.",
                ));
            }
            let kind = yaml_get(doc, "kind").and_then(yaml_scalar_to_string);
            if !matches!(
                kind.as_deref(),
                Some("Workflow" | "WorkflowTemplate" | "CronWorkflow")
            ) {
                diags.push(struct_err(
                    "Missing or invalid 'kind' (expected Workflow, WorkflowTemplate, or CronWorkflow) in Argo Workflows output.",
                ));
            }
            let spec = yaml_get(doc, "spec");
            let has_entrypoint = spec
                .and_then(|s| yaml_get(s, "entrypoint"))
                .and_then(yaml_scalar_to_string)
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            if !has_entrypoint {
                diags.push(struct_err(
                    "Missing required non-empty 'spec.entrypoint' in Argo Workflows output.",
                ));
            }
            match spec
                .and_then(|s| yaml_get(s, "templates"))
                .and_then(yaml_array)
            {
                Some(templates) if !templates.is_empty() => {}
                _ => diags.push(struct_err(
                    "Missing or empty 'spec.templates' array in Argo Workflows output.",
                )),
            }
        }
        Platform::JenkinsDeclarative => {}
    }

    diags
}

/// Static structural validator for generated Declarative `Jenkinsfile` output.
/// Verifies balanced delimiters (`{}`, `()`, `[]`) outside quotes/comments and required Declarative sections.
fn validate_jenkins_declarative_output(output: &str, diags: &mut Vec<Diagnostic>) {
    let bytes = output.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut stack: Vec<u8> = Vec::new();
    let mut stripped = String::with_capacity(len);

    while i < len {
        let b = bytes[i];
        // Line comment // ...
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment /* ... */
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut closed = false;
            while i < len {
                if bytes[i] == b'*' && i + 1 < len && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                diags.push(struct_err("Unclosed block comment '/*' in generated Jenkinsfile."));
                return;
            }
            stripped.push(' ');
            continue;
        }
        // Triple-quoted string '''...''' or """..."""
        if (b == b'\'' || b == b'"')
            && i + 2 < len
            && bytes[i + 1] == b
            && bytes[i + 2] == b
        {
            let q = b;
            i += 3;
            let mut closed = false;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                } else if bytes[i] == q
                    && i + 2 < len
                    && bytes[i + 1] == q
                    && bytes[i + 2] == q
                {
                    i += 3;
                    closed = true;
                    break;
                } else {
                    i += 1;
                }
            }
            if !closed {
                diags.push(struct_err(
                    "Unclosed triple-quoted string literal in generated Jenkinsfile.",
                ));
                return;
            }
            stripped.push_str("''");
            continue;
        }
        // Single or double quoted string
        if b == b'\'' || b == b'"' {
            let q = b;
            i += 1;
            let mut closed = false;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                } else if bytes[i] == q {
                    i += 1;
                    closed = true;
                    break;
                } else {
                    i += 1;
                }
            }
            if !closed {
                diags.push(struct_err(
                    "Unclosed string literal in generated Jenkinsfile.",
                ));
                return;
            }
            stripped.push_str("''");
            continue;
        }

        match b {
            b'{' | b'(' | b'[' => stack.push(b),
            b'}' => {
                if stack.pop() != Some(b'{') {
                    diags.push(struct_err("Unbalanced '}' in generated Jenkinsfile."));
                    return;
                }
            }
            b')' => {
                if stack.pop() != Some(b'(') {
                    diags.push(struct_err("Unbalanced ')' in generated Jenkinsfile."));
                    return;
                }
            }
            b']' => {
                if stack.pop() != Some(b'[') {
                    diags.push(struct_err("Unbalanced ']' in generated Jenkinsfile."));
                    return;
                }
            }
            _ => {}
        }

        stripped.push(b as char);
        i += 1;
    }

    if !stack.is_empty() {
        diags.push(struct_err(
            "Unclosed delimiter ('{', '(', or '[') in generated Jenkinsfile.",
        ));
    }

    if !stripped.contains("pipeline {") && !stripped.contains("pipeline{") {
        diags.push(struct_err(
            "Missing required top-level 'pipeline {' block in Jenkinsfile output.",
        ));
    }
    if !stripped.contains("agent ") && !stripped.contains("agent{") {
        diags.push(struct_err(
            "Missing required 'agent' directive in Jenkinsfile output.",
        ));
    }
    if !stripped.contains("stages {") && !stripped.contains("stages{") {
        diags.push(struct_err(
            "Missing required 'stages {' block in Jenkinsfile output.",
        ));
    }
    if !stripped.contains("stage(") {
        diags.push(struct_err(
            "Missing at least one 'stage(...)' block in Jenkinsfile output.",
        ));
    }
}

/// Scrub any residual redacted raw secrets from output string as a last-resort safety net.
pub fn enforce_zero_secret_leak(output_yaml: &str, redacted_raw_values: &[String]) -> String {
    let mut safe = output_yaml.to_string();
    for raw in redacted_raw_values {
        if raw.len() >= 4 && safe.contains(raw.as_str()) {
            safe = safe.replace(raw.as_str(), "REDACTED_SECRET");
        }
    }
    safe
}

fn struct_err(msg: &str) -> Diagnostic {
    Diagnostic {
        code: "PL-OUT-SCHEMA".to_string(),
        severity: Severity::Blocker,
        status: FeatureStatus::Blocked,
        feature: "validation".to_string(),
        source_line: None,
        source_path: "output_yaml".to_string(),
        message_en: msg.to_string(),
        message_de: format!("Strukturelle Ziel-Validierung fehlgeschlagen: {}", msg),
        manual_step_en: "Run the native target linter and fix structural errors before committing.".to_string(),
        manual_step_de: "Führen Sie den nativen Ziel-Linter aus und beheben Sie strukturelle Fehler vor dem Commit.".to_string(),
    }
}
