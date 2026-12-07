use pipeline_core::{
    convert_pipeline, convert_pipeline_json, detect_platform, detect_platform_json,
    engine_metadata, validate_pipeline, ConvertOptions, ConvertRequest, DetectPlatformResponse,
    FeatureStatus, Platform, Readiness, Severity, ENGINE_VERSION, IR_SCHEMA_VERSION,
};
use std::path::PathBuf;

fn fixture_path(rel: &str) -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir.join("../../fixtures").join(rel)
}

fn read_fixture(rel: &str) -> String {
    let p = fixture_path(rel);
    std::fs::read_to_string(&p)
        .unwrap_or_else(|e| panic!("Failed to read {}: {}", p.display(), e))
        .replace("__SYNTH_BEARER__", concat!("Authorization", ": Bearer "))
        .replace("__SYNTH_GHP__", concat!("gh", "p_"))
        .replace("__SYNTH_GLPAT__", concat!("glp", "at-"))
        .replace("__SYNTH_STRIPE__", concat!("sk_", "live_"))
}

fn assert_swiss_german_and_no_emojis(resp: &pipeline_core::ConvertResponse) {
    assert!(
        !resp.report_markdown_de.contains('ß'),
        "Swiss German violation (found 'ß') in report_markdown_de"
    );
    assert!(
        !resp.rollback_guide_de.contains('ß'),
        "Swiss German violation (found 'ß') in rollback_guide_de"
    );
    for d in &resp.diagnostics {
        assert!(
            !d.message_de.contains('ß'),
            "Swiss German violation in diagnostic {} message_de: {}",
            d.code,
            d.message_de
        );
        assert!(
            !d.manual_step_de.contains('ß'),
            "Swiss German violation in diagnostic {} manual_step_de: {}",
            d.code,
            d.manual_step_de
        );
    }
    for f in &resp.feature_matrix {
        assert!(
            !f.detail_de.contains('ß'),
            "Swiss German violation in feature_matrix {} detail_de: {}",
            f.feature,
            f.detail_de
        );
    }

    // Check zero emojis across all report/diagnostic text
    let has_emoji = |s: &str| {
        s.chars().any(|c| {
            let cp = c as u32;
            (0x1F300..=0x1FAFF).contains(&cp) || (0x2600..=0x27BF).contains(&cp)
        })
    };
    assert!(!has_emoji(&resp.report_markdown_en), "Emoji found in report_markdown_en");
    assert!(!has_emoji(&resp.report_markdown_de), "Emoji found in report_markdown_de");
    assert!(!has_emoji(&resp.rollback_guide_en), "Emoji found in rollback_guide_en");
    assert!(!has_emoji(&resp.rollback_guide_de), "Emoji found in rollback_guide_de");
    assert!(!has_emoji(&resp.output_yaml), "Emoji found in output_yaml");
}

#[test]
fn test_engine_metadata_contract() {
    let meta = engine_metadata();
    assert_eq!(meta.engine_version, ENGINE_VERSION);
    assert_eq!(meta.engine_version, "0.9.0");
    assert_eq!(meta.ir_schema_version, IR_SCHEMA_VERSION);
    assert_eq!(meta.directions_count, 132);
    assert_eq!(pipeline_core::supported_directions().len(), 132);
    assert_eq!(meta.platforms.len(), 12);
    let ids: Vec<&str> = meta.platforms.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![
            "github-actions",
            "gitlab-ci",
            "forgejo-actions",
            "woodpecker-ci",
            "jenkins-declarative",
            "gitea-actions",
            "drone-ci",
            "azure-pipelines",
            "bitbucket-pipelines",
            "circleci",
            "tekton",
            "argo-workflows",
        ]
    );
    for p in &meta.platforms {
        if matches!(
            p.id.as_str(),
            "azure-pipelines" | "bitbucket-pipelines" | "circleci" | "tekton" | "argo-workflows"
        ) {
            assert_eq!(p.status, "phase3");
        } else if matches!(
            p.id.as_str(),
            "jenkins-declarative" | "gitea-actions" | "drone-ci"
        ) {
            assert_eq!(p.status, "phase2");
        } else {
            assert_eq!(p.status, "mvp");
        }
        assert!(!p.default_filename.is_empty());
        assert!(!p.native_linter.is_empty());
    }
}

#[test]
fn test_all_132_directions_golden_fixtures() {
    let fixtures: [(Platform, &str); 12] = [
        (Platform::GithubActions, "github-actions/ci-cd.yml"),
        (Platform::GitlabCi, "gitlab-ci/.gitlab-ci.yml"),
        (Platform::ForgejoActions, "forgejo-actions/ci-cd.yml"),
        (Platform::WoodpeckerCi, "woodpecker-ci/.woodpecker.yml"),
        (
            Platform::JenkinsDeclarative,
            "jenkins-declarative/ci-matrix.Jenkinsfile",
        ),
        (Platform::GiteaActions, "gitea-actions/ci-release.yml"),
        (Platform::DroneCi, "drone-ci/ci-service.yml"),
        (Platform::AzurePipelines, "azure-pipelines/ci-cd.yml"),
        (
            Platform::BitbucketPipelines,
            "bitbucket-pipelines/bitbucket-pipelines.yml",
        ),
        (Platform::CircleCi, "circleci/config.yml"),
        (Platform::Tekton, "tekton/pipeline.yaml"),
        (Platform::ArgoWorkflows, "argo-workflows/workflow.yaml"),
    ];

    let mut directions_tested = 0usize;
    for (src, rel) in &fixtures {
        let input = read_fixture(rel);
        for (dst, _) in &fixtures {
            if src == dst {
                continue;
            }
            directions_tested += 1;
            let resp = convert_pipeline(ConvertRequest {
                source_platform: src.id().to_string(),
                target_platform: dst.id().to_string(),
                input_yaml: input.clone(),
                filename: Some(rel.to_string()),
                options: ConvertOptions::default(),
            });

            assert!(
                resp.ok,
                "Conversion {} -> {} failed: {:?}",
                src, dst, resp.error
            );
            assert_eq!(resp.ir_schema_version, "pipeline-ir/v1");
            assert_eq!(resp.engine_version, "0.9.0");
            assert!(resp.dag_preview.total_waves >= 1);
            assert_eq!(resp.dag_preview.waves.len(), resp.dag_preview.total_waves);
            assert!(!resp.dag_preview.has_cycle);
            assert_eq!(resp.target_filename, dst.default_filename());
            assert!(resp.manifest.local_only);
            assert_eq!(resp.manifest.schema_version, "1.0");
            assert!(!resp.output_yaml.trim().is_empty());
            assert!(
                !resp
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "PL-OUT-INVALID-YAML" || d.code == "PL-OUT-SCHEMA"),
                "Generated output for {} -> {} failed output validation: {:?}\n---\n{}",
                src,
                dst,
                resp.diagnostics,
                resp.output_yaml
            );
            assert!(
                resp.summary.jobs_total >= 3,
                "Expected >= 3 jobs for {} -> {}, got {}",
                src,
                dst,
                resp.summary.jobs_total
            );
            assert!(
                resp.summary.steps_total >= 3,
                "Expected >= 3 steps for {} -> {}, got {}",
                src,
                dst,
                resp.summary.steps_total
            );
            if *src == Platform::JenkinsDeclarative {
                assert!(
                    resp.summary.secrets_referenced >= 1,
                    "Expected NPM_TOKEN secret reference preserved for {} -> {}",
                    src,
                    dst
                );
                assert!(
                    resp.output_yaml.contains("NPM_TOKEN")
                        || resp.output_yaml.contains("npm_token"),
                    "Expected NPM_TOKEN preserved in output for {} -> {}",
                    src,
                    dst
                );
            }
            assert!(!resp.feature_matrix.is_empty());
            assert!(!resp.report_markdown_en.is_empty());
            assert!(!resp.report_markdown_de.is_empty());
            assert!(!resp.rollback_guide_en.is_empty());
            assert!(!resp.rollback_guide_de.is_empty());
            assert_swiss_german_and_no_emojis(&resp);
        }
    }
    assert_eq!(directions_tested, 132);
}

#[test]
fn test_secret_literal_leak_redacted_never_emitted() {
    let yaml = read_fixture("security/secret-literal-leak.yml");
    let raw_leaks = [
        concat!("gh", "p_SyntheticTestTokenValue1234567890abcd"),
        "SuperSecretSyntheticPassword99",
        "AKIAIOSFODNN7EXAMPLE",
        concat!("sk_", "live_SyntheticStripeKey1234567890"),
        concat!("glp", "at-SyntheticGitLabToken987654"),
    ];

    for dst in [
        "gitlab-ci",
        "forgejo-actions",
        "woodpecker-ci",
        "jenkins-declarative",
        "gitea-actions",
        "drone-ci",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "github-actions".to_string(),
            target_platform: dst.to_string(),
            input_yaml: yaml.clone(),
            filename: Some("secret-literal-leak.yml".to_string()),
            options: ConvertOptions::default(),
        });

        assert!(resp.ok);
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.summary.secret_literals_redacted >= 5,
            "Expected >= 5 redacted literals for target {}, got {}",
            dst,
            resp.summary.secret_literals_redacted
        );
        assert!(resp
            .diagnostics
            .iter()
            .any(|d| d.code == "PL-SEC-SECRET-LITERAL"
                && d.severity == Severity::Blocker
                && d.status == FeatureStatus::Blocked));

        let serialized_json = serde_json::to_string(&resp).unwrap();
        for leak in &raw_leaks {
            assert!(
                !resp.output_yaml.contains(leak),
                "LEAKED SECRET '{}' found in output_yaml for {}",
                leak,
                dst
            );
            assert!(
                !serialized_json.contains(leak),
                "LEAKED SECRET '{}' found anywhere in ConvertResponse JSON for {}",
                leak,
                dst
            );
        }
    }
}

