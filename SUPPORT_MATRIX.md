# Support Matrix — ZeroLog Pipeline Converter

This matrix documents the honest, verified conversion fidelity for all 12/12 active CI/CD platforms (132 directed conversion pairs, v0.14.0 / Engine `0.9.0` — completing the ZeroLog Public Good Masterplan v2 §8 platform milestone with Interactive Execution DAG Preview & Mermaid `.mmd` Export [Web + CLI `--mermaid`], Local 12-Platform Source Auto-Detection, Redacted Side-by-Side Compare, Interactive Supply-Chain Pin-Status/Kind Audit, Instant Search & CSV Export, Secret Setup & Rotation Checklist incl. per-secret CLI copy, OASIS SARIF 2.1.0 Security & Migration Audit Export [Web + CLI `convert`/`validate --sarif`], Instant Diagnostics Search, PR Migration Checklist Export, Deep-Linkable `#tab=` Navigation, and WAI-ARIA Keyboard Accessibility). No unsupported feature is claimed as working.

## Status Definitions

| Status | Meaning |
|---|---|
| `exact` | Direct semantic equivalent in the target platform; translated without loss. |
| `equivalent_with_conditions` | Semantically equivalent once target-side prerequisites are configured (e.g., creating named secrets, Kubernetes `Secret` objects, mapping runner labels, configuring container images). |
| `partial` | Core workflow structure is converted, but platform idioms or edge-case behaviors differ and require human review. |
| `unsupported` | Target platform lacks a native equivalent in config; emitted with explicit diagnostic and manual remediation guidance. |
| `blocked` | Security-critical boundary (literal secret, protected environment approval gate, CircleCI `type: approval`, Argo `suspend: {}`, least-privilege token/OIDC permission loss, `privileged: true` / Kubernetes `securityContext.privileged: true` escalation, or Scripted Jenkinsfile static-only analysis) prevents automatic production readiness; flagged as a blocker. |

---

## 1. Active Conversion Directions (132 Active Pairs)

