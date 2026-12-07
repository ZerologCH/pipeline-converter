use std::collections::BTreeSet;

use crate::ir::{PipelineIr, StepKind};
use crate::model::SupplyChainRef;

fn is_floating_tag(tag: &str) -> bool {
    let lower = tag.trim().to_ascii_lowercase();
    lower.is_empty()
        || matches!(
            lower.as_str(),
            "latest" | "main" | "master" | "head" | "edge" | "dev" | "develop" | "nightly" | "trunk"
        )
}

fn is_sha_digest_or_commit(rev: &str) -> bool {
    let r = rev.trim();
    if let Some(hex) = r.strip_prefix("sha256:") {
        return hex.len() >= 32 && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    r.len() == 40 && r.chars().all(|c| c.is_ascii_hexdigit())
}

fn classify_container_image(image: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    let trimmed = image.trim();
    if let Some((_, digest)) = trimmed.rsplit_once("@sha256:") {
        let hex = digest.trim();
        if hex.len() >= 32 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return (
                "sha_pinned",
                "low",
                "Image is pinned by immutable SHA-256 digest.",
                "Container-Image ist per unveränderlichem SHA-256-Digest gepinnt.",
            );
        }
    }

    // Check for :<tag> after the last '/' (so registry host:port is not confused with a tag)
    let after_slash = trimmed.rsplit_once('/').map(|(_, tail)| tail).unwrap_or(trimmed);
    if let Some((_, tag)) = after_slash.rsplit_once(':') {
        if !is_floating_tag(tag) {
            return (
                "version_tagged",
                "medium",
                "Image uses a mutable version tag. Pin to an immutable @sha256 digest for production supply-chain integrity.",
                "Image verwendet einen veränderlichen Versions-Tag. Für produktive Supply-Chain-Integrität auf einen unveränderlichen @sha256-Digest pinnen.",
            );
        }
    }

    (
        "unpinned_floating",
        "high",
        "Image uses a floating tag or no tag. Pin to a specific version tag and immutable @sha256 digest.",
        "Image verwendet einen gleitenden Tag oder keinen Tag. Auf eine konkrete Version und einen unveränderlichen @sha256-Digest pinnen.",
    )
}

fn classify_action_or_ref(reference: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    let trimmed = reference.trim();
    if trimmed.starts_with("./") || trimmed.starts_with("../") {
        return (
            "local_relative",
            "low",
            "Local repository-relative reference; governed by the same repository commit.",
            "Lokale Repository-relative Referenz; wird durch denselben Repository-Commit abgesichert.",
        );
    }
    if let Some(docker_img) = trimmed.strip_prefix("docker://") {
        return classify_container_image(docker_img);
    }
    if let Some((_, rev)) = trimmed.rsplit_once('@') {
        if is_sha_digest_or_commit(rev) {
            return (
                "sha_pinned",
                "low",
                "External reference is pinned to an immutable 40-char commit SHA or digest.",
                "Externe Referenz ist auf einen unveränderlichen 40-stelligen Commit-SHA oder Digest gepinnt.",
            );
        }
        if !is_floating_tag(rev) {
            return (
                "version_tagged",
                "medium",
                "Reference uses a mutable version tag. Pin to a full 40-character commit SHA for strict supply-chain protection.",
                "Referenz verwendet einen veränderlichen Versions-Tag. Für strikten Supply-Chain-Schutz auf einen vollständigen 40-stelligen Commit-SHA pinnen.",
            );
        }
        return (
            "unpinned_floating",
            "high",
            "Reference points to a floating branch or moving tag. Replace with an immutable commit SHA.",
            "Referenz verweist auf einen gleitenden Branch oder beweglichen Tag. Durch einen unveränderlichen Commit-SHA ersetzen.",
        );
    }

    // Check colon-separated version (e.g. bitbucket pipe or orb without @)
    let after_slash = trimmed.rsplit_once('/').map(|(_, tail)| tail).unwrap_or(trimmed);
    if let Some((_, tag)) = after_slash.rsplit_once(':') {
        if !is_floating_tag(tag) {
            return (
                "version_tagged",
                "medium",
                "External reference uses a mutable version tag. Review publisher trust and pin to a fixed version or digest.",
                "Externe Referenz verwendet einen veränderlichen Versions-Tag. Herausgeber prüfen und auf eine feste Version oder einen Digest pinnen.",
            );
        }
    }

    (
        "unpinned_floating",
        "high",
        "External reference has no immutable version or commit pin. Pin to a specific version or commit SHA.",
        "Externe Referenz besitzt keinen unveränderlichen Versions- oder Commit-Pin. Auf eine konkrete Version oder einen Commit-SHA pinnen.",
    )
}

fn infer_action_kind(reference: &str) -> &'static str {
    let trimmed = reference.trim();
    if trimmed.starts_with("azure-task/") || trimmed.starts_with("tekton-taskref/") {
        "task_ref"
    } else if trimmed.starts_with("bitbucket-pipe/") || trimmed.starts_with("docker://") {
        "pipe"
    } else if trimmed.starts_with("circleci-orb/") {
        "orb"
    } else if trimmed.starts_with("drone-plugin/")
        || trimmed.starts_with("woodpecker-plugin/")
        || trimmed.starts_with("plugins/")
    {
        "plugin"
    } else {
        "action"
    }
}