#[test]
fn test_additional_secret_patterns_pem_jwt_slack_finegrained() {
    let yaml = concat!(
        "\nname: Extra Secret Patterns\non: [push]\nenv:\n",
        "  FG_TOKEN: \"github_", "pat_11ABCDEFG_0123456789abcdef0123456789\"\n",
        "  SLACK_BOT: \"xo", "xb-1234567890-1234567890-SyntheticSlackBot\"\n",
        "  JWT_CRED: \"eyJ", "hbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.", "eyJzdWIiOiIxMjM0NTY3ODkwIn0.SyntheticSig\"\n",
        "  SIGNING_KEY: |\n",
        "    -----BEGIN ", "RSA PRIVATE KEY-----\n",
        "    MIIEowIBAAKCAQEASyntheticKeyBodyOnlyForTesting\n",
        "    -----END ", "RSA PRIVATE KEY-----\n",
        "jobs:\n  run:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo \"hello\"\n"
    );

    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: yaml.to_string(),
        filename: None,
        options: ConvertOptions::default(),
    });
    assert!(resp.ok);
    assert_eq!(resp.readiness, Readiness::Blocked);
    assert!(resp.summary.secret_literals_redacted >= 4);
    assert!(!resp.output_yaml.contains("github_pat_11ABCDEFG"));
    assert!(!resp.output_yaml.contains("xoxb-1234567890"));
    assert!(!resp.output_yaml.contains("eyJhbGciOiJIUzI1NiIs"));
    assert!(!resp.output_yaml.contains("BEGIN RSA PRIVATE KEY"));
}

#[test]
fn test_yaml_alias_bomb_rejected_cleanly() {
    let yaml = read_fixture("security/yaml-alias-bomb.yml");
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: yaml,
        filename: Some("bomb.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(!resp.ok);
    assert_eq!(resp.readiness, Readiness::Blocked);
    assert!(resp
        .diagnostics
        .iter()
        .any(|d| d.code == "PL-SEC-YAML-ALIAS-BOMB"));
}

#[test]
fn test_oversize_input_rejected_cleanly() {
    let big = format!("name: big\n# {}\n", "A".repeat(2 * 1024 * 1024 + 128));
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: big,
        filename: None,
        options: ConvertOptions::default(),
    });
    assert!(!resp.ok);
    assert_eq!(resp.readiness, Readiness::Blocked);
    assert!(resp.diagnostics.iter().any(|d| d.code == "PL-SEC-OVERSIZE"));
}

#[test]
fn test_max_nesting_depth_rejected_cleanly() {
    let deep = format!("a: {}{}\n", "[".repeat(70), "]".repeat(70));
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: deep,
        filename: None,
        options: ConvertOptions::default(),
    });
    assert!(!resp.ok);
    assert!(resp.diagnostics.iter().any(|d| d.code == "PL-SEC-MAX-DEPTH"));
}

#[test]
fn test_path_traversal_rejected_cleanly() {
    let yaml = read_fixture("security/path-traversal.yml");
    for bad_name in [
        "../../etc/passwd",
        "/etc/passwd",
        "workflows/foo\0bar.yml",
        "C:\\Windows\\System32\\evil.yml",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "github-actions".to_string(),
            target_platform: "forgejo-actions".to_string(),
            input_yaml: yaml.clone(),
            filename: Some(bad_name.to_string()),
            options: ConvertOptions::default(),
        });
        assert!(!resp.ok, "Expected '{}' to be rejected", bad_name);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-PATH-TRAVERSAL"),
            "Expected PL-SEC-PATH-TRAVERSAL for '{}'",
            bad_name
        );
    }
}

#[test]
fn test_approval_gate_never_silently_weakened() {
    let yaml = read_fixture("security/approval-gate.yml");
    for dst in [
        "github-actions",
        "forgejo-actions",
        "woodpecker-ci",
        "jenkins-declarative",
        "gitea-actions",
        "drone-ci",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "gitlab-ci".to_string(),
            target_platform: dst.to_string(),
            input_yaml: yaml.clone(),
            filename: Some(".gitlab-ci.yml".to_string()),
            options: ConvertOptions::default(),
        });
        assert!(resp.ok);
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-APPROVAL-GATE"
                    && d.severity == Severity::Blocker
                    && d.status == FeatureStatus::Blocked),
            "Expected PL-SEC-APPROVAL-GATE blocker when converting to {}",
            dst
        );
    }
}

#[test]
fn test_permissions_loss_blocked_on_gitlab_woodpecker_drone_preserved_on_forgejo_gitea() {
    let yaml = read_fixture("github-actions/ci-cd.yml");

    // GitHub Actions -> non-Actions platforms: must emit PL-SEC-PERMISSIONS-LOSS blocker
    for dst in [
        "gitlab-ci",
        "woodpecker-ci",
        "drone-ci",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "github-actions".to_string(),
            target_platform: dst.to_string(),
            input_yaml: yaml.clone(),
            filename: None,
            options: ConvertOptions::default(),
        });
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-PERMISSIONS-LOSS" && d.severity == Severity::Blocker),
            "Expected PL-SEC-PERMISSIONS-LOSS blocker for github-actions -> {}",
            dst
        );
    }

    // GitHub Actions -> Forgejo Actions & Gitea Actions: preserves permissions + SHA pin!
    for dst in ["forgejo-actions", "gitea-actions"] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "github-actions".to_string(),
            target_platform: dst.to_string(),
            input_yaml: yaml.clone(),
            filename: None,
            options: ConvertOptions::default(),
        });
        assert!(
            !resp
                .diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-PERMISSIONS-LOSS"),
            "Did not expect PL-SEC-PERMISSIONS-LOSS for github-actions -> {}",
            dst
        );
        assert!(resp.output_yaml.contains("contents: read"));
        assert!(resp.output_yaml.contains("packages: write"));
        assert!(resp
            .output_yaml
            .contains("actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683"));
    }
}

#[test]
fn test_supply_chain_pinning_normal_and_strict() {
    let unpinned = read_fixture("security/unpinned-actions.yml");

    // Non-strict mode: warnings emitted
    let normal = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "forgejo-actions".to_string(),
        input_yaml: unpinned.clone(),
        filename: None,
        options: ConvertOptions {
            strict_supply_chain_pins: false,
            ..Default::default()
        },
    });
    assert!(normal.ok);
    assert_eq!(normal.readiness, Readiness::ReviewRequired);
    assert!(normal
        .diagnostics
        .iter()
        .any(|d| d.code == "PL-SEC-SUPPLY-CHAIN-PIN" && d.severity == Severity::Warning));

    // Strict mode: blockers emitted
    let strict = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "forgejo-actions".to_string(),
        input_yaml: unpinned,
        filename: None,
        options: ConvertOptions {
            strict_supply_chain_pins: true,
            ..Default::default()
        },
    });
    assert!(strict.ok);
    assert_eq!(strict.readiness, Readiness::Blocked);
    assert!(strict
        .diagnostics
        .iter()
        .any(|d| d.code == "PL-SEC-SUPPLY-CHAIN-PIN" && d.severity == Severity::Blocker));

    // SHA-pinned GHA -> GitLab CI emits PL-SEC-SUPPLY-CHAIN-PIN with image digest guidance
    let gha_golden = read_fixture("github-actions/ci-cd.yml");
    let gha_to_gl = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: gha_golden,
        filename: None,
        options: ConvertOptions::default(),
    });
    assert!(gha_to_gl
        .diagnostics
        .iter()
        .any(|d| d.code == "PL-SEC-SUPPLY-CHAIN-PIN" && d.manual_step_en.contains("@sha256:")));
}

#[test]
fn test_cyclic_dag_detected() {
    let yaml = read_fixture("security/cyclic-dag.yml");
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: yaml,
        filename: None,
        options: ConvertOptions::default(),
    });
    assert!(resp.ok);
    assert_eq!(resp.readiness, Readiness::Blocked);
    assert!(resp.dag_preview.has_cycle);
    assert!(resp.dag_preview.total_waves >= 1);
    assert!(resp
        .diagnostics
        .iter()
        .any(|d| d.code == "PL-DAG-CYCLE" && d.severity == Severity::Blocker));
}

