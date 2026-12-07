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
use crate::model::{ConvertOptions, Diagnostic, Platform};

pub struct ExportOutput {
    pub yaml: String,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn export_pipeline(
    ir: &PipelineIr,
    target: Platform,
    options: &ConvertOptions,
) -> ExportOutput {
    match target {
        Platform::GithubActions | Platform::ForgejoActions | Platform::GiteaActions => {
            gha_forgejo::export(ir, target, options)
        }
        Platform::GitlabCi => gitlab::export(ir, options),
        Platform::WoodpeckerCi => woodpecker::export(ir, options),
        Platform::DroneCi => drone::export(ir, options),
        Platform::JenkinsDeclarative => jenkins::export(ir, options),
        Platform::AzurePipelines => azure::export(ir, options),
        Platform::BitbucketPipelines => bitbucket::export(ir, options),
        Platform::CircleCi => circleci::export(ir, options),
        Platform::Tekton => tekton::export(ir, options),
        Platform::ArgoWorkflows => argo::export(ir, options),
    }
}

/// Safely quote a YAML scalar string whenever needed to guarantee valid YAML 1.2 output.
pub fn yaml_quote(s: &str) -> String {
    if s.is_empty() {
        return "\"\"".to_string();
    }
    let lower = s.to_ascii_lowercase();
    let is_reserved = matches!(
        lower.as_str(),
        "true" | "false" | "yes" | "no" | "on" | "off" | "null" | "~" | "y" | "n"
    );
    let looks_numeric = s.parse::<f64>().is_ok();
    let has_special = s.starts_with(['-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@', '`', ' '])
        || s.ends_with([' ', ':'])
        || s.contains(": ")
        || s.contains(" #")
        || s.contains('\n')
        || s.contains('\r')
        || s.contains('\t')
        || s.contains('"')
        || s.contains('\'')
        || s.contains("${")
        || s.contains('$')
        || s.contains('*')
        || s.contains('&')
        || s.contains('!')
        || s.contains('%')
        || s.contains('[')
        || s.contains(']')
        || s.contains('{')
        || s.contains('}');

    if is_reserved || looks_numeric || has_special {
        let escaped = s
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");
        format!("\"{}\"", escaped)
    } else {
        s.to_string()
    }
}

/// Quote a YAML key safely if it could be misinterpreted as boolean/number/special.
pub fn yaml_key(k: &str) -> String {
    let lower = k.to_ascii_lowercase();
    if k.is_empty()
        || matches!(lower.as_str(), "true" | "false" | "yes" | "no" | "null" | "~")
        || k.contains([':', ' ', '#', '{', '}', '[', ']', '"', '\'', '\n'])
    {
        yaml_quote(k)
    } else {
        k.to_string()
    }
}

/// Append a block scalar (`|`) or single-line string cleanly with given indentation.
pub fn push_multiline_or_scalar(out: &mut String, indent: usize, key: &str, lines: &[String]) {
    let pad = " ".repeat(indent);
    if lines.is_empty() {
        out.push_str(&format!("{}{}: \"echo noop\"\n", pad, key));
        return;
    }
    if lines.len() == 1 && !lines[0].contains('\n') {
        out.push_str(&format!("{}{}: {}\n", pad, key, yaml_quote(&lines[0])));
    } else {
        out.push_str(&format!("{}{}: |\n", pad, key));
        let body_pad = " ".repeat(indent + 2);
        for line in lines {
            for sub in line.split('\n') {
                if sub.trim().is_empty() {
                    out.push('\n');
                } else {
                    out.push_str(&format!("{}{}\n", body_pad, sub));
                }
            }
        }
    }
}