fn infer_include_kind(kind: &str, reference: &str) -> &'static str {
    let kl = kind.to_ascii_lowercase();
    let rl = reference.to_ascii_lowercase();
    if kl.contains("orb") || rl.contains("orb") {
        "orb"
    } else if kl.contains("template") || kl.contains("reusable") || kl.contains("workflow") {
        "template"
    } else if kl.contains("task") {
        "task_ref"
    } else {
        "include"
    }
}

/// Build deterministic, static supply-chain & external reference pin audit entries from `PipelineIr`.
/// Never exposes secret values and never performs network calls.
pub fn build_supply_chain_refs(pipeline: &PipelineIr) -> Vec<SupplyChainRef> {
    let mut out = Vec::new();
    let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();

    let mut push_ref = |kind: &str,
                        reference: &str,
                        location: String,
                        (pin_status, risk, rec_en, rec_de): (
                            &'static str,
                            &'static str,
                            &'static str,
                            &'static str,
                        )| {
        let ref_clean = reference.trim();
        if ref_clean.is_empty() {
            return;
        }
        let key = (kind.to_string(), ref_clean.to_string(), location.clone());
        if seen.insert(key) {
            out.push(SupplyChainRef {
                kind: kind.to_string(),
                reference: ref_clean.to_string(),
                pin_status: pin_status.to_string(),
                risk: risk.to_string(),
                location,
                recommendation_en: rec_en.to_string(),
                recommendation_de: rec_de.to_string(),
            });
        }
    };

    if let Some(ref img) = pipeline.default_image {
        push_ref(
            "container_image",
            img,
            "default.image".to_string(),
            classify_container_image(img),
        );
    }

    for (idx, svc) in pipeline.default_services.iter().enumerate() {
        push_ref(
            "container_image",
            &svc.image,
            format!("default.services[{}]", idx),
            classify_container_image(&svc.image),
        );
    }

    for (idx, inc) in pipeline.includes.iter().enumerate() {
        let kind = infer_include_kind(&inc.kind, &inc.reference);
        let loc = if inc.source_path.trim().is_empty() {
            format!("includes[{}]", idx)
        } else {
            inc.source_path.clone()
        };
        push_ref(kind, &inc.reference, loc, classify_action_or_ref(&inc.reference));
    }

    for job in &pipeline.jobs {
        if let Some(ref img) = job.container_image {
            push_ref(
                "container_image",
                img,
                format!("jobs.{}.image", job.id),
                classify_container_image(img),
            );
        }

        if let Some(ref reusable) = job.uses_reusable_workflow {
            push_ref(
                "template",
                reusable,
                format!("jobs.{}.uses", job.id),
                classify_action_or_ref(reusable),
            );
        }

        for svc in &job.services {
            push_ref(
                "container_image",
                &svc.image,
                format!("jobs.{}.services.{}", job.id, svc.name),
                classify_container_image(&svc.image),
            );
        }

        for (s_idx, step) in job.steps.iter().enumerate() {
            let loc = format!("jobs.{}.steps[{}]", job.id, s_idx);
            if let Some(ref img) = step.image {
                push_ref(
                    "container_image",
                    img,
                    format!("{}.image", loc),
                    classify_container_image(img),
                );
            }

            match &step.kind {
                StepKind::Action { reference, .. } => {
                    let kind = infer_action_kind(reference);
                    push_ref(kind, reference, loc, classify_action_or_ref(reference));
                }
                StepKind::Plugin { image, .. } => {
                    push_ref("plugin", image, loc, classify_container_image(image));
                }
                StepKind::Checkout {
                    raw_ref: Some(reference),
                    ..
                } => {
                    let kind = infer_action_kind(reference);
                    push_ref(kind, reference, loc, classify_action_or_ref(reference));
                }
                StepKind::Run { .. }
                | StepKind::Checkout { raw_ref: None, .. }
                | StepKind::Cache(_)
                | StepKind::ArtifactUpload(_)
                | StepKind::ArtifactDownload(_) => {}
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_images_and_actions_deterministically() {
        let sha_img = classify_container_image(
            "node:22-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
        );
        assert_eq!((sha_img.0, sha_img.1), ("sha_pinned", "low"));

        let tag_img = classify_container_image("node:22-alpine");
        assert_eq!((tag_img.0, tag_img.1), ("version_tagged", "medium"));

        let float_img = classify_container_image("ubuntu:latest");
        assert_eq!((float_img.0, float_img.1), ("unpinned_floating", "high"));

        let untagged_img = classify_container_image("registry.example.com:5000/app/runner");
        assert_eq!((untagged_img.0, untagged_img.1), ("unpinned_floating", "high"));

        let sha_act =
            classify_action_or_ref("actions/checkout@b4ffde65f46336ab88eb53be808477a3936bae11");
        assert_eq!((sha_act.0, sha_act.1), ("sha_pinned", "low"));

        let tag_act = classify_action_or_ref("actions/checkout@v4");
        assert_eq!((tag_act.0, tag_act.1), ("version_tagged", "medium"));

        let float_act = classify_action_or_ref("actions/checkout@main");
        assert_eq!((float_act.0, float_act.1), ("unpinned_floating", "high"));

        let local_act = classify_action_or_ref("./.github/actions/custom");
        assert_eq!((local_act.0, local_act.1), ("local_relative", "low"));
    }
}
