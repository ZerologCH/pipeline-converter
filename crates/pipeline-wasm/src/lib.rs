use wasm_bindgen::prelude::*;

/// Convert a CI/CD pipeline according to the ZeroLog `ConvertRequest` JSON contract.
/// Runs 100% locally in-memory without network access.
#[wasm_bindgen]
pub fn convert_pipeline(req_json: &str) -> String {
    pipeline_core::convert_pipeline_json(req_json)
}

/// Return engine metadata JSON (`EngineMetadata` contract).
#[wasm_bindgen]
pub fn engine_metadata() -> String {
    let meta = pipeline_core::engine_metadata();
    serde_json::to_string(&meta)
        .unwrap_or_else(|_| "{\"engine_version\":\"0.9.0\",\"directions_count\":132}".to_string())
}

/// Auto-detect CI/CD platform from raw pipeline input and optional filename hint.
/// Returns `DetectPlatformResponse` JSON; runs 100% locally in-memory without network access.
#[wasm_bindgen]
pub fn detect_platform(input: &str, filename: Option<String>) -> String {
    let resp = pipeline_core::detect_platform(input, filename.as_deref());
    serde_json::to_string(&resp).unwrap_or_else(|_| {
        "{\"detected\":false,\"platform\":null,\"confidence\":\"none\",\"reason_en\":\"Serialization error\",\"reason_de\":\"Serialisierungsfehler\"}"
            .to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_engine_metadata_json() {
        let json = engine_metadata();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v["engine_version"], "0.9.0");
        assert_eq!(v["ir_schema_version"], "pipeline-ir/v1");
        assert_eq!(v["directions_count"], 132);
        assert_eq!(v["platforms"].as_array().unwrap().len(), 12);
    }

    #[test]
    fn wasm_convert_pipeline_json() {
        let req = serde_json::json!({
            "source_platform": "github-actions",
            "target_platform": "woodpecker-ci",
            "input_yaml": "name: Demo\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ok\n"
        })
        .to_string();
        let resp = convert_pipeline(&req);
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["engine_version"], "0.9.0");
        assert_eq!(v["target_filename"], ".woodpecker.yml");
        assert_eq!(v["manifest"]["local_only"], true);
        assert_eq!(v["dag_preview"]["total_waves"], 1);
        assert_eq!(v["dag_preview"]["total_edges"], 0);
        assert_eq!(v["dag_preview"]["has_cycle"], false);
    }

    #[test]
    fn wasm_convert_gitea_to_drone_json() {
        let req = serde_json::json!({
            "source_platform": "gitea-actions",
            "target_platform": "drone-ci",
            "input_yaml": "name: Gitea Demo\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo ok\n"
        })
        .to_string();
        let resp = convert_pipeline(&req);
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["engine_version"], "0.9.0");
        assert_eq!(v["target_filename"], ".drone.yml");
        assert!(v["output_yaml"].as_str().unwrap().contains("kind: pipeline"));
    }

    #[test]
    fn wasm_convert_azure_to_bitbucket_json() {
        let req = serde_json::json!({
            "source_platform": "azure-pipelines",
            "target_platform": "bitbucket-pipelines",
            "input_yaml": "trigger:\n  - main\npool:\n  vmImage: ubuntu-latest\nstages:\n  - stage: build\n    jobs:\n      - job: test\n        steps:\n          - bash: echo ok\n"
        })
        .to_string();
        let resp = convert_pipeline(&req);
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["engine_version"], "0.9.0");
        assert_eq!(v["target_filename"], "bitbucket-pipelines.yml");
        assert!(v["output_yaml"].as_str().unwrap().contains("pipelines:"));
    }

    #[test]
    fn wasm_convert_circleci_to_argo_json() {
        let req = serde_json::json!({
            "source_platform": "circleci",
            "target_platform": "argo-workflows",
            "input_yaml": "version: 2.1\njobs:\n  test:\n    docker:\n      - image: cimg/node:20.11\n    steps:\n      - checkout\n      - run: npm test\nworkflows:\n  ci:\n    jobs:\n      - test\n"
        })
        .to_string();
        let resp = convert_pipeline(&req);
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["engine_version"], "0.9.0");
        assert_eq!(v["target_filename"], "workflow.yaml");
        let out = v["output_yaml"].as_str().unwrap();
        assert!(out.contains("apiVersion: argoproj.io/v1alpha1"));
        assert!(out.contains("kind: Workflow"));
    }

    #[test]
    fn wasm_convert_tekton_to_github_actions_json() {
        let req = serde_json::json!({
            "source_platform": "tekton",
            "target_platform": "github-actions",
            "input_yaml": "apiVersion: tekton.dev/v1\nkind: Pipeline\nmetadata:\n  name: demo\nspec:\n  tasks:\n    - name: test\n      taskSpec:\n        steps:\n          - name: run-tests\n            image: node:20-alpine\n            script: |\n              echo ok\n"
        })
        .to_string();
        let resp = convert_pipeline(&req);
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["engine_version"], "0.9.0");
        assert_eq!(v["target_filename"], ".github/workflows/converted.yml");
        let out = v["output_yaml"].as_str().unwrap();
        assert!(out.contains("jobs:"));
        assert!(out.contains("echo ok"));
    }

    #[test]
    fn wasm_dag_preview_multi_wave_and_edges() {
        let req = serde_json::json!({
            "source_platform": "github-actions",
            "target_platform": "gitlab-ci",
            "input_yaml": "name: Multi Wave\non: [push]\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo lint\n  test:\n    needs: lint\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo test\n  deploy:\n    needs: test\n    environment: production\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo deploy\n"
        })
        .to_string();
        let resp = convert_pipeline(&req);
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["dag_preview"]["total_waves"], 3);
        assert_eq!(v["dag_preview"]["total_edges"], 2);
        assert_eq!(v["dag_preview"]["critical_path_len"], 3);
        assert_eq!(v["dag_preview"]["has_cycle"], false);
        assert_eq!(v["dag_preview"]["waves"][0]["wave_index"], 1);
        assert_eq!(v["dag_preview"]["waves"][0]["jobs"][0]["id"], "lint");
        assert_eq!(v["dag_preview"]["waves"][2]["jobs"][0]["id"], "deploy");
        assert_eq!(
            v["dag_preview"]["waves"][2]["jobs"][0]["has_approval_gate"],
            true
        );
    }

    #[test]
    fn wasm_detect_platform_json() {
        let out = detect_platform(
            "apiVersion: argoproj.io/v1alpha1\nkind: Workflow\nspec:\n  entrypoint: main\n  templates:\n    - name: main\n",
            None,
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["detected"], true);
        assert_eq!(v["platform"], "argo-workflows");
        assert_eq!(v["confidence"], "high");
        assert!(!v["reason_de"].as_str().unwrap().contains('ß'));

        let out_forgejo = detect_platform(
            "name: CI\non: [push]\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n",
            Some(".forgejo/workflows/ci.yml".to_string()),
        );
        let vf: serde_json::Value = serde_json::from_str(&out_forgejo).unwrap();
        assert_eq!(vf["detected"], true);
        assert_eq!(vf["platform"], "forgejo-actions");
    }

    #[test]
    fn wasm_sanitized_source_and_supply_chain_refs() {
        let secret = concat!("gh", "p_TESTLITERALSECRETVALUE1234567890abcdef");
        let yaml = format!(
            "name: Audit\non: [push]\njobs:\n  build:\n    runs-on: ubuntu-latest\n    container: ubuntu:latest\n    env:\n      API_TOKEN: \"{}\"\n    steps:\n      - uses: actions/checkout@v4\n      - run: echo ok\n",
            secret
        );
        let req = serde_json::json!({
            "source_platform": "github-actions",
            "target_platform": "gitlab-ci",
            "input_yaml": yaml
        })
        .to_string();
        let resp = convert_pipeline(&req);
        let v: serde_json::Value = serde_json::from_str(&resp).unwrap();
        assert_eq!(v["ok"], true);
        let sanitized = v["sanitized_source_yaml"].as_str().unwrap();
        assert!(!sanitized.contains(secret));
        assert!(sanitized.contains("<REDACTED_SECRET_LITERAL>"));
        let refs = v["supply_chain_refs"].as_array().unwrap();
        assert!(refs.iter().any(|r| r["reference"] == "actions/checkout@v4" && r["pin_status"] == "version_tagged"));
        assert!(refs.iter().any(|r| r["reference"] == "ubuntu:latest" && r["pin_status"] == "unpinned_floating" && r["risk"] == "high"));
        assert_eq!(v["secret_checklist"]["total_secrets"], 1);
        assert_eq!(v["secret_checklist"]["rotation_required_count"], 1);
        let env_ex = v["secret_checklist"]["env_example"].as_str().unwrap();
        let setup_sh = v["secret_checklist"]["setup_script"].as_str().unwrap();
        assert!(!env_ex.contains(secret));
        assert!(!setup_sh.contains(secret));
        assert!(env_ex.contains("API_TOKEN=<SET_SECRET_VALUE_LOCALLY>"));
        assert!(setup_sh.contains("glab variable set API_TOKEN"));
    }
}