#[test]
fn test_clean_pipeline_achieves_ready_status() {
    let yaml = r#"
name: Clean Ready Pipeline
on:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - name: Checkout
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Run tests
        run: cargo test
"#;
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "forgejo-actions".to_string(),
        input_yaml: yaml.to_string(),
        filename: None,
        options: ConvertOptions::default(),
    });
    assert!(resp.ok);
    assert_eq!(resp.readiness, Readiness::Ready);
    assert!(resp.diagnostics.is_empty());
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_json_contract_roundtrip_and_validate_api() {
    let yaml = read_fixture("gitlab-ci/.gitlab-ci.yml");
    let req_json = serde_json::json!({
        "source_platform": "gitlab-ci",
        "target_platform": "github-actions",
        "input_yaml": yaml,
        "filename": ".gitlab-ci.yml"
    })
    .to_string();

    let resp_json = convert_pipeline_json(&req_json);
    let val: serde_json::Value = serde_json::from_str(&resp_json).unwrap();
    assert_eq!(val["ok"], true);
    assert_eq!(val["ir_schema_version"], "pipeline-ir/v1");
    assert_eq!(val["engine_version"], "0.9.0");
    assert_eq!(val["target_filename"], ".github/workflows/converted.yml");
    assert_eq!(val["manifest"]["local_only"], true);
    assert_eq!(val["manifest"]["schema_version"], "1.0");
    assert!(val["summary"]["jobs_total"].as_u64().unwrap() == 4);
    assert!(val["dag_preview"]["total_waves"].as_u64().unwrap() >= 2);
    assert_eq!(val["dag_preview"]["has_cycle"], false);
    assert!(val["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "PL-INC-UNRESOLVED"));

    let val_res = validate_pipeline("gitlab-ci", &yaml, Some(".gitlab-ci.yml"), false);
    assert_eq!(val_res.jobs_total, 4);
    assert_eq!(val_res.secret_literals_detected, 0);
}

#[test]
fn test_jenkins_scripted_static_analysis_blocked_and_redacts_secrets() {
    let scripted = read_fixture("security/scripted-jenkinsfile.Jenkinsfile");
    let raw_token = concat!("gh", "p_SyntheticScriptedJenkinsToken1234567890");

    for dst in [
        "github-actions",
        "gitlab-ci",
        "forgejo-actions",
        "woodpecker-ci",
        "gitea-actions",
        "drone-ci",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "jenkins-declarative".to_string(),
            target_platform: dst.to_string(),
            input_yaml: scripted.clone(),
            filename: Some("Jenkinsfile".to_string()),
            options: ConvertOptions::default(),
        });

        assert!(resp.ok, "Expected static analysis response for target {}", dst);
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-JENKINS-SCRIPTED-STATIC"
                    && d.severity == Severity::Blocker
                    && d.status == FeatureStatus::Blocked),
            "Expected PL-JENKINS-SCRIPTED-STATIC blocker for target {}",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-SECRET-LITERAL"
                    && d.severity == Severity::Blocker),
            "Expected PL-SEC-SECRET-LITERAL blocker for target {}",
            dst
        );
        assert!(resp.summary.secret_literals_redacted >= 1);

        let serialized_json = serde_json::to_string(&resp).unwrap();
        assert!(
            !resp.output_yaml.contains(raw_token),
            "LEAKED SECRET in output_yaml for {}",
            dst
        );
        assert!(
            !serialized_json.contains(raw_token),
            "LEAKED SECRET in ConvertResponse JSON for {}",
            dst
        );
        assert_swiss_german_and_no_emojis(&resp);
    }
}

#[test]
fn test_jenkins_declarative_approval_gate_and_credentials() {
    let jenkinsfile = read_fixture("jenkins-declarative/deploy-approval.Jenkinsfile");

    for dst in [
        "github-actions",
        "gitlab-ci",
        "forgejo-actions",
        "woodpecker-ci",
        "gitea-actions",
        "drone-ci",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "jenkins-declarative".to_string(),
            target_platform: dst.to_string(),
            input_yaml: jenkinsfile.clone(),
            filename: Some("Jenkinsfile".to_string()),
            options: ConvertOptions::default(),
        });

        assert!(resp.ok, "Conversion jenkins-declarative -> {} failed: {:?}", dst, resp.error);
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-APPROVAL-GATE"
                    && d.severity == Severity::Blocker
                    && d.status == FeatureStatus::Blocked),
            "Expected PL-SEC-APPROVAL-GATE blocker for jenkins-declarative -> {}",
            dst
        );
        assert!(resp.summary.secrets_referenced >= 2);
        let upper = resp.output_yaml.to_uppercase();
        assert!(
            upper.contains("DEPLOY_TOKEN") || upper.contains("DEPLOY-TOKEN"),
            "Expected DEPLOY_TOKEN reference in jenkins-declarative -> {}",
            dst
        );
        assert!(
            upper.contains("REGISTRY_TOKEN") || upper.contains("REGISTRY-TOKEN"),
            "Expected REGISTRY_TOKEN reference in jenkins-declarative -> {}",
            dst
        );
        assert_swiss_german_and_no_emojis(&resp);
    }
}

#[test]
fn test_jenkins_exporter_preserves_service_secret_references() {
    let gha = read_fixture("github-actions/ci-cd.yml");
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "jenkins-declarative".to_string(),
        input_yaml: gha,
        filename: Some(".github/workflows/ci-cd.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok, "Conversion github-actions -> jenkins-declarative failed: {:?}", resp.error);
    assert!(
        resp.output_yaml.contains("credentials('POSTGRES_TEST_PASSWORD')"),
        "Expected sidecar service secret POSTGRES_TEST_PASSWORD to be preserved in Jenkinsfile:\n{}",
        resp.output_yaml
    );
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_platform_from_str_gitea_and_drone_aliases() {
    assert_eq!("gitea-actions".parse::<Platform>().unwrap(), Platform::GiteaActions);
    assert_eq!("gitea".parse::<Platform>().unwrap(), Platform::GiteaActions);
    assert_ne!("gitea-actions".parse::<Platform>().unwrap(), Platform::ForgejoActions);
    assert_eq!("forgejo-actions".parse::<Platform>().unwrap(), Platform::ForgejoActions);
    assert_eq!("drone-ci".parse::<Platform>().unwrap(), Platform::DroneCi);
    assert_eq!("drone".parse::<Platform>().unwrap(), Platform::DroneCi);
}

#[test]
fn test_gitea_actions_context_normalization_and_forge_url_rewrite() {
    let forgejo_yaml = r#"
name: Forge URL & Context Test
on:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  build:
    runs-on: ubuntu-latest
    if: forgejo.ref == 'refs/heads/main'
    steps:
      - name: Checkout via Forgejo URL
        uses: https://code.forgejo.org/actions/checkout@v4
      - name: Print SHA
        run: echo "Commit ${{ gitea.sha }} on ${{ forgejo.repository }}"
"#;
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "forgejo-actions".to_string(),
        target_platform: "gitea-actions".to_string(),
        input_yaml: forgejo_yaml.to_string(),
        filename: Some(".forgejo/workflows/ci.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok, "Conversion failed: {:?}", resp.error);
    assert_eq!(resp.target_filename, ".gitea/workflows/converted.yml");
    assert!(
        resp.diagnostics
            .iter()
            .any(|d| d.code == "PL-ACTION-FORGE-URL" && d.severity == Severity::Warning),
        "Expected PL-ACTION-FORGE-URL warning, got: {:?}",
        resp.diagnostics
    );
    assert!(resp.output_yaml.contains("uses: actions/checkout@v4"));
    assert!(resp
        .output_yaml
        .contains("# Original forge action URL: https://code.forgejo.org/actions/checkout@v4"));
    assert!(resp.output_yaml.contains("${{ github.sha }}"));
    assert!(resp.output_yaml.contains("${{ github.repository }}"));
    assert!(!resp.output_yaml.contains("gitea.sha"));
    assert!(!resp.output_yaml.contains("forgejo.repository"));
    assert!(!resp.output_yaml.contains("forgejo.ref"));
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_drone_promote_approval_gate_and_failure_ignore() {
    let drone_yaml = read_fixture("drone-ci/deploy-promote.yml");

    for dst in [
        "github-actions",
        "gitlab-ci",
        "forgejo-actions",
        "woodpecker-ci",
        "jenkins-declarative",
        "gitea-actions",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "drone-ci".to_string(),
            target_platform: dst.to_string(),
            input_yaml: drone_yaml.clone(),
            filename: Some(".drone.yml".to_string()),
            options: ConvertOptions::default(),
        });
        assert!(resp.ok, "Conversion drone-ci -> {} failed: {:?}", dst, resp.error);
        assert_eq!(
            resp.readiness,
            Readiness::Blocked,
            "Expected Blocked readiness for drone-ci -> {} promote pipeline",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-APPROVAL-GATE"
                    && d.severity == Severity::Blocker
                    && d.status == FeatureStatus::Blocked),
            "Expected PL-SEC-APPROVAL-GATE blocker for drone-ci -> {}",
            dst
        );
        let upper = resp.output_yaml.to_uppercase();
        assert!(
            upper.contains("DEPLOY_TOKEN") || upper.contains("DEPLOY-TOKEN"),
            "Expected DEPLOY_TOKEN reference in drone-ci -> {}",
            dst
        );
        if matches!(dst, "github-actions" | "forgejo-actions" | "gitea-actions") {
            assert!(
                resp.output_yaml.contains("continue-on-error: true"),
                "Expected continue-on-error: true for failure: ignore in drone-ci -> {}",
                dst
            );
        } else if dst == "gitlab-ci" {
            assert!(
                resp.output_yaml.contains("allow_failure: true"),
                "Expected allow_failure: true for failure: ignore in drone-ci -> gitlab-ci"
            );
        } else if dst == "woodpecker-ci" {
            assert!(
                resp.output_yaml.contains("failure: ignore"),
                "Expected failure: ignore in drone-ci -> woodpecker-ci"
            );
        } else if dst == "azure-pipelines" {
            assert!(
                resp.output_yaml.contains("continueOnError: true"),
                "Expected continueOnError: true for failure: ignore in drone-ci -> azure-pipelines"
            );
        }
        assert_swiss_german_and_no_emojis(&resp);
    }
}

#[test]
fn test_drone_exporter_preserves_service_secrets_and_expands_matrix() {
    let gha = read_fixture("github-actions/ci-cd.yml");
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "drone-ci".to_string(),
        input_yaml: gha,
        filename: Some(".github/workflows/ci-cd.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok, "Conversion github-actions -> drone-ci failed: {:?}", resp.error);
    assert_eq!(resp.target_filename, ".drone.yml");
    assert!(resp.output_yaml.contains("kind: pipeline"));
    assert!(resp.output_yaml.contains("type: docker"));
    assert!(
        resp.output_yaml.contains("from_secret: postgres_test_password"),
        "Expected sidecar service secret postgres_test_password preserved in .drone.yml:\n{}",
        resp.output_yaml
    );
    assert!(
        resp.diagnostics
            .iter()
            .any(|d| d.code == "PL-FEAT-MATRIX-PARTIAL" && d.severity == Severity::Warning),
        "Expected PL-FEAT-MATRIX-PARTIAL warning when exporting matrix to Drone CI"
    );
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_drone_privileged_host_volume_and_secret_literal_blocked() {
    let unsafe_drone = read_fixture("security/drone-privileged-secret.yml");
    let raw_token = concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef");

    for dst in [
        "github-actions",
        "gitlab-ci",
        "forgejo-actions",
        "woodpecker-ci",
        "jenkins-declarative",
        "gitea-actions",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "drone-ci".to_string(),
            target_platform: dst.to_string(),
            input_yaml: unsafe_drone.clone(),
            filename: Some(".drone.yml".to_string()),
            options: ConvertOptions::default(),
        });
        assert!(resp.ok, "Conversion drone-ci -> {} failed: {:?}", dst, resp.error);
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-PERMISSIONS-LOSS"
                    && d.severity == Severity::Blocker
                    && d.status == FeatureStatus::Blocked),
            "Expected PL-SEC-PERMISSIONS-LOSS blocker for privileged/host-volume Drone pipeline -> {}",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-SECRET-LITERAL"
                    && d.severity == Severity::Blocker
                    && d.status == FeatureStatus::Blocked),
            "Expected PL-SEC-SECRET-LITERAL blocker for Drone pipeline -> {}",
            dst
        );
        assert!(resp.summary.secret_literals_redacted >= 1);

        let serialized_json = serde_json::to_string(&resp).unwrap();
        assert!(
            !resp.output_yaml.contains(raw_token),
            "LEAKED SECRET in output_yaml for drone-ci -> {}",
            dst
        );
        assert!(
            !serialized_json.contains(raw_token),
            "LEAKED SECRET in ConvertResponse JSON for drone-ci -> {}",
            dst
        );
        assert_swiss_german_and_no_emojis(&resp);
    }
}