| # | Direction | Source File Convention | Target File Convention | Native Validation |
|---|---|---|---|---|
| 1 | GitHub Actions -> GitLab CI | `.github/workflows/*.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 2 | GitHub Actions -> Forgejo Actions | `.github/workflows/*.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 3 | GitHub Actions -> Woodpecker CI | `.github/workflows/*.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 4 | GitHub Actions -> Jenkins (Declarative) | `.github/workflows/*.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 5 | GitHub Actions -> Gitea Actions | `.github/workflows/*.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 6 | GitHub Actions -> Drone CI | `.github/workflows/*.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 7 | GitHub Actions -> Azure DevOps Pipelines | `.github/workflows/*.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 8 | GitHub Actions -> Bitbucket Pipelines | `.github/workflows/*.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 9 | GitHub Actions -> CircleCI | `.github/workflows/*.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 10 | GitHub Actions -> Tekton Pipelines | `.github/workflows/*.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 11 | GitHub Actions -> Argo Workflows | `.github/workflows/*.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 12 | GitLab CI -> GitHub Actions | `.gitlab-ci.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 13 | GitLab CI -> Forgejo Actions | `.gitlab-ci.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 14 | GitLab CI -> Woodpecker CI | `.gitlab-ci.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 15 | GitLab CI -> Jenkins (Declarative) | `.gitlab-ci.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 16 | GitLab CI -> Gitea Actions | `.gitlab-ci.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 17 | GitLab CI -> Drone CI | `.gitlab-ci.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 18 | GitLab CI -> Azure DevOps Pipelines | `.gitlab-ci.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 19 | GitLab CI -> Bitbucket Pipelines | `.gitlab-ci.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 20 | GitLab CI -> CircleCI | `.gitlab-ci.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 21 | GitLab CI -> Tekton Pipelines | `.gitlab-ci.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 22 | GitLab CI -> Argo Workflows | `.gitlab-ci.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 23 | Forgejo Actions -> GitHub Actions | `.forgejo/workflows/*.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 24 | Forgejo Actions -> GitLab CI | `.forgejo/workflows/*.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 25 | Forgejo Actions -> Woodpecker CI | `.forgejo/workflows/*.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 26 | Forgejo Actions -> Jenkins (Declarative) | `.forgejo/workflows/*.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 27 | Forgejo Actions -> Gitea Actions | `.forgejo/workflows/*.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 28 | Forgejo Actions -> Drone CI | `.forgejo/workflows/*.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 29 | Forgejo Actions -> Azure DevOps Pipelines | `.forgejo/workflows/*.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 30 | Forgejo Actions -> Bitbucket Pipelines | `.forgejo/workflows/*.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 31 | Forgejo Actions -> CircleCI | `.forgejo/workflows/*.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 32 | Forgejo Actions -> Tekton Pipelines | `.forgejo/workflows/*.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 33 | Forgejo Actions -> Argo Workflows | `.forgejo/workflows/*.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 34 | Woodpecker CI -> GitHub Actions | `.woodpecker.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 35 | Woodpecker CI -> GitLab CI | `.woodpecker.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 36 | Woodpecker CI -> Forgejo Actions | `.woodpecker.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 37 | Woodpecker CI -> Jenkins (Declarative) | `.woodpecker.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 38 | Woodpecker CI -> Gitea Actions | `.woodpecker.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 39 | Woodpecker CI -> Drone CI | `.woodpecker.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 40 | Woodpecker CI -> Azure DevOps Pipelines | `.woodpecker.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 41 | Woodpecker CI -> Bitbucket Pipelines | `.woodpecker.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 42 | Woodpecker CI -> CircleCI | `.woodpecker.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 43 | Woodpecker CI -> Tekton Pipelines | `.woodpecker.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 44 | Woodpecker CI -> Argo Workflows | `.woodpecker.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 45 | Jenkins (Declarative) -> GitHub Actions | `Jenkinsfile` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 46 | Jenkins (Declarative) -> GitLab CI | `Jenkinsfile` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 47 | Jenkins (Declarative) -> Forgejo Actions | `Jenkinsfile` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 48 | Jenkins (Declarative) -> Woodpecker CI | `Jenkinsfile` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 49 | Jenkins (Declarative) -> Gitea Actions | `Jenkinsfile` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 50 | Jenkins (Declarative) -> Drone CI | `Jenkinsfile` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 51 | Jenkins (Declarative) -> Azure DevOps Pipelines | `Jenkinsfile` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 52 | Jenkins (Declarative) -> Bitbucket Pipelines | `Jenkinsfile` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 53 | Jenkins (Declarative) -> CircleCI | `Jenkinsfile` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 54 | Jenkins (Declarative) -> Tekton Pipelines | `Jenkinsfile` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 55 | Jenkins (Declarative) -> Argo Workflows | `Jenkinsfile` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 56 | Gitea Actions -> GitHub Actions | `.gitea/workflows/*.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 57 | Gitea Actions -> GitLab CI | `.gitea/workflows/*.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 58 | Gitea Actions -> Forgejo Actions | `.gitea/workflows/*.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 59 | Gitea Actions -> Woodpecker CI | `.gitea/workflows/*.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 60 | Gitea Actions -> Jenkins (Declarative) | `.gitea/workflows/*.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 61 | Gitea Actions -> Drone CI | `.gitea/workflows/*.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 62 | Gitea Actions -> Azure DevOps Pipelines | `.gitea/workflows/*.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 63 | Gitea Actions -> Bitbucket Pipelines | `.gitea/workflows/*.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 64 | Gitea Actions -> CircleCI | `.gitea/workflows/*.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 65 | Gitea Actions -> Tekton Pipelines | `.gitea/workflows/*.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 66 | Gitea Actions -> Argo Workflows | `.gitea/workflows/*.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 67 | Drone CI -> GitHub Actions | `.drone.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 68 | Drone CI -> GitLab CI | `.drone.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 69 | Drone CI -> Forgejo Actions | `.drone.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 70 | Drone CI -> Woodpecker CI | `.drone.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 71 | Drone CI -> Jenkins (Declarative) | `.drone.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 72 | Drone CI -> Gitea Actions | `.drone.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 73 | Drone CI -> Azure DevOps Pipelines | `.drone.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 74 | Drone CI -> Bitbucket Pipelines | `.drone.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 75 | Drone CI -> CircleCI | `.drone.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 76 | Drone CI -> Tekton Pipelines | `.drone.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 77 | Drone CI -> Argo Workflows | `.drone.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 78 | Azure DevOps Pipelines -> GitHub Actions | `azure-pipelines.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 79 | Azure DevOps Pipelines -> GitLab CI | `azure-pipelines.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 80 | Azure DevOps Pipelines -> Forgejo Actions | `azure-pipelines.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 81 | Azure DevOps Pipelines -> Woodpecker CI | `azure-pipelines.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 82 | Azure DevOps Pipelines -> Jenkins (Declarative) | `azure-pipelines.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 83 | Azure DevOps Pipelines -> Gitea Actions | `azure-pipelines.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 84 | Azure DevOps Pipelines -> Drone CI | `azure-pipelines.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 85 | Azure DevOps Pipelines -> Bitbucket Pipelines | `azure-pipelines.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 86 | Azure DevOps Pipelines -> CircleCI | `azure-pipelines.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 87 | Azure DevOps Pipelines -> Tekton Pipelines | `azure-pipelines.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 88 | Azure DevOps Pipelines -> Argo Workflows | `azure-pipelines.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 89 | Bitbucket Pipelines -> GitHub Actions | `bitbucket-pipelines.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 90 | Bitbucket Pipelines -> GitLab CI | `bitbucket-pipelines.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 91 | Bitbucket Pipelines -> Forgejo Actions | `bitbucket-pipelines.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 92 | Bitbucket Pipelines -> Woodpecker CI | `bitbucket-pipelines.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 93 | Bitbucket Pipelines -> Jenkins (Declarative) | `bitbucket-pipelines.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 94 | Bitbucket Pipelines -> Gitea Actions | `bitbucket-pipelines.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 95 | Bitbucket Pipelines -> Drone CI | `bitbucket-pipelines.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 96 | Bitbucket Pipelines -> Azure DevOps Pipelines | `bitbucket-pipelines.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 97 | Bitbucket Pipelines -> CircleCI | `bitbucket-pipelines.yml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 98 | Bitbucket Pipelines -> Tekton Pipelines | `bitbucket-pipelines.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 99 | Bitbucket Pipelines -> Argo Workflows | `bitbucket-pipelines.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 100 | CircleCI -> GitHub Actions | `.circleci/config.yml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 101 | CircleCI -> GitLab CI | `.circleci/config.yml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 102 | CircleCI -> Forgejo Actions | `.circleci/config.yml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 103 | CircleCI -> Woodpecker CI | `.circleci/config.yml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 104 | CircleCI -> Jenkins (Declarative) | `.circleci/config.yml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 105 | CircleCI -> Gitea Actions | `.circleci/config.yml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 106 | CircleCI -> Drone CI | `.circleci/config.yml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 107 | CircleCI -> Azure DevOps Pipelines | `.circleci/config.yml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 108 | CircleCI -> Bitbucket Pipelines | `.circleci/config.yml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 109 | CircleCI -> Tekton Pipelines | `.circleci/config.yml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |
| 110 | CircleCI -> Argo Workflows | `.circleci/config.yml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 111 | Tekton Pipelines -> GitHub Actions | `pipeline.yaml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 112 | Tekton Pipelines -> GitLab CI | `pipeline.yaml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 113 | Tekton Pipelines -> Forgejo Actions | `pipeline.yaml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 114 | Tekton Pipelines -> Woodpecker CI | `pipeline.yaml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 115 | Tekton Pipelines -> Jenkins (Declarative) | `pipeline.yaml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 116 | Tekton Pipelines -> Gitea Actions | `pipeline.yaml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 117 | Tekton Pipelines -> Drone CI | `pipeline.yaml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 118 | Tekton Pipelines -> Azure DevOps Pipelines | `pipeline.yaml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 119 | Tekton Pipelines -> Bitbucket Pipelines | `pipeline.yaml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 120 | Tekton Pipelines -> CircleCI | `pipeline.yaml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 121 | Tekton Pipelines -> Argo Workflows | `pipeline.yaml` | `workflow.yaml` | Argo Workflows v1alpha1 static schema & DAG validator |
| 122 | Argo Workflows -> GitHub Actions | `workflow.yaml` | `.github/workflows/*.yml` | `actionlint` 1.7.12 |
| 123 | Argo Workflows -> GitLab CI | `workflow.yaml` | `.gitlab-ci.yml` | GitLab CI JSON Schema (draft-07 via Ajv) |
| 124 | Argo Workflows -> Forgejo Actions | `workflow.yaml` | `.forgejo/workflows/*.yml` | `actionlint` 1.7.12 |
| 125 | Argo Workflows -> Woodpecker CI | `workflow.yaml` | `.woodpecker.yml` | `woodpecker-cli lint` 3.21.0 |
| 126 | Argo Workflows -> Jenkins (Declarative) | `workflow.yaml` | `Jenkinsfile` | Jenkins Declarative static validator |
| 127 | Argo Workflows -> Gitea Actions | `workflow.yaml` | `.gitea/workflows/*.yml` | `actionlint` 1.7.12 |
| 128 | Argo Workflows -> Drone CI | `workflow.yaml` | `.drone.yml` | Drone CI 1.x static schema & DAG validator |
| 129 | Argo Workflows -> Azure DevOps Pipelines | `workflow.yaml` | `azure-pipelines.yml` | Azure DevOps Pipelines static schema & DAG validator |
| 130 | Argo Workflows -> Bitbucket Pipelines | `workflow.yaml` | `bitbucket-pipelines.yml` | Bitbucket Pipelines static schema & DAG validator |
| 131 | Argo Workflows -> CircleCI | `workflow.yaml` | `.circleci/config.yml` | CircleCI 2.1 static schema & DAG validator |
| 132 | Argo Workflows -> Tekton Pipelines | `workflow.yaml` | `pipeline.yaml` | Tekton Pipelines v1/v1beta1 static schema & DAG validator |

---

## 2. Feature-by-Feature Matrix (All 12 Active Platforms)

### 2.1 From GitHub Actions

| Feature | -> GitLab CI | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Jobs & shell `run:` steps | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Multi-step jobs map to GitLab scripts, CircleCI `jobs`/`steps`, Tekton `taskSpec.steps`, Argo `script`/`container` templates, Azure `stages`/`jobs`, Bitbucket `step.script`, and Declarative `stage(...)` |
| DAG dependencies (`needs:`) | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | CircleCI uses `workflows` + `requires:`; Tekton uses `runAfter:`; Argo uses `dag.tasks` + `dependencies:`; Azure uses `dependsOn:`; Bitbucket maps topological waves |
| Triggers (`push`, `pull_request`, tags) | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | CircleCI uses workflow `filters:`; Tekton Triggers / Argo Events require separate Kubernetes trigger CRDs |
| Cron schedules (`schedule:`) | `partial` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `partial` | `exact` | `partial` | `partial` | `partial` | `equivalent_with_conditions` | Azure maps to `schedules:`; Argo maps to `CronWorkflow` note; GitLab, Drone, Bitbucket, CircleCI, and Tekton configure schedules externally or via Trigger/Cron CRDs |
| Manual trigger (`workflow_dispatch`) | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Maps to `when: manual`, `event: manual`, `trigger: none` + `parameters:`, CircleCI `parameters:`, Tekton `PipelineRun`, or Argo `Workflow` parameters |
| Runner labels (`runs-on:`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `pool: vmImage`, container `image:`, CircleCI `docker:`/`resource_class`, Kubernetes `nodeSelector`, `tags:`, `labels:`, or `agent` |
| Container & `services:` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | CircleCI maps multi-image `docker:` sidecars; Tekton maps `sidecars:`; Argo maps `sidecars:` on templates |
| Build matrix (`strategy.matrix`) | `equivalent_with_conditions` | `exact` | `partial` | `equivalent_with_conditions` | `exact` | `unsupported` | `exact` | `partial` | `exact` | `partial` | `exact` | CircleCI uses workflow `matrix:`; Argo uses `withItems`/`withParam`; Tekton uses `matrix:` (v1) or expanded tasks |
| Artifacts (`upload-artifact` / `download-artifact`) | `equivalent_with_conditions` | `exact` | `partial` | `equivalent_with_conditions` | `exact` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | CircleCI maps to `store_artifacts`; Tekton uses shared `workspaces`; Argo maps to `outputs.artifacts` (bucket config required) |
| Caching (`actions/cache`) | `equivalent_with_conditions` | `exact` | `partial` | `partial` | `exact` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | CircleCI maps to `restore_cache`/`save_cache`; Tekton & Argo rely on PVC/workspace or external cache storage |
| Plain environment variables (`env:`) | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Global, job/stage/task, and step scopes preserved |
| Secret references (`secrets.FOO`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Names transferred (`$(FOO)`, `$FOO`, `from_secret: foo`, `credentials('FOO')`, Kubernetes `valueFrom.secretKeyRef`), never values |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| Conditional expressions (`if:`) | `partial` | `exact` | `partial` | `partial` | `exact` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | Complex GitHub expression functions flagged with `PL-EXP-UNMAPPED-CONTEXT` |
| Reusable workflows / `uses:` actions | `partial` | `equivalent_with_conditions` | `unsupported` | `partial` | `equivalent_with_conditions` | `unsupported` | `partial` | `partial` | `partial` | `partial` | `partial` | Third-party actions flagged for native replacement (CircleCI Orbs, Tekton `taskRef`, Argo `templateRef`, Azure `task:`, Bitbucket `pipe:`) |
| Protected environments & approval gates | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-APPROVAL-GATE`: CircleCI emits `type: approval`, Argo emits `suspend: {}`, reviewer RBAC requires manual verification |
| Granular token `permissions:` | `blocked` | `equivalent_with_conditions` | `blocked` | `blocked` | `equivalent_with_conditions` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-PERMISSIONS-LOSS` when target lacks per-job YAML/DSL token scoping (Kubernetes `ServiceAccount` RBAC / OIDC noted separately) |
| Supply-chain SHA pins (`uses: org/act@<sha>`) | `partial` | `exact` | `partial` | `partial` | `exact` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | Preserved on Forgejo/Gitea; flagged when translating to images/tasks/scripts |

### 2.2 From GitLab CI

| Feature | -> GitHub | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Stages, jobs & `script:` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Stage order converted to explicit `needs:` / `depends_on:` / `dependsOn:` / `requires:` / `runAfter:` / `dependencies:` DAG edges |
| Explicit DAG (`needs:`) | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | Cycles rejected with `PL-DAG-CYCLE`; CircleCI `requires:`, Tekton `runAfter:`, Argo `dependencies:` map DAGs directly |
| `before_script` / `after_script` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `after_script` mapped to `if: always()`, `when: always`, Tekton `finally`, Argo `onExit`, Bitbucket `after-script:`, or Jenkins `post { always }` |
| `workflow:rules` / `rules:` / `only`/`except` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | Branch/tag/MR triggers mapped; complex regex rules flagged for review |
| `image:` & `services:` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Mapped directly to container images and service/sidecar definitions (`docker:` on CircleCI, `sidecars:` on Tekton/Argo) |
| `parallel:matrix` | `exact` | `exact` | `partial` | `equivalent_with_conditions` | `exact` | `unsupported` | `exact` | `partial` | `exact` | `partial` | `exact` | Maps cleanly to `strategy.matrix`, CircleCI `matrix:`, Argo `withItems`, and Jenkins `matrix` |
| `artifacts:paths` & `expire_in` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | Maps to `actions/upload-artifact`, CircleCI `store_artifacts`, Argo `outputs.artifacts`, Tekton `workspaces` |
| `cache:key` / `paths` / `policy` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Mapped to `actions/cache`, `Cache@2`, Bitbucket `definitions.caches`, or CircleCI `restore_cache`/`save_cache` |
| `variables:` (plain & secret refs) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Secret-like `$VAR` references mapped to `secrets.*`, `$(VAR)`, `from_secret:`, `$VAR`, `credentials('VAR')`, or Kubernetes `secretKeyRef` |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL` |
| `include:` (`local`, `project`, `remote`, `template`) | `partial` | `partial` | `unsupported` | `unsupported` | `partial` | `unsupported` | `partial` | `unsupported` | `partial` | `partial` | `partial` | Analyzed statically only; never fetched remotely |
| `environment:` & `when: manual` approval | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Emits `PL-SEC-APPROVAL-GATE` until target environment protection or approval gate is configured |
| `allow_failure: true` | `exact` | `exact` | `equivalent_with_conditions` | `partial` | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | Maps to `continue-on-error: true`, `continueOnError: true`, Tekton `onError: continue`, Argo `continueOn`, or diagnostic note |
| `id_tokens:` (OIDC) | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Emits `PL-SEC-PERMISSIONS-LOSS` / OIDC trust migration guidance (including Kubernetes Workload Identity / CircleCI OIDC v2) |

### 2.3 From Forgejo Actions

| Feature | -> GitHub | -> GitLab | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Jobs, `run:` steps & `needs:` | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | Forgejo Actions is largely GitHub/Gitea Actions syntax-compatible |
| Triggers (`push`, `pull_request`, `schedule`, `workflow_dispatch`) | `exact` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `partial` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Cron schedules map directly to GHA/Gitea/Jenkins/Azure; GitLab, Drone, Bitbucket, CircleCI, Tekton, and Argo require external or CRD trigger setup |
| Runner labels (`runs-on:`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Self-hosted Forgejo labels must be mapped to target runners/images/pools/agents/nodeSelectors |
| Matrix (`strategy.matrix`) | `exact` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `exact` | `unsupported` | `exact` | `partial` | `exact` | `partial` | `exact` | Same fidelity as GitHub Actions |
| Container & `services:` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Direct mapping for YAML targets; Jenkins sidecars flagged |
| Artifacts & cache actions | `exact` | `equivalent_with_conditions` | `partial` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Forgejo action URLs flagged when targeting other ecosystems |
| Secret references (`secrets.*`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Names only; never values |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL` |
| Protected environments & `permissions:` | `equivalent_with_conditions` / `blocked` | `blocked` | `blocked` | `blocked` | `equivalent_with_conditions` / `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Any permission or approval gate regression emits a blocker |

### 2.4 From Woodpecker CI

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Pipeline `steps:` & `commands:` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Each step image & command list converted cleanly to jobs/stages/tasks/templates |
| `depends_on:` DAG edges | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | Converted to `needs:`, `dependsOn:`, `requires:`, `runAfter:`, `dependencies:`, or topological waves |
| `when:` (`event`, `branch`, `tag`, `cron`, `status`) | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `partial` | Mapped to target trigger blocks and job/stage/task conditions |
| `services:` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Container services mapped directly on YAML targets; flagged on Jenkins |
| `matrix:` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `unsupported` | `exact` | `partial` | `exact` | `partial` | `exact` | Mapped to `strategy.matrix`, `parallel:matrix`, CircleCI `matrix:`, Argo `withItems`, or Jenkins `matrix` |
| `secrets:` / `from_secret:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `${{ secrets.NAME }}`, `$(NAME)`, `$NAME`, `from_secret:`, `credentials('NAME')`, or Kubernetes `secretKeyRef` |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL` |
| Woodpecker plugins (`settings:`) | `partial` | `partial` | `partial` | `partial` | `partial` | `equivalent_with_conditions` | `partial` | `partial` | `partial` | `partial` | `partial` | Container plugin images preserved or flagged with `PL-FEAT-PLUGIN-MIGRATION`; Drone shares `settings:` convention |
| `privileged: true` / mounted volumes | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Security escalation boundary flagged explicitly (`PL-SEC-PERMISSIONS-LOSS`) |
| `labels:` (agent selection) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `runs-on:`, `tags:`, `node:`, `pool:`, CircleCI `resource_class`, or Kubernetes `nodeSelector` |

### 2.5 From Jenkins (Declarative)

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `pipeline { stages { stage(...) { steps { sh ... } } } }` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Declarative stages and shell commands map cleanly to target jobs/stages/tasks/templates |
| `parallel { stage(...) ... }` | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | `exact` | `exact` | Converted to concurrent DAG jobs/tasks or Bitbucket `parallel:` block |
| `agent { any / label / docker { image ... } }` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `runs-on:` / `container:`, `pool:` / `container:`, CircleCI `docker:`, or Kubernetes step `image:` |
| `triggers { cron('...') / pollSCM('...') }` | `exact` | `partial` | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `exact` | `partial` | `partial` | `partial` | `equivalent_with_conditions` | Cron schedules mapped directly to GHA/Forgejo/Gitea/Azure `schedules:` or flagged for UI/CLI/CRD schedule setup |
| `options { timeout(...) / disableConcurrentBuilds() / retry(...) }` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Timeouts (`no_output_timeout`, `timeout`, `activeDeadlineSeconds`) and retries translated where supported |
| `environment { KEY = 'val' }` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Global and stage-level plain environment variables preserved |
| `credentials('ID')` & `withCredentials([string(credentialsId: ...)])` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Secret names mapped to `${{ secrets.ID }}`, `$(ID)`, `$ID`, `from_secret:`, or Kubernetes `secretKeyRef`; values are never inspected |
| Literal secrets in Jenkinsfile | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| `matrix { axes { axis { name ...; values ... } } }` | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `exact` | `unsupported` | `exact` | `partial` | `exact` | `partial` | `exact` | Mapped to `strategy.matrix`, `parallel:matrix`, CircleCI `matrix:`, Argo `withItems`, or expanded tasks |
| `when { branch / tag / environment / expression }` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `partial` | Branch and tag filters mapped cleanly; arbitrary Groovy `expression {}` flagged for manual review |
| `archiveArtifacts` / `stash` / `unstash` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | Mapped to `actions/upload-artifact`, CircleCI `store_artifacts`, Tekton `workspaces`, Argo `outputs.artifacts` |
| `input { message ... }` approval gate | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Emits `PL-SEC-APPROVAL-GATE` (CircleCI `type: approval`, Argo `suspend: {}`) so production approval controls are re-established |
| `post { always / success / failure }` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `if: always()/failure()`, `when: always`, Tekton `finally`, Argo `onExit`, `after_script`, or `after-script:` |
| **Scripted Jenkinsfile (`node { ... }`, arbitrary Groovy)** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **`blocked`** | **Static-only analysis (`PL-JENKINS-SCRIPTED-STATIC`): never executed, secret literals still redacted, always marked `blocked` with manual migration guidance** |

### 2.6 From Gitea Actions

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Jenkins | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Jobs, `run:` steps & `needs:` | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | Gitea Actions (`.gitea/workflows/*.yml`) is near-identical to GitHub/Forgejo Actions syntax |
| Triggers (`push`, `pull_request`, `schedule`, `workflow_dispatch`) | `exact` | `partial` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Cron schedules map directly to GHA/Forgejo/Jenkins/Azure; GitLab, Drone, Bitbucket, CircleCI, Tekton, and Argo require external/CRD setup |
| `act_runner` labels (`runs-on:`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Self-hosted Gitea `act_runner` labels must be mapped to target runners, pools, container images, or Kubernetes nodes |
| Matrix (`strategy.matrix`) | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `equivalent_with_conditions` | `unsupported` | `exact` | `partial` | `exact` | `partial` | `exact` | Same fidelity as GitHub/Forgejo Actions |
| Container & `services:` | `exact` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Direct mapping for YAML targets; Jenkins sidecars flagged |
| Artifacts & cache actions | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `partial` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Gitea-hosted action URLs flagged when targeting other ecosystems |
| Secret references (`secrets.*`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Names only; never values |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL` |
| Protected environments & `permissions:` | `equivalent_with_conditions` / `blocked` | `blocked` | `equivalent_with_conditions` / `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Any permission or approval gate regression emits a blocker (`PL-SEC-APPROVAL-GATE` / `PL-SEC-PERMISSIONS-LOSS`) |

### 2.7 From Drone CI

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `kind: pipeline`, `type: docker`, `steps:` & `commands:` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Each Drone step `image:` and `commands:` maps cleanly to jobs/stages/tasks/templates; non-docker runner types noted in diagnostics |
| `depends_on:` DAG edges | `exact` | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | Converted to `needs:`, `dependsOn:`, `requires:`, `runAfter:`, `dependencies:`, or topological waves; cycles rejected (`PL-DAG-CYCLE`) |
| `trigger:` & step `when:` (`branch`, `event`, `ref`, `cron`, `promote`, `status`) | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `partial` | Mapped to target trigger blocks and conditions; `promote` triggers emit approval/deployment notes |
| `services:` (and detached steps `detach: true`) | `exact` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Container services mapped directly on YAML targets; Jenkins sidecars flagged |
| `environment:` & `from_secret:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Plain env vars preserved; `from_secret:` names mapped to `${{ secrets.NAME }}`, `$(NAME)`, `$NAME`, `from_secret:`, `credentials`, or `secretKeyRef` |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| Drone plugins (`settings:` with `from_secret:`) | `partial` | `partial` | `partial` | `equivalent_with_conditions` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | Container plugin images preserved or flagged with `PL-FEAT-PLUGIN-MIGRATION`; Woodpecker shares `settings:` convention |
| `failure: ignore` | `exact` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `partial` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | Maps to `continue-on-error: true`, `allow_failure: true`, `continueOnError: true`, Tekton `onError: continue`, or Argo `continueOn` |
| `privileged: true` / host `volumes:` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Security escalation boundary flagged explicitly (`PL-SEC-PERMISSIONS-LOSS`) so elevated runner/pod privileges are reviewed manually |
| `node:` / `platform:` (runner selection) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `runs-on:`, `tags:`, `labels:`, `pool:`, CircleCI `resource_class`, or Kubernetes `nodeSelector` |

### 2.8 From Azure DevOps Pipelines

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Bitbucket | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `stages:` / `jobs:` / `steps:` (`script:`, `bash:`, `pwsh:`) | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Single-stage, multi-stage, and flat `steps:` pipelines normalize into Pipeline IR jobs and shell steps |
| Explicit & implicit `dependsOn:` DAG edges | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `exact` | `exact` | Sequential stage defaults and explicit `dependsOn:` edges preserved; cycles rejected with `PL-DAG-CYCLE` |
| `trigger:`, `pr:`, and `schedules:` (cron) | `exact` | `partial` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | `partial` | `partial` | `equivalent_with_conditions` | `partial` | `partial` | Branch/tag/path filters and cron schedules mapped directly where supported; external/CRD schedules flagged |
| `pool:` (`vmImage:` / self-hosted `name:` / `demands:`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Microsoft-hosted `vmImage` labels and self-hosted pools mapped to target runners, tags, container images, or Kubernetes nodes |
| `strategy.matrix` & `timeoutInMinutes` | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `equivalent_with_conditions` | `exact` | `unsupported` | `partial` | `exact` | `partial` | `exact` | Matrix axes mapped cleanly to GHA/Forgejo/Gitea/GitLab/Jenkins/CircleCI/Argo; Bitbucket expands into `parallel:` steps |
| `Cache@2` & `PublishPipelineArtifact@1` / `DownloadPipelineArtifact@2` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | Mapped to `actions/cache` + `upload-artifact`, CircleCI `restore_cache`/`store_artifacts`, Tekton `workspaces`, Argo `outputs.artifacts` |
| `variables:` & secret refs (`$(SECRET)`, variable groups) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Secret variable names transferred without values; Azure Library `group:` variable groups noted for target secret creation |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| `deployment:` jobs & `environment:` approval checks | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-APPROVAL-GATE`: deployment strategies (`runOnce`/`rolling`/`canary`) and Azure Environment Checks require manual target configuration |
| `checkout: self` (`persistCredentials: false`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Translated to `actions/checkout` with `persist-credentials: false`, CircleCI `checkout`, or target checkout equivalent |
| `template:` includes & Azure `task:` extensions | `partial` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `partial` | `partial` | External `template:` files are analyzed statically only (never fetched remotely); marketplace tasks flagged for native replacement |
| Service connections (`azureSubscription`, `dockerRegistryServiceConnection`) | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Emits `PL-SEC-PERMISSIONS-LOSS` / credential boundary guidance so OIDC or target service principals are re-established safely |

### 2.9 From Bitbucket Pipelines

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> CircleCI | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `pipelines:` (`default`, `branches`, `pull-requests`, `tags`, `custom`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Branch, PR, tag, and manual (`custom:`) pipeline definitions mapped to target triggers and job/workflow filters |
| Sequential steps, `parallel:` groups & `stage:` blocks | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Implicit sequential step order and `parallel:` fan-out/fan-in converted into explicit DAG `needs:` / `requires:` / `runAfter:` / `dependencies:` edges |
| Global/step `image:` & `definitions.services` | `exact` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Container images and sidecar services (`postgres`, `redis`, `docker`, custom) mapped directly; Jenkins sidecars flagged |
| `definitions.caches` & built-in `caches:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Mapped to `actions/cache`, GitLab `cache:`, Azure `Cache@2`, or CircleCI `restore_cache`/`save_cache` |
| `artifacts:` & `after-script:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `artifacts:` mapped to target artifact uploads; `after-script:` mapped to `if: always()`, `when: always`, Tekton `finally`, Argo `onExit` |
| `size:` (`2x`, `4x`, `8x`) & `max-time:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `max-time` mapped to `timeout-minutes` / `no_output_timeout` / `activeDeadlineSeconds`; memory multiplier `size:` noted for runner/pod sizing |
| Secret references (`$SECRET_VAR`) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Repository and deployment secret names transferred without values (`secrets.*`, `$(VAR)`, `$VAR`, `from_secret:`, `credentials`, `secretKeyRef`) |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| `deployment:` environments & `trigger: manual` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-APPROVAL-GATE`: Bitbucket Deployment permissions and manual triggers require target environment approval rules |
| `oidc: true` (Bitbucket OpenID Connect) | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-PERMISSIONS-LOSS`: OIDC federated trust policy must be re-bound on the target platform |
| Bitbucket Pipes (`pipe: atlassian/...`) | `partial` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `partial` | `partial` | Container pipes analyzed statically and flagged with `PL-FEAT-PLUGIN-MIGRATION` for native replacement |

### 2.10 From CircleCI

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> Tekton | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `version: 2.1`, `jobs:` & `run:` steps | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | CircleCI jobs, `checkout`, and `run:` commands map cleanly into target jobs, stages, tasks, and templates |
| `workflows:` & `requires:` DAG edges | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | Workflow job graphs map to `needs:`, `dependsOn:`, `runAfter:`, `dependencies:`, or topological waves; cycles rejected (`PL-DAG-CYCLE`) |
| `docker:` (primary image + sidecars), `machine:`, `executor:` | `exact` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Primary `docker[0].image` mapped to job container image and additional `docker[1..]` entries mapped to target `services:` / `sidecars:` |
| `restore_cache` / `save_cache` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `partial` | Mapped to `actions/cache`, GitLab `cache:`, Azure `Cache@2`, Bitbucket `definitions.caches`, or workspace/PVC notes |
| `store_artifacts`, `store_test_results`, `persist_to_workspace` / `attach_workspace` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `upload-artifact`/`download-artifact`, GitLab/Bitbucket `artifacts:`, Tekton `workspaces`, or Argo `outputs.artifacts` |
| `filters:` (branches / tags) & `matrix:` | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `equivalent_with_conditions` | `exact` | `unsupported` | `exact` | `partial` | `partial` | `exact` | Branch/tag filters and workflow `matrix.parameters` map to target triggers, conditions, and matrix axes |
| `environment:` & `$SECRET` / `context:` references | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Secret variable names transferred without values; CircleCI `context:` names noted for target secret group/environment mapping |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| `type: approval` workflow hold jobs | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-APPROVAL-GATE`: approval hold jobs map to target protected environments, `when: manual`, `input {}`, or Argo `suspend: {}` and require reviewer RBAC verification |
| CircleCI Orbs (`orbs:` & `<orb>/<cmd>`) | `partial` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `partial` | `partial` | Analyzed statically only (never fetched from CircleCI Orb Registry) and flagged with `PL-FEAT-PLUGIN-MIGRATION` for native replacement |
| `resource_class:` & `parallelism:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Compute sizing and test-splitting parallelism annotated for target runner sizing or Kubernetes resource requests |

### 2.11 From Tekton Pipelines

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Argo Workflows | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `Pipeline` (`tekton.dev/v1` / `v1beta1`), `spec.tasks` & inline `taskSpec.steps` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Inline `taskSpec.steps` (`image`, `script`, `command`, `args`) normalize directly into Pipeline IR jobs and steps |
| `runAfter:` DAG edges | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | Explicit Tekton task DAG edges map to `needs:`, `dependsOn:`, `requires:`, `dependencies:`, or topological waves; cycles rejected (`PL-DAG-CYCLE`) |
| `spec.finally` cleanup tasks | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to `if: always()`, `after_script`, `after-script:`, `post { always }`, or Argo `onExit` |
| `workspaces:` (PVC / shared volumes) | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Shared workspace volume mounts mapped to artifacts/workspaces (`persist_to_workspace`, `artifacts:`, Argo volumes) with storage notes |
| `sidecars:` & step `image:` | `exact` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Container images and sidecar services mapped directly across container-native targets; Jenkins sidecars flagged |
| `params:` & `results:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `exact` | Pipeline parameters mapped to `inputs`/`variables`/`parameters`; inter-task `$(tasks.*.results.*)` mapped to job outputs or flagged |
| `when:` expressions & `onError: continue` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | `partial` | Conditional CEL/CEL-like guards flagged where semantics differ; `onError: continue` maps to `continue-on-error` / `allow_failure` |
| `valueFrom.secretKeyRef` & `env:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | Secret env names transferred without values (`secrets.*`, `$(VAR)`, `$VAR`, `from_secret:`, `credentials`, or Argo `secretKeyRef`) |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| `securityContext.privileged: true` / `ServiceAccount` RBAC | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-PERMISSIONS-LOSS`: privileged container escalation or cluster RBAC boundary requires manual review |
| External `taskRef:` / Tekton Hub bundles & `TriggerTemplate` | `partial` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `partial` | `partial` | Remote Hub/cluster `Task` references are analyzed statically only (never fetched) and flagged for native replacement |

### 2.12 From Argo Workflows

| Feature | -> GitHub | -> GitLab | -> Forgejo | -> Woodpecker | -> Jenkins | -> Gitea | -> Drone | -> Azure DevOps | -> Bitbucket | -> CircleCI | -> Tekton | Notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `Workflow` / `WorkflowTemplate` (`argoproj.io/v1alpha1`), `script:` & `container:` templates | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Container and script templates (`image`, `command`, `args`, `source`) map cleanly into target jobs, stages, and Tekton steps |
| `dag.tasks` (`dependencies:` / `depends:`) & `steps:` | `exact` | `exact` | `exact` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `equivalent_with_conditions` | `exact` | `exact` | Explicit DAG graphs and parallel/sequential `steps:` waves convert to `needs:`, `dependsOn:`, `requires:`, `runAfter:`, or topological waves; cycles rejected (`PL-DAG-CYCLE`) |
| `CronWorkflow` schedules & `onExit` handlers | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `partial` | `partial` | `equivalent_with_conditions` | `CronWorkflow` schedule maps to `schedule:` / `schedules:` / `cron`; `onExit` maps to `if: always()`, `after_script`, `post { always }`, or Tekton `finally` |
| `sidecars:` & `volumes:` / `volumeClaimTemplates:` | `exact` | `exact` | `exact` | `exact` | `partial` | `exact` | `exact` | `exact` | `exact` | `exact` | `exact` | Sidecar containers map directly to `services:` / `docker:` / Tekton `sidecars:`; PVC volumes mapped to workspaces/artifacts with storage notes |
| `withItems:` / `withParam:` fan-out & `arguments.parameters` | `exact` | `equivalent_with_conditions` | `exact` | `partial` | `equivalent_with_conditions` | `exact` | `unsupported` | `exact` | `partial` | `exact` | `partial` | Static `withItems` loops map to `strategy.matrix`, `parallel:matrix`, CircleCI `matrix:`, or Jenkins `matrix`; dynamic `withParam` flagged |
| `inputs.artifacts` / `outputs.artifacts` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `partial` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | Mapped to target artifact upload/download steps, CircleCI `store_artifacts`, or Tekton `workspaces` |
| `valueFrom.secretKeyRef` & `env:` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `equivalent_with_conditions` | `exact` | Secret env names transferred without values (`secrets.*`, `$(VAR)`, `$VAR`, `from_secret:`, `credentials`, or Tekton `secretKeyRef`) |
| Literal secrets in input | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | Redacted/blocked with `PL-SEC-SECRET-LITERAL`; never echoed |
| `suspend: {}` manual approval gates | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-APPROVAL-GATE`: `suspend:` pause templates map to target protected environments, CircleCI `type: approval`, `when: manual`, or Jenkins `input {}` |
| `securityContext.privileged: true` / `serviceAccountName:` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `blocked` | `PL-SEC-PERMISSIONS-LOSS`: privileged container escalation or Kubernetes `ServiceAccount` RBAC boundary flagged explicitly |
| `templateRef:` / `resource:` / `http:` / `plugin:` templates | `partial` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `unsupported` | `partial` | `partial` | `partial` | `partial` | Cluster-bound `templateRef` and Kubernetes `resource:` steps are analyzed statically only (never fetched) and flagged for manual migration |

---

## 3. Masterplan v2 Platform Milestone Complete (12/12 Platforms Live)

All **12/12 CI/CD platforms** defined in the ZeroLog Public Good Masterplan v2 (§8) are active in **v0.5.0** with **132 bidirectional conversion directions** and **zero remaining planned roadmap platforms**:

| Milestone | Release | Platforms Added | Cumulative Matrix |
|---|---|---|---|
| Phase 1 (MVP) | `v0.1.0` | GitHub Actions, GitLab CI, Forgejo Actions, Woodpecker CI | 4 platforms / 12 directions |
| Phase 2 (Part 1) | `v0.2.0` | Jenkins (Declarative + Scripted static-only analyzer) | 5 platforms / 20 directions |
| Phase 2 (Complete) | `v0.3.0` | Gitea Actions, Drone CI | 7 platforms / 42 directions |
| Phase 3a | `v0.4.0` | Azure DevOps Pipelines, Bitbucket Pipelines | 9 platforms / 72 directions |
| Phase 3b (Complete) | `v0.5.0` | CircleCI, Tekton Pipelines, Argo Workflows | **12 platforms / 132 directions** |