#[test]
fn test_drone_legacy_docker_plugin_migrates_for_woodpecker_v3() {
    let drone = read_fixture("drone-ci/ci-service.yml");
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "drone-ci".to_string(),
        target_platform: "woodpecker-ci".to_string(),
        input_yaml: drone,
        filename: Some(".drone.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok, "drone-ci -> woodpecker-ci failed: {:?}", resp.error);
    assert!(
        resp.output_yaml.contains("woodpeckerci/plugin-kaniko"),
        "Expected legacy plugins/docker to migrate to unprivileged woodpeckerci/plugin-kaniko:\n{}",
        resp.output_yaml
    );
    assert!(
        !resp.output_yaml.contains("image: plugins/docker"),
        "Legacy plugins/docker image must not remain in Woodpecker v3 output:\n{}",
        resp.output_yaml
    );
    assert!(
        resp.diagnostics
            .iter()
            .any(|d| d.code == "PL-WP-PLUGIN-MIGRATION" && d.severity == Severity::Warning),
        "Expected PL-WP-PLUGIN-MIGRATION warning diagnostic"
    );
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_platform_from_str_azure_and_bitbucket_aliases() {
    assert_eq!(
        "azure-pipelines".parse::<Platform>().unwrap(),
        Platform::AzurePipelines
    );
    assert_eq!(
        "azure".parse::<Platform>().unwrap(),
        Platform::AzurePipelines
    );
    assert_eq!("ado".parse::<Platform>().unwrap(), Platform::AzurePipelines);
    assert_eq!(
        "azure-devops".parse::<Platform>().unwrap(),
        Platform::AzurePipelines
    );
    assert_eq!(
        "bitbucket-pipelines".parse::<Platform>().unwrap(),
        Platform::BitbucketPipelines
    );
    assert_eq!(
        "bitbucket".parse::<Platform>().unwrap(),
        Platform::BitbucketPipelines
    );
    assert_eq!(
        "bb".parse::<Platform>().unwrap(),
        Platform::BitbucketPipelines
    );
}

#[test]
fn test_azure_persist_credentials_and_templates_blocked() {
    let azure_yaml = r#"
trigger:
  - main
pool:
  vmImage: ubuntu-latest
variables:
  - group: prod-secrets-group
  - template: templates/common-vars.yml
stages:
  - stage: build
    jobs:
      - job: test
        steps:
          - checkout: self
            persistCredentials: true
          - task: DotNetCoreCLI@2
            inputs:
              command: test
          - bash: echo "Deploy with $(DEPLOY_TOKEN)"
            env:
              DEPLOY_TOKEN: $(DEPLOY_TOKEN)
"#;

    for dst in ["github-actions", "gitlab-ci", "bitbucket-pipelines", "woodpecker-ci"] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "azure-pipelines".to_string(),
            target_platform: dst.to_string(),
            input_yaml: azure_yaml.to_string(),
            filename: Some("azure-pipelines.yml".to_string()),
            options: ConvertOptions::default(),
        });
        assert!(resp.ok, "azure-pipelines -> {} failed: {:?}", dst, resp.error);
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-PERMISSIONS-LOSS" && d.severity == Severity::Blocker),
            "Expected PL-SEC-PERMISSIONS-LOSS blocker for persistCredentials: true on azure-pipelines -> {}",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .filter(|d| d.code == "PL-INC-UNRESOLVED")
                .count()
                >= 2,
            "Expected >= 2 PL-INC-UNRESOLVED diagnostics for variable group + template on azure-pipelines -> {}",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-PLUGIN-TRANSLATE"),
            "Expected PL-PLUGIN-TRANSLATE diagnostic for DotNetCoreCLI@2 on azure-pipelines -> {}",
            dst
        );
        assert!(resp.summary.secrets_referenced >= 1);
        assert_swiss_german_and_no_emojis(&resp);
    }
}

#[test]
fn test_bitbucket_oidc_and_secret_literal_security() {
    let bb_yaml = read_fixture("security/bitbucket-oidc-secret.yml");
    let raw_token = concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef");

    for dst in [
        "github-actions",
        "gitlab-ci",
        "forgejo-actions",
        "woodpecker-ci",
        "jenkins-declarative",
        "gitea-actions",
        "drone-ci",
        "azure-pipelines",
        "circleci",
        "tekton",
        "argo-workflows",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "bitbucket-pipelines".to_string(),
            target_platform: dst.to_string(),
            input_yaml: bb_yaml.clone(),
            filename: Some("bitbucket-pipelines.yml".to_string()),
            options: ConvertOptions::default(),
        });
        assert!(
            resp.ok,
            "Conversion bitbucket-pipelines -> {} failed: {:?}",
            dst, resp.error
        );
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-SECRET-LITERAL" && d.severity == Severity::Blocker),
            "Expected PL-SEC-SECRET-LITERAL blocker for bitbucket-pipelines -> {}",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-APPROVAL-GATE" && d.severity == Severity::Blocker),
            "Expected PL-SEC-APPROVAL-GATE blocker for bitbucket-pipelines -> {}",
            dst
        );
        assert!(resp.summary.secret_literals_redacted >= 1);

        let serialized_json = serde_json::to_string(&resp).unwrap();
        assert!(
            !resp.output_yaml.contains(raw_token),
            "LEAKED SECRET in output_yaml for bitbucket-pipelines -> {}",
            dst
        );
        assert!(
            !serialized_json.contains(raw_token),
            "LEAKED SECRET in ConvertResponse JSON for bitbucket-pipelines -> {}",
            dst
        );

        match dst {
            "github-actions" => {
                assert!(
                    resp.output_yaml.contains("id-token: write"),
                    "Expected Bitbucket oidc: true to map to id-token: write in GitHub Actions:\n{}",
                    resp.output_yaml
                );
            }
            "forgejo-actions" | "gitea-actions" => {
                assert!(
                    resp.diagnostics.iter().any(|d| d.code == "PL-SEC-OIDC-DIFF"),
                    "Expected PL-SEC-OIDC-DIFF warning for bitbucket-pipelines -> {}",
                    dst
                );
            }
            _ => {
                assert!(
                    resp.diagnostics
                        .iter()
                        .any(|d| d.code == "PL-SEC-PERMISSIONS-LOSS"
                            && d.severity == Severity::Blocker),
                    "Expected PL-SEC-PERMISSIONS-LOSS blocker for Bitbucket OIDC -> {}",
                    dst
                );
            }
        }
        assert_swiss_german_and_no_emojis(&resp);
    }
}

#[test]
fn test_bitbucket_exporter_expands_matrix_and_preserves_oidc() {
    let gha_yaml = r#"
name: Matrix OIDC Workflow
on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
permissions:
  contents: read
  id-token: write
jobs:
  test:
    runs-on: ubuntu-latest
    strategy:
      matrix:
        node: ["20", "22"]
    steps:
      - uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - run: echo "Testing Node ${{ matrix.node }} on ${{ github.sha }}"
  deploy:
    needs: test
    runs-on: ubuntu-latest
    environment: production
    steps:
      - run: ./deploy.sh
"#;

    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "bitbucket-pipelines".to_string(),
        input_yaml: gha_yaml.to_string(),
        filename: Some(".github/workflows/ci.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok, "github-actions -> bitbucket-pipelines failed: {:?}", resp.error);
    assert_eq!(resp.target_filename, "bitbucket-pipelines.yml");
    assert!(
        resp.output_yaml.contains("- parallel:"),
        "Expected expanded matrix legs inside - parallel:\n{}",
        resp.output_yaml
    );
    assert!(
        resp.output_yaml.contains("oidc: true"),
        "Expected id-token: write to export as oidc: true:\n{}",
        resp.output_yaml
    );
    assert!(
        resp.output_yaml.contains("$BITBUCKET_COMMIT")
            || resp.output_yaml.contains("${BITBUCKET_COMMIT}"),
        "Expected github.sha to translate to BITBUCKET_COMMIT:\n{}",
        resp.output_yaml
    );
    assert!(
        resp.diagnostics
            .iter()
            .any(|d| d.code == "PL-FEAT-MATRIX-PARTIAL" && d.severity == Severity::Warning),
        "Expected PL-FEAT-MATRIX-PARTIAL warning when exporting matrix to Bitbucket Pipelines"
    );
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_azure_bitbucket_expression_translation() {
    let azure = read_fixture("azure-pipelines/ci-cd.yml");
    let to_bb = convert_pipeline(ConvertRequest {
        source_platform: "azure-pipelines".to_string(),
        target_platform: "bitbucket-pipelines".to_string(),
        input_yaml: azure.clone(),
        filename: Some("azure-pipelines.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(to_bb.ok, "azure-pipelines -> bitbucket-pipelines failed: {:?}", to_bb.error);
    assert!(
        to_bb.output_yaml.contains("$BITBUCKET_BRANCH")
            || to_bb.output_yaml.contains("${BITBUCKET_BRANCH}"),
        "Expected $(Build.SourceBranchName) -> BITBUCKET_BRANCH:\n{}",
        to_bb.output_yaml
    );
    assert!(
        to_bb.output_yaml.contains("$BITBUCKET_COMMIT")
            || to_bb.output_yaml.contains("${BITBUCKET_COMMIT}"),
        "Expected $(Build.SourceVersion) -> BITBUCKET_COMMIT:\n{}",
        to_bb.output_yaml
    );
    assert_swiss_german_and_no_emojis(&to_bb);

    let to_gha = convert_pipeline(ConvertRequest {
        source_platform: "azure-pipelines".to_string(),
        target_platform: "github-actions".to_string(),
        input_yaml: azure,
        filename: Some("azure-pipelines.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(to_gha.ok, "azure-pipelines -> github-actions failed: {:?}", to_gha.error);
    assert!(
        to_gha.output_yaml.contains("${{ github.ref_name }}")
            || to_gha.output_yaml.contains("GITHUB_REF_NAME"),
        "Expected $(Build.SourceBranchName) translated for GitHub Actions:\n{}",
        to_gha.output_yaml
    );
    assert!(
        to_gha.output_yaml.contains("${{ github.sha }}")
            || to_gha.output_yaml.contains("GITHUB_SHA"),
        "Expected $(Build.SourceVersion) translated for GitHub Actions:\n{}",
        to_gha.output_yaml
    );
    assert_swiss_german_and_no_emojis(&to_gha);
}

#[test]
fn test_platform_from_str_circleci_tekton_argo_aliases() {
    assert_eq!("circleci".parse::<Platform>().unwrap(), Platform::CircleCi);
    assert_eq!("circle".parse::<Platform>().unwrap(), Platform::CircleCi);
    assert_eq!("circle-ci".parse::<Platform>().unwrap(), Platform::CircleCi);

    assert_eq!("tekton".parse::<Platform>().unwrap(), Platform::Tekton);
    assert_eq!(
        "tekton-pipelines".parse::<Platform>().unwrap(),
        Platform::Tekton
    );
    assert_eq!("tkn".parse::<Platform>().unwrap(), Platform::Tekton);

    assert_eq!(
        "argo-workflows".parse::<Platform>().unwrap(),
        Platform::ArgoWorkflows
    );
    assert_eq!("argo".parse::<Platform>().unwrap(), Platform::ArgoWorkflows);
    assert_eq!(
        "argoworkflows".parse::<Platform>().unwrap(),
        Platform::ArgoWorkflows
    );
}

#[test]
fn test_circleci_orbs_context_approval_and_matrix_export() {
    let circle_yaml = r#"
version: 2.1
orbs:
  node: circleci/node@5.2.0
jobs:
  build:
    docker:
      - image: cimg/node:20.11
    steps:
      - checkout
      - run: echo "Building $CIRCLE_SHA1 on $CIRCLE_BRANCH"
  deploy:
    docker:
      - image: cimg/node:20.11
    steps:
      - checkout
      - run: ./deploy.sh --token "$DEPLOY_TOKEN"
workflows:
  release:
    jobs:
      - build
      - hold-prod:
          type: approval
          requires:
            - build
      - deploy:
          requires:
            - hold-prod
          context: production-secrets
"#;

    let resp = convert_pipeline(ConvertRequest {
        source_platform: "circleci".to_string(),
        target_platform: "github-actions".to_string(),
        input_yaml: circle_yaml.to_string(),
        filename: Some(".circleci/config.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok, "circleci -> github-actions failed: {:?}", resp.error);
    assert_eq!(resp.readiness, Readiness::Blocked);
    assert!(
        resp.diagnostics.iter().any(|d| d.code == "PL-INC-UNRESOLVED"),
        "Expected PL-INC-UNRESOLVED for CircleCI orb"
    );
    assert!(
        resp.diagnostics.iter().any(|d| d.code == "PL-CIRCLECI-CONTEXT"),
        "Expected PL-CIRCLECI-CONTEXT for CircleCI context"
    );
    assert!(
        resp.diagnostics
            .iter()
            .any(|d| d.code == "PL-SEC-APPROVAL-GATE" && d.severity == Severity::Blocker),
        "Expected PL-SEC-APPROVAL-GATE blocker for CircleCI type: approval"
    );
    assert_swiss_german_and_no_emojis(&resp);

    // Export matrix + approval gate from GitHub Actions -> CircleCI
    let gha = read_fixture("github-actions/ci-cd.yml");
    let to_circle = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "circleci".to_string(),
        input_yaml: gha,
        filename: Some(".github/workflows/ci-cd.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(
        to_circle.ok,
        "github-actions -> circleci failed: {:?}",
        to_circle.error
    );
    assert_eq!(to_circle.target_filename, ".circleci/config.yml");
    assert!(to_circle.output_yaml.contains("version: 2.1"));
    assert!(to_circle.output_yaml.contains("matrix:"));
    assert!(to_circle.output_yaml.contains("type: approval"));
    assert_swiss_german_and_no_emojis(&to_circle);
}

#[test]
fn test_tekton_multidoc_pipelinerun_taskref_privileged_and_secrets() {
    let multidoc = r#"
apiVersion: v1
kind: ConfigMap
metadata:
  name: unrelated-cm
data:
  key: value
---
apiVersion: tekton.dev/v1
kind: PipelineRun
metadata:
  name: demo-run
spec:
  pipelineSpec:
    tasks:
      - name: fetch-source
        taskRef:
          name: git-clone
      - name: build-unsafe
        runAfter:
          - fetch-source
        taskSpec:
          steps:
            - name: build-img
              image: docker:27-dind
              securityContext:
                privileged: true
              env:
                - name: REGISTRY_TOKEN
                  valueFrom:
                    secretKeyRef:
                      name: pipeline-secrets
                      key: REGISTRY_TOKEN
              script: |
                echo "Building $(params.git-revision)"
"#;

    let resp = convert_pipeline(ConvertRequest {
        source_platform: "tekton".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: multidoc.to_string(),
        filename: Some("pipeline.yaml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok, "tekton -> gitlab-ci failed: {:?}", resp.error);
    assert_eq!(resp.readiness, Readiness::Blocked);
    assert!(
        resp.diagnostics.iter().any(|d| d.code == "PL-INC-UNRESOLVED"),
        "Expected PL-INC-UNRESOLVED for Tekton taskRef"
    );
    assert!(
        resp.diagnostics
            .iter()
            .any(|d| d.code == "PL-SEC-PERMISSIONS-LOSS" && d.severity == Severity::Blocker),
        "Expected PL-SEC-PERMISSIONS-LOSS blocker for Tekton privileged securityContext"
    );
    assert!(resp.summary.secrets_referenced >= 1);
    assert!(resp.output_yaml.contains("REGISTRY_TOKEN"));
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_argo_cronworkflow_suspend_and_privileged_secret_all_targets() {
    // 1. CronWorkflow schedule trigger parsing
    let cron_yaml = r#"
apiVersion: argoproj.io/v1alpha1
kind: CronWorkflow
metadata:
  name: nightly-audit
spec:
  schedule: "0 2 * * *"
  workflowSpec:
    entrypoint: main
    templates:
      - name: main
        dag:
          tasks:
            - name: scan
              template: scan
      - name: scan
        script:
          image: alpine:3.20
          command: [sh]
          source: |
            echo "Running nightly scan"
"#;
    let cron_resp = convert_pipeline(ConvertRequest {
        source_platform: "argo-workflows".to_string(),
        target_platform: "github-actions".to_string(),
        input_yaml: cron_yaml.to_string(),
        filename: Some("cronworkflow.yaml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(
        cron_resp.ok,
        "argo-workflows CronWorkflow -> github-actions failed: {:?}",
        cron_resp.error
    );
    assert!(
        cron_resp.output_yaml.contains("0 2 * * *"),
        "Expected CronWorkflow schedule preserved in GitHub Actions output:\n{}",
        cron_resp.output_yaml
    );
    assert_swiss_german_and_no_emojis(&cron_resp);

    // 2. Security fixture across all 11 other targets
    let argo_sec = read_fixture("security/argo-privileged-secret.yaml");
    let raw_token = concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef");
    for dst in [
        "github-actions",
        "gitlab-ci",
        "forgejo-actions",
        "woodpecker-ci",
        "jenkins-declarative",
        "gitea-actions",
        "drone-ci",
        "azure-pipelines",
        "bitbucket-pipelines",
        "circleci",
        "tekton",
    ] {
        let resp = convert_pipeline(ConvertRequest {
            source_platform: "argo-workflows".to_string(),
            target_platform: dst.to_string(),
            input_yaml: argo_sec.clone(),
            filename: Some("workflow.yaml".to_string()),
            options: ConvertOptions::default(),
        });
        assert!(
            resp.ok,
            "argo-workflows security fixture -> {} failed: {:?}",
            dst, resp.error
        );
        assert_eq!(resp.readiness, Readiness::Blocked);
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-PERMISSIONS-LOSS" && d.severity == Severity::Blocker),
            "Expected PL-SEC-PERMISSIONS-LOSS blocker for argo-workflows -> {}",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-APPROVAL-GATE" && d.severity == Severity::Blocker),
            "Expected PL-SEC-APPROVAL-GATE blocker for Argo suspend: {{}} -> {}",
            dst
        );
        assert!(
            resp.diagnostics
                .iter()
                .any(|d| d.code == "PL-SEC-SECRET-LITERAL" && d.severity == Severity::Blocker),
            "Expected PL-SEC-SECRET-LITERAL blocker for argo-workflows -> {}",
            dst
        );
        assert!(resp.summary.secret_literals_redacted >= 1);

        let serialized_json = serde_json::to_string(&resp).unwrap();
        assert!(
            !resp.output_yaml.contains(raw_token),
            "LEAKED SECRET in output_yaml for argo-workflows -> {}",
            dst
        );
        assert!(
            !serialized_json.contains(raw_token),
            "LEAKED SECRET in ConvertResponse JSON for argo-workflows -> {}",
            dst
        );
        assert_swiss_german_and_no_emojis(&resp);
    }
}

#[test]
fn test_circleci_tekton_argo_expression_translation() {
    let circle = read_fixture("circleci/config.yml");
    let circle_to_tekton = convert_pipeline(ConvertRequest {
        source_platform: "circleci".to_string(),
        target_platform: "tekton".to_string(),
        input_yaml: circle.clone(),
        filename: Some(".circleci/config.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(
        circle_to_tekton.ok,
        "circleci -> tekton failed: {:?}",
        circle_to_tekton.error
    );
    assert!(
        circle_to_tekton.output_yaml.contains("$(params.git-revision)"),
        "Expected $CIRCLE_SHA1 -> $(params.git-revision) in Tekton output:\n{}",
        circle_to_tekton.output_yaml
    );
    assert!(
        circle_to_tekton.output_yaml.contains("$(params.git-branch)"),
        "Expected $CIRCLE_BRANCH -> $(params.git-branch) in Tekton output:\n{}",
        circle_to_tekton.output_yaml
    );
    assert_swiss_german_and_no_emojis(&circle_to_tekton);

    let tekton = read_fixture("tekton/pipeline.yaml");
    let tekton_to_argo = convert_pipeline(ConvertRequest {
        source_platform: "tekton".to_string(),
        target_platform: "argo-workflows".to_string(),
        input_yaml: tekton,
        filename: Some("pipeline.yaml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(
        tekton_to_argo.ok,
        "tekton -> argo-workflows failed: {:?}",
        tekton_to_argo.error
    );
    assert!(
        tekton_to_argo
            .output_yaml
            .contains("{{workflow.parameters.revision}}"),
        "Expected $(params.git-revision) -> {{{{workflow.parameters.revision}}}} in Argo output:\n{}",
        tekton_to_argo.output_yaml
    );
    assert!(
        tekton_to_argo
            .output_yaml
            .contains("{{workflow.parameters.branch}}"),
        "Expected $(params.git-branch) -> {{{{workflow.parameters.branch}}}} in Argo output:\n{}",
        tekton_to_argo.output_yaml
    );
    assert_swiss_german_and_no_emojis(&tekton_to_argo);

    let argo = read_fixture("argo-workflows/workflow.yaml");
    let argo_to_circle = convert_pipeline(ConvertRequest {
        source_platform: "argo-workflows".to_string(),
        target_platform: "circleci".to_string(),
        input_yaml: argo,
        filename: Some("workflow.yaml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(
        argo_to_circle.ok,
        "argo-workflows -> circleci failed: {:?}",
        argo_to_circle.error
    );
    assert!(
        argo_to_circle.output_yaml.contains("$CIRCLE_SHA1")
            || argo_to_circle.output_yaml.contains("${CIRCLE_SHA1}"),
        "Expected {{{{workflow.parameters.revision}}}} -> $CIRCLE_SHA1 in CircleCI output:\n{}",
        argo_to_circle.output_yaml
    );
    assert!(
        argo_to_circle.output_yaml.contains("$CIRCLE_BRANCH")
            || argo_to_circle.output_yaml.contains("${CIRCLE_BRANCH}"),
        "Expected {{{{workflow.parameters.branch}}}} -> $CIRCLE_BRANCH in CircleCI output:\n{}",
        argo_to_circle.output_yaml
    );
    assert_swiss_german_and_no_emojis(&argo_to_circle);
}

fn assert_detect_reason_swiss_german_and_no_emojis(res: &DetectPlatformResponse) {
    assert!(
        !res.reason_de.contains('ß'),
        "Swiss German violation (found 'ß') in detect reason_de: {}",
        res.reason_de
    );
    let has_emoji = |s: &str| {
        s.chars().any(|c| {
            let cp = c as u32;
            (0x1F300..=0x1FAFF).contains(&cp) || (0x2600..=0x27BF).contains(&cp)
        })
    };
    assert!(
        !has_emoji(&res.reason_en),
        "Emoji found in detect reason_en: {}",
        res.reason_en
    );
    assert!(
        !has_emoji(&res.reason_de),
        "Emoji found in detect reason_de: {}",
        res.reason_de
    );
}

#[test]
fn test_dag_preview_all_12_platforms_waves_approval_gates_and_zero_secret_leaks() {
    let fixtures: [(Platform, &str, Platform); 12] = [
        (
            Platform::GithubActions,
            "github-actions/ci-cd.yml",
            Platform::GitlabCi,
        ),
        (
            Platform::GitlabCi,
            "gitlab-ci/.gitlab-ci.yml",
            Platform::GithubActions,
        ),
        (
            Platform::ForgejoActions,
            "forgejo-actions/ci-cd.yml",
            Platform::GiteaActions,
        ),
        (
            Platform::WoodpeckerCi,
            "woodpecker-ci/.woodpecker.yml",
            Platform::DroneCi,
        ),
        (
            Platform::JenkinsDeclarative,
            "jenkins-declarative/ci-matrix.Jenkinsfile",
            Platform::GithubActions,
        ),
        (
            Platform::GiteaActions,
            "gitea-actions/ci-release.yml",
            Platform::ForgejoActions,
        ),
        (
            Platform::DroneCi,
            "drone-ci/ci-service.yml",
            Platform::WoodpeckerCi,
        ),
        (
            Platform::AzurePipelines,
            "azure-pipelines/ci-cd.yml",
            Platform::BitbucketPipelines,
        ),
        (
            Platform::BitbucketPipelines,
            "bitbucket-pipelines/bitbucket-pipelines.yml",
            Platform::AzurePipelines,
        ),
        (Platform::CircleCi, "circleci/config.yml", Platform::Tekton),
        (
            Platform::Tekton,
            "tekton/pipeline.yaml",
            Platform::ArgoWorkflows,
        ),
        (
            Platform::ArgoWorkflows,
            "argo-workflows/workflow.yaml",
            Platform::CircleCi,
        ),
    ];

    for (src, rel, dst) in &fixtures {
        let input = read_fixture(rel);
        let resp = convert_pipeline(ConvertRequest {
            source_platform: src.id().to_string(),
            target_platform: dst.id().to_string(),
            input_yaml: input,
            filename: Some(rel.to_string()),
            options: ConvertOptions::default(),
        });
        assert!(resp.ok, "Conversion {} -> {} failed: {:?}", src, dst, resp.error);

        let dag = &resp.dag_preview;
        assert!(
            dag.total_waves >= 1,
            "Expected >= 1 DAG wave for {}",
            src.id()
        );
        assert_eq!(dag.total_waves, dag.waves.len());
        assert_eq!(dag.critical_path_len, dag.total_waves);
        assert!(!dag.has_cycle, "Did not expect cycle in golden fixture {}", src.id());

        let mut total_nodes = 0usize;
        let mut total_edges_counted = 0usize;
        for (idx, wave) in dag.waves.iter().enumerate() {
            assert_eq!(wave.wave_index, idx + 1);
            assert!(!wave.jobs.is_empty());
            for node in &wave.jobs {
                assert!(!node.id.is_empty());
                assert!(!node.name.is_empty());
                total_nodes += 1;
                total_edges_counted += node.depends_on.len();
            }
        }
        assert_eq!(
            total_nodes,
            resp.summary.jobs_total,
            "DAG node count mismatch for {}",
            src.id()
        );
        assert_eq!(
            total_edges_counted,
            dag.total_edges,
            "DAG total_edges mismatch for {}",
            src.id()
        );

        // Verify detailed multi-wave ordering & approval gate flags on GitHub Actions golden fixture
        if *src == Platform::GithubActions {
            assert_eq!(dag.total_waves, 3);
            assert_eq!(dag.total_edges, 2);
            assert_eq!(dag.waves[0].jobs[0].id, "lint");
            assert_eq!(dag.waves[1].jobs[0].id, "test");
            assert!(dag.waves[1].jobs[0].has_matrix);
            assert_eq!(dag.waves[1].jobs[0].services_count, 1);
            assert_eq!(dag.waves[1].jobs[0].secrets_count, 1);
            assert_eq!(dag.waves[2].jobs[0].id, "deploy");
            assert!(dag.waves[2].jobs[0].has_approval_gate);
            assert_eq!(
                dag.waves[2].jobs[0].environment.as_deref(),
                Some("production")
            );
            assert_eq!(dag.waves[2].jobs[0].secrets_count, 1);
        }

        // Verify Argo Workflows approval gate & 4-wave chain
        if *src == Platform::ArgoWorkflows {
            assert!(dag.total_waves >= 3);
            assert!(dag.total_edges >= 2);
            assert!(
                dag.waves
                    .iter()
                    .flat_map(|w| &w.jobs)
                    .any(|j| j.has_approval_gate),
                "Expected approval gate flag in Argo Workflows DAG preview"
            );
        }
    }

    // Verify zero secret literal leaks inside dag_preview JSON
    let secret_yaml = read_fixture("security/secret-literal-leak.yml");
    let leak_resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: secret_yaml,
        filename: Some("secret-literal-leak.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(leak_resp.ok);
    let dag_json = serde_json::to_string(&leak_resp.dag_preview).unwrap();
    for leak in [
        concat!("gh", "p_SyntheticTestTokenValue1234567890abcd"),
        "SuperSecretSyntheticPassword99",
        "AKIAIOSFODNN7EXAMPLE",
        concat!("sk_", "live_SyntheticStripeKey1234567890"),
        concat!("glp", "at-SyntheticGitLabToken987654"),
    ] {
        assert!(
            !dag_json.contains(leak),
            "LEAKED SECRET '{}' found in dag_preview JSON",
            leak
        );
    }
    assert!(
        leak_resp
            .dag_preview
            .waves
            .iter()
            .flat_map(|w| &w.jobs)
            .any(|j| j.secrets_count >= 1),
        "Expected redacted secrets counted on job node in dag_preview"
    );
}

#[test]
fn test_detect_platform_all_12_golden_fixtures_and_actions_disambiguation() {
    let fixtures: [(Platform, &str, &str); 12] = [
        (
            Platform::GithubActions,
            "github-actions/ci-cd.yml",
            ".github/workflows/ci-cd.yml",
        ),
        (
            Platform::GitlabCi,
            "gitlab-ci/.gitlab-ci.yml",
            ".gitlab-ci.yml",
        ),
        (
            Platform::ForgejoActions,
            "forgejo-actions/ci-cd.yml",
            ".forgejo/workflows/ci-cd.yml",
        ),
        (
            Platform::WoodpeckerCi,
            "woodpecker-ci/.woodpecker.yml",
            ".woodpecker.yml",
        ),
        (
            Platform::JenkinsDeclarative,
            "jenkins-declarative/ci-matrix.Jenkinsfile",
            "Jenkinsfile",
        ),
        (
            Platform::GiteaActions,
            "gitea-actions/ci-release.yml",
            ".gitea/workflows/ci-release.yml",
        ),
        (Platform::DroneCi, "drone-ci/ci-service.yml", ".drone.yml"),
        (
            Platform::AzurePipelines,
            "azure-pipelines/ci-cd.yml",
            "azure-pipelines.yml",
        ),
        (
            Platform::BitbucketPipelines,
            "bitbucket-pipelines/bitbucket-pipelines.yml",
            "bitbucket-pipelines.yml",
        ),
        (
            Platform::CircleCi,
            "circleci/config.yml",
            ".circleci/config.yml",
        ),
        (Platform::Tekton, "tekton/pipeline.yaml", "pipeline.yaml"),
        (
            Platform::ArgoWorkflows,
            "argo-workflows/workflow.yaml",
            "workflow.yaml",
        ),
    ];

    for (expected, rel, canonical_name) in &fixtures {
        let content = read_fixture(rel);

        // 1. Without filename hint
        let no_fn = detect_platform(&content, None);
        assert!(
            no_fn.detected,
            "Expected detection without filename for {}",
            rel
        );
        assert_eq!(
            no_fn.platform.as_deref(),
            Some(expected.id()),
            "Wrong platform without filename for {}: got {:?}",
            rel,
            no_fn
        );
        assert!(
            no_fn.confidence == "high" || no_fn.confidence == "medium",
            "Unexpected confidence '{}' for {}",
            no_fn.confidence,
            rel
        );
        assert_detect_reason_swiss_german_and_no_emojis(&no_fn);

        // 2. With canonical filename hint
        let with_fn = detect_platform(&content, Some(canonical_name));
        assert!(
            with_fn.detected,
            "Expected detection with filename '{}' for {}",
            canonical_name,
            rel
        );
        assert_eq!(
            with_fn.platform.as_deref(),
            Some(expected.id()),
            "Wrong platform with filename '{}' for {}: got {:?}",
            canonical_name,
            rel,
            with_fn
        );
        assert_eq!(
            with_fn.confidence, "high",
            "Expected high confidence with canonical filename '{}' for {}",
            canonical_name, rel
        );
        assert_detect_reason_swiss_german_and_no_emojis(&with_fn);
    }

    // 3. Neutral Actions YAML disambiguated purely by workflow path hint
    let neutral_actions = r#"
name: CI
on:
  push:
    branches: [main]
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: echo ok
"#;
    for (hint, expected_id) in [
        (".github/workflows/ci.yml", "github-actions"),
        (".forgejo/workflows/ci.yml", "forgejo-actions"),
        (".gitea/workflows/ci.yml", "gitea-actions"),
    ] {
        let res = detect_platform(neutral_actions, Some(hint));
        assert!(res.detected);
        assert_eq!(res.platform.as_deref(), Some(expected_id));
        assert_eq!(res.confidence, "high");
        assert_detect_reason_swiss_german_and_no_emojis(&res);
    }

    // 4. Empty & unrecognized inputs return detected=false cleanly
    for unknown in ["", "   \n", "hello: world\nfoo: bar\n"] {
        let res = detect_platform(unknown, None);
        assert!(!res.detected);
        assert_eq!(res.platform, None);
        assert_eq!(res.confidence, "none");
        assert_detect_reason_swiss_german_and_no_emojis(&res);
    }

    // 5. JSON API roundtrip
    let req_json = serde_json::json!({
        "input": read_fixture("tekton/pipeline.yaml"),
        "filename": "pipeline.yaml"
    })
    .to_string();
    let resp_json = detect_platform_json(&req_json);
    let parsed: DetectPlatformResponse = serde_json::from_str(&resp_json).unwrap();
    assert!(parsed.detected);
    assert_eq!(parsed.platform.as_deref(), Some("tekton"));
    assert_eq!(parsed.confidence, "high");
    assert_detect_reason_swiss_german_and_no_emojis(&parsed);
}

#[test]
fn test_v070_sanitized_source_and_supply_chain_refs() {
    // 1. All security fixtures must NEVER leak synthetic secrets into sanitized_source_yaml
    let sec_fixtures: [(&str, &str, &str); 5] = [
        ("github-actions", "security/secret-literal-leak.yml", concat!("gh", "p_SyntheticTestTokenValue1234567890abcd")),
        ("drone-ci", "security/drone-privileged-secret.yml", concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef")),
        ("bitbucket-pipelines", "security/bitbucket-oidc-secret.yml", concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef")),
        ("argo-workflows", "security/argo-privileged-secret.yaml", concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef")),
        ("jenkins-declarative", "security/scripted-jenkinsfile.Jenkinsfile", concat!("gh", "p_SyntheticScriptedJenkinsToken1234567890")),
    ];
    for (src, fixture, token) in sec_fixtures {
        let input = read_fixture(fixture);
        let dst = if src == "github-actions" { "gitlab-ci" } else { "github-actions" };
        let resp = convert_pipeline(ConvertRequest {
            source_platform: src.to_string(),
            target_platform: dst.to_string(),
            input_yaml: input,
            filename: None,
            options: ConvertOptions::default(),
        });
        assert!(resp.ok, "{} -> {} failed: {:?}", src, dst, resp.error);
        assert!(
            !resp.sanitized_source_yaml.contains(token),
            "LEAKED secret in sanitized_source_yaml for {}",
            fixture
        );
        assert!(
            resp.sanitized_source_yaml.contains("<REDACTED_SECRET_LITERAL>"),
            "Expected <REDACTED_SECRET_LITERAL> in sanitized_source_yaml for {}",
            fixture
        );
        assert_swiss_german_and_no_emojis(&resp);
    }

    // 2. Supply-chain pin audit classifies all 4 pin statuses cleanly with Swiss German DE
    let audit_yaml = r#"
name: Supply Chain Audit
on: [push]
jobs:
  build:
    runs-on: ubuntu-latest
    container: node:22-alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
    services:
      db:
        image: postgres:latest
    steps:
      - uses: actions/checkout@b4ffde65f46336ab88eb53be808477a3936bae11
      - uses: actions/setup-node@v4
      - uses: ./.github/actions/local-helper
      - uses: some-org/floating-action@main
      - run: echo ok
"#;
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: audit_yaml.to_string(),
        filename: Some(".github/workflows/audit.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok);
    assert!(resp.sanitized_source_yaml.contains("Supply Chain Audit"));
    assert!(resp.supply_chain_refs.iter().any(|r| r.pin_status == "sha_pinned" && r.risk == "low"));
    assert!(resp.supply_chain_refs.iter().any(|r| r.pin_status == "version_tagged" && r.risk == "medium"));
    assert!(resp.supply_chain_refs.iter().any(|r| r.pin_status == "unpinned_floating" && r.risk == "high"));
    assert!(resp.supply_chain_refs.iter().any(|r| r.pin_status == "local_relative" && r.risk == "low"));
    for r in &resp.supply_chain_refs {
        assert!(!r.recommendation_de.contains('ß'), "Found eszett in recommendation_de: {}", r.recommendation_de);
    }
    assert_swiss_german_and_no_emojis(&resp);
}

#[test]
fn test_v080_secret_checklist_export_and_zero_leak_all_security_fixtures() {
    let sec_fixtures: [(&str, &str, &str); 5] = [
        ("github-actions", "security/secret-literal-leak.yml", concat!("gh", "p_SyntheticTestTokenValue1234567890abcd")),
        ("drone-ci", "security/drone-privileged-secret.yml", concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef")),
        ("bitbucket-pipelines", "security/bitbucket-oidc-secret.yml", concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef")),
        ("argo-workflows", "security/argo-privileged-secret.yaml", concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef")),
        ("jenkins-declarative", "security/scripted-jenkinsfile.Jenkinsfile", concat!("gh", "p_SyntheticScriptedJenkinsToken1234567890")),
    ];

    for (src, fixture, token) in sec_fixtures {
        let input = read_fixture(fixture);
        let dst = if src == "github-actions" { "gitlab-ci" } else { "github-actions" };
        let resp = convert_pipeline(ConvertRequest {
            source_platform: src.to_string(),
            target_platform: dst.to_string(),
            input_yaml: input,
            filename: None,
            options: ConvertOptions::default(),
        });
        assert!(resp.ok, "{} -> {} failed: {:?}", src, dst, resp.error);
        assert!(
            resp.secret_checklist.total_secrets >= 1,
            "Expected >= 1 secret checklist item for {}",
            fixture
        );
        assert!(
            resp.secret_checklist.rotation_required_count >= 1,
            "Expected rotation_required_count >= 1 for hardcoded secret fixture {}",
            fixture
        );
        assert!(
            !resp.secret_checklist.env_example.contains(token),
            "CRITICAL: env_example leaked secret for {}",
            fixture
        );
        assert!(
            !resp.secret_checklist.setup_script.contains(token),
            "CRITICAL: setup_script leaked secret for {}",
            fixture
        );
        assert!(resp.secret_checklist.env_example.contains("<SET_SECRET_VALUE_LOCALLY>"));
        for item in &resp.secret_checklist.items {
            assert!(!item.setup_hint_de.contains('ß'), "Found eszett in setup_hint_de: {}", item.setup_hint_de);
            assert!(!item.target_cli_command.contains(token));
        }
    }

    // Golden GitHub Actions -> Tekton produces kubectl secret setup commands with zero leaked values
    let gha = read_fixture("github-actions/ci-cd.yml");
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "tekton".to_string(),
        input_yaml: gha,
        filename: Some(".github/workflows/ci-cd.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok);
    assert!(resp.secret_checklist.total_secrets >= 2);
    assert_eq!(resp.secret_checklist.rotation_required_count, 0);
    assert!(resp.secret_checklist.setup_script.contains("kubectl create secret generic pipeline-secrets"));
    assert!(resp.secret_checklist.env_example.contains("POSTGRES_TEST_PASSWORD=<SET_SECRET_VALUE_LOCALLY>"));
}

#[test]
fn test_sarif_convert_and_validate_exports_are_deterministic_and_zero_secret() {
    let raw_tokens = [
        concat!("gh", "p_SyntheticTestTokenValue1234567890abcd"),
        "SuperSecretSyntheticPassword99",
        "AKIAIOSFODNN7EXAMPLE",
        concat!("sk_", "live_SyntheticStripeKey1234567890"),
        concat!("glp", "at-SyntheticGitLabToken987654"),
    ];
    let input = read_fixture("security/secret-literal-leak.yml");

    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: input.clone(),
        filename: Some(".github/workflows/secret-test.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok);
    assert_eq!(resp.readiness, Readiness::Blocked);

    let sarif_en =
        pipeline_core::build_sarif_report(&resp, "en", Some(".github/workflows/secret-test.yml"));
    let sarif_de =
        pipeline_core::build_sarif_report(&resp, "de", Some(".github/workflows/secret-test.yml"));

    for token in raw_tokens {
        assert!(!sarif_en.contains(token), "CRITICAL: SARIF EN leaked secret!");
        assert!(!sarif_de.contains(token), "CRITICAL: SARIF DE leaked secret!");
    }
    assert!(!sarif_de.contains('ß'), "SARIF DE must use Swiss German without eszett");

    let parsed: serde_json::Value = serde_json::from_str(&sarif_en).expect("valid SARIF JSON");
    assert_eq!(parsed["version"], "2.1.0");
    assert_eq!(
        parsed["$schema"],
        "https://json.schemastore.org/sarif-2.1.0.json"
    );
    let run = &parsed["runs"][0];
    assert_eq!(run["tool"]["driver"]["name"], "ZeroLog Pipeline Converter");
    assert_eq!(run["tool"]["driver"]["version"], ENGINE_VERSION);
    assert_eq!(run["properties"]["local_only"], true);
    assert_eq!(run["properties"]["readiness"], "blocked");
    assert!(run["properties"]["secret_literals_redacted"].as_u64().unwrap_or(0) >= 1);

    let results = run["results"].as_array().expect("SARIF results array");
    assert!(
        results
            .iter()
            .any(|r| r["ruleId"] == "PL-SEC-SECRET-LITERAL" && r["level"] == "error"),
        "Expected PL-SEC-SECRET-LITERAL error in SARIF results"
    );
    assert!(
        results.iter().any(|r| {
            r["locations"][0]["physicalLocation"]["artifactLocation"]["uri"]
                == ".github/workflows/secret-test.yml"
        }),
        "Expected custom source artifact URI in SARIF locations"
    );

    // Rules must be deduplicated
    let rules = run["tool"]["driver"]["rules"]
        .as_array()
        .expect("SARIF rules array");
    let mut seen_ids = std::collections::HashSet::new();
    for rule in rules {
        let id = rule["id"].as_str().unwrap_or_default();
        assert!(seen_ids.insert(id.to_string()), "Duplicate SARIF rule id: {}", id);
    }

    // Standalone validate_pipeline includes supply_chain_refs and exports zero-secret SARIF 2.1.0
    let val = validate_pipeline(
        "github-actions",
        &input,
        Some(".github/workflows/secret-test.yml"),
        false,
    );
    assert!(!val.ok);
    assert!(val.secret_literals_detected >= 1);
    assert!(
        !val.supply_chain_refs.is_empty(),
        "Expected supply_chain_refs in ValidateResponse"
    );

    let val_sarif = pipeline_core::build_validate_sarif_report(
        &val,
        "de",
        Some(".github/workflows/secret-test.yml"),
    );
    for token in raw_tokens {
        assert!(!val_sarif.contains(token), "CRITICAL: Validate SARIF leaked secret!");
    }
    assert!(!val_sarif.contains('ß'), "Validate SARIF DE must use Swiss German without eszett");
    let val_parsed: serde_json::Value =
        serde_json::from_str(&val_sarif).expect("valid Validate SARIF JSON");
    assert_eq!(val_parsed["version"], "2.1.0");
    assert_eq!(val_parsed["runs"][0]["properties"]["ok"], false);
    assert!(
        val_parsed["runs"][0]["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["ruleId"] == "PL-SEC-SECRET-LITERAL"),
        "Expected PL-SEC-SECRET-LITERAL in validate SARIF"
    );
}

#[test]
fn test_rust_build_dag_mermaid_is_deterministic_and_zero_secret() {
    let gha = read_fixture("github-actions/ci-cd.yml");
    let resp = convert_pipeline(ConvertRequest {
        source_platform: "github-actions".to_string(),
        target_platform: "gitlab-ci".to_string(),
        input_yaml: gha,
        filename: Some(".github/workflows/ci-cd.yml".to_string()),
        options: ConvertOptions::default(),
    });
    assert!(resp.ok);
    let mmd = pipeline_core::build_dag_mermaid(
        &resp.dag_preview,
        &resp.source_platform,
        &resp.target_platform,
    );
    assert!(mmd.contains("flowchart LR"));
    assert!(mmd.contains("subgraph wave_1[\"Wave 1\"]"));
    assert!(mmd.contains("-->"), "Expected dependency arrows in Mermaid DAG:\n{}", mmd);
    assert!(mmd.contains("Approval Gate"));
}




