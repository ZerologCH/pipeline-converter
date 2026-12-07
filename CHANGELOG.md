# Changelog — ZeroLog Pipeline Converter

All notable changes to ZeroLog Pipeline Converter are documented in this file.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and Semantic Versioning.

## [0.14.0] — 2026-12-04 (Offline CLI OASIS SARIF 2.1.0 & Mermaid DAG Export + Interactive Supply-Chain Kind Filters & Instant Search)

### Added
- **Rust Core & Offline CLI OASIS SARIF 2.1.0 Audit Export (`crates/pipeline-core/src/sarif.rs`, `crates/pipeline-cli/src/main.rs`, Engine `0.9.0`):** Added deterministic, zero-secret OASIS SARIF 2.1.0 builders (`build_sarif_report` for `convert` and `build_validate_sarif_report` for standalone `validate`) with full schema parity with the Web UI (`version: "2.1.0"`, `$schema: "https://json.schemastore.org/sarif-2.1.0.json"`, deduplicated `runs[0].tool.driver.rules`, diagnostic severity mapping + `region.startLine`, non-SHA supply-chain pin findings `PL-SC-UNPINNED-FLOATING` / `PL-SC-VERSION-TAGGED`, EN + Swiss German DE-CH without sharp-s or emojis). Added `--sarif <PATH>` to `zl-pipeline-convert convert` and `zl-pipeline-convert validate` (plus `--lang <en|de>` on `validate`), and added `supply_chain_refs` to `ValidateResponse` so CI/CD gates can upload offline SARIF security audits directly to GitHub Code Scanning, GitLab SAST, Forgejo/Gitea, or Azure DevOps without network egress.
- **Rust Core & Offline CLI Deterministic Mermaid Execution DAG Export (`crates/pipeline-core/src/dag.rs`, `crates/pipeline-cli/src/main.rs`):** Added `build_dag_mermaid(dag, source_platform, target_platform)` and `--mermaid <PATH>` on `zl-pipeline-convert convert`, generating deterministic, zero-secret `flowchart LR` diagrams grouped by topological `subgraph wave_N` waves ready for pull requests and architecture docs.
- **Interactive Supply-Chain Kind Filter Pills & Instant Local Search (`ResultCard.tsx`, `translations.ts`):** Added accessible `aria-pressed` kind-filter pills (`supply-chain-kind-filters`, `supply-chain-kind-filter-all`, `supply-chain-kind-filter-<kind>`) and an instant local search input (`supply-chain-search-input`, `supply-chain-clear-search`) inside `Supply-Chain & External Reference Pin Audit`, composably combined with pin-status filters and OWASP-safe filtered CSV export in EN and Swiss German (DE-CH, zero sharp-s, zero emojis).
- **Verification Coverage:** Added Rust integration tests (`test_sarif_convert_and_validate_exports_are_deterministic_and_zero_secret`, `test_rust_build_dag_mermaid_is_deterministic_and_zero_secret`), 4 CLI SARIF/Mermaid zero-secret & DE-CH checks in `scripts/verify-native-linters.mjs`, Vitest UI tests for kind filters + instant search (`App.test.tsx`), and Playwright deep E2E assertions for Supply-Chain search on `1440x900` and `390x844`.

## [0.13.0] — 2026-12-03 (OASIS SARIF 2.1.0 Security & Migration Audit Export + Interactive JSON/SARIF Preview)

### Added
- **Deterministic Zero-Secret OASIS SARIF 2.1.0 Audit Export (`download.ts`, `ResultCard.tsx`):** Added `buildSarifReport(result, lang)` generating standards-compliant OASIS SARIF 2.1.0 (`version: "2.1.0"`, `$schema: "https://json.schemastore.org/sarif-2.1.0.json"`) ready for GitHub Code Scanning (`upload-sarif`), GitLab SAST, Forgejo/Gitea security scanners, Azure DevOps Advanced Security, and VS Code SARIF Viewer. Deduplicates `runs[0].tool.driver.rules`, maps diagnostic severities (`blocker` -> `error`, `warning` -> `warning`, `info` -> `note`), attaches source artifact locations & line numbers when available, includes non-SHA Supply-Chain pin findings (`PL-SC-UNPINNED-FLOATING`, `PL-SC-VERSION-TAGGED`), and strictly excludes raw pipeline input and secret values.
- **Interactive JSON / SARIF Preview Switcher (`ResultCard.tsx`):** Added an accessible `aria-pressed` format toggle (`view-json-report-btn`, `view-sarif-btn`) alongside `Copy SARIF` (`copy-sarif-btn`) and `Download .sarif.json` (`download-sarif-btn`, `pipeline-migration-audit.sarif.json`, `application/sarif+json`) in the `Report (.json)` tab in EN and Swiss German (DE-CH, zero sharp-s, zero emojis).

## [0.12.0] — 2026-12-03 (Deep-Linkable `#tab=` Hash State, Redacted Compare Copy Controls & Per-Secret CLI Copy)

### Added
- **Deep-Linkable `#tab=` Result Tab Navigation (`ResultCard.tsx`):** Reads valid `#tab=<yaml|compare|dag|diagnostics|matrix|report-md|report-json>` URL hash fragments on mount and `hashchange`, and synchronizes active tab switches cleanly via `history.replaceState` while preserving `?from=&to=` direction parameters and keeping pipeline content strictly out of URLs.
- **Redacted Compare Pane Copy Controls (`ResultCard.tsx`):** Added `Copy redacted` (`copy-compare-source-btn`, strictly copying `sanitized_source_yaml` and never raw unredacted input) and `Copy` (`copy-compare-target-btn`) buttons directly in the Side-by-Side Compare pane headers.
- **Per-Secret CLI Provisioning Copy (`ResultCard.tsx`):** Added an accessible `Copy CLI` (`copy-secret-cli-btn`, `aria-label="Copy CLI: <SECRET_NAME>"`) action next to every target-platform secret command in the `Secret Setup & Rotation Checklist` (zero secret values, EN and Swiss German DE-CH without sharp-s or emojis).

## [0.11.0] — 2026-12-03 (Deterministic Mermaid Execution DAG Export, OWASP-Safe Supply-Chain Audit CSV Export & Setup Script Clipboard Copy)

### Added
- **Deterministic Mermaid Execution DAG Export (`download.ts`, `ResultCard.tsx`):** Added `buildDagMermaid(result)` alongside `Copy Mermaid` (`copy-dag-mermaid-btn`) and `Download .mmd` (`download-dag-mermaid-btn`, `pipeline-execution-dag.mmd`) controls in the `Execution DAG` tab. Generates clean, deterministic `flowchart LR` diagrams grouped by topological `subgraph wave_N` waves with sanitized node IDs, dependency edges, approval-gate / matrix / stage annotations, and zero secret values — ready to paste into GitHub/GitLab/Forgejo READMEs and architecture PRs.
- **OWASP CSV-Injection-Safe Supply-Chain Audit Export (`download.ts`, `ResultCard.tsx`):** Added `buildSupplyChainCsv(refs, lang)` and an `Export CSV` (`download-supply-chain-csv-btn`, `pipeline-supply-chain-audit.csv`) action in the `Supply-Chain & External Reference Pin Audit` section. Exports the active filtered audit view in RFC-4180 format while neutralizing spreadsheet formula-injection prefixes (`=`, `+`, `-`, `@`, `\t`, `\r`) with a leading single quote.
- **One-Click Setup Script Clipboard Copy (`ResultCard.tsx`):** Added `Copy setup script` (`copy-secret-script-btn`) alongside `Download setup script` in the `Secret Setup & Rotation Checklist` (zero secret values, EN and Swiss German DE-CH without sharp-s or emojis).

## [0.10.0] — 2026-12-03 (WCAG Keyboard Accessibility, WAI-ARIA Tablist Roving Focus, Interactive Supply-Chain Pin Filters & Workflow Ergonomics)

### Added
- **WAI-ARIA APG `tablist` Roving Focus & Live Readiness Announcements (`ResultCard.tsx`):** Implemented `ArrowRight`/`ArrowLeft`/`Home`/`End` keyboard navigation with roving `tabIndex` (`0`/`-1`), `aria-controls="panel-..."` + matching panel IDs across all 7 result tabs, and `role="status" aria-live="polite"` on `readiness-banner` for screen-reader conversion announcements.
- **WCAG Skip-to-Content Landmark (`App.tsx`):** Added a keyboard-accessible skip link (`data-testid="skip-to-content"`, `href="#main-content"`) paired with `<main id="main-content">` in EN and Swiss German (DE-CH, zero sharp-s, zero emojis).
- **Interactive Supply-Chain Pin-Status Filter Pills (`ResultCard.tsx`):** Converted the static Supply-Chain Pin Audit summary counts into interactive `aria-pressed` filter buttons (`pin-filter-all`, `pin-filter-unpinned_floating`, `pin-filter-version_tagged`, `pin-filter-sha_pinned`, `pin-filter-local_relative`) with localized empty-filter state (`supplyChainFilteredEmpty`).
- **Power-User Ergonomics (`ConverterCard.tsx`, `App.tsx`, `ResultCard.tsx`):** Added `Ctrl/Cmd+Enter` conversion trigger inside the pipeline editor with a `<kbd>Ctrl+Enter</kbd>` hint badge, safe client-side `?from=<source>&to=<target>` URL deep-link synchronization via `history.replaceState` (zero pipeline content in URL), and a `Copy .json` button (`data-testid="copy-json-btn"`) in the `Report (.json)` tab.

## [0.9.0] — 2026-12-03 (Asset & Core Web Vitals Optimization, Instant Diagnostics Search & Zero-Secret PR Checklist Export)

### Added
- **One-Click Deterministic PR Migration Checklist Export (`download.ts`, `ResultCard.tsx`):** Added `buildPrChecklistMarkdown(result, lang)` and `Copy .md`, `Copy PR Checklist`, and `Download PR Checklist` (`pipeline-pr-checklist.md`) controls in the `Report (.md)` tab. Generates a ready-to-paste GitHub/GitLab/Forgejo pull-request checklist (`- [ ]` tasks covering Readiness, Execution DAG wave summary, Blockers & Warnings with remediation, Target-Platform Secret Setup & Rotation flags with strictly zero secret values, and unpinned Supply-Chain references) in EN and Swiss German (DE-CH, zero sharp-s, zero emojis).
- **Instant Local Diagnostics Search & Accessible Filter Pills (`ResultCard.tsx`):** Added a local search input (`data-testid="diag-search-input"`) filtering diagnostics in real time by code, message, remediation, or source path, plus `aria-pressed` state on all status filter buttons.

### Changed
- **Asset & Core Web Vitals Optimization (`index.css`, `vite.config.ts`, `index.html`, `generate-seo.mjs`):**
  - Switched `@fontsource/inter` imports from full multi-script CSS to `latin-{400,500,600,700}.css`, eliminating 48 unused Cyrillic/Greek/Vietnamese/Latin-Ext font files (~700 KB) from `dist/assets/` while retaining full EN + DE-CH coverage (umlauts and punctuation).
  - Split React runtime into a dedicated `vendor-react` chunk (`manualChunks`) for long-term immutable Cloudflare Pages caching.
  - Preloaded `/assets/zerolog-klein.webp` (`<link rel="preload" as="image" type="image/webp">`) across the SPA and all 135 static SEO pages for zero-CLS header logo rendering, and updated `web/index.html` meta/OG/Twitter/JSON-LD descriptions from the legacy 4-platform MVP text to all 12 CI/CD platforms (132 directions).

## [0.8.0] — 2026-12-03 (Secret Setup & Rotation Checklist Export)

### Added
- **Deterministic Zero-Value Secret Setup & Rotation Checklist (`crates/pipeline-core/src/secret_checklist.rs`):** Extracts every referenced secret (and every redacted literal secret) across pipeline env, job env, step env, sidecar service env, Actions `with:`, Drone/Woodpecker `settings:`, and shell expressions, tracks per-job usage scopes, flags hardcoded literals with `was_redacted_literal: true` (`Rotate immediately` / `Sofort rotieren`), and generates target-platform CLI setup templates for all **12 target platforms** (`gh secret set`, `glab variable set --masked --protected`, Forgejo/Gitea Actions Secrets guidance, `woodpecker-cli secret add`, `drone secret add`, Jenkins Credentials ID guidance, `az pipelines variable create --secret true`, Bitbucket Secured Repository Variables, `circleci context store-secret`, Kubernetes `kubectl create secret generic` for Tekton & Argo Workflows) plus a `.env.example` template (`NAME=<SET_SECRET_VALUE_LOCALLY>`). Enforces `validator::enforce_zero_secret_leak` so literal secret values can never appear in `.env.example`, CLI scripts, or JSON responses.
- **UI & Bundle Export (`ResultCard.tsx`, `download.ts`):** Added the `Secret Setup & Rotation Checklist` section (`data-testid="secret-checklist-section"`) in the `Feature Matrix` tab with copy `.env.example`, download `pipeline-secrets.env.example`, and download `setup-target-secrets.sh` actions (100% local `blob:` downloads, zero network egress), embedded `secret_checklist` in JSON reports and full migration bundles, and added `--env-example <PATH>` and `--secret-script <PATH>` export flags to the offline CLI (`zl-pipeline-convert`).
- **Verification & E2E Coverage:** Added Rust unit & integration tests across all 12 target platforms and all 5 security fixtures (`secret_checklist` zero-leak & rotation assertions), WASM JSON bridge tests, Vitest UI tests (EN + Swiss German DE-CH zero-eszett), and Playwright deep E2E assertions verifying `secret-checklist-section` zero-leak, `.env.example` + `setup-target-secrets.sh` zero-egress downloads, and zero horizontal overflow on `1440x900` and `390x844`.

## [0.7.0] — 2026-12-03 (Redacted Side-by-Side Compare & Supply-Chain Pin Audit)

### Added
- **Redacted Side-by-Side Compare Tab (`tab-compare`):** Added a 7th result tab (`Compare` / `Vergleich`) comparing `sanitized_source_yaml` against converted `output_yaml` with line numbers, line counts, and an explicit redaction notice (`compare-redacted-notice`) whenever hardcoded secrets are stripped. Every detected literal secret and credential pattern is deterministically replaced with `<REDACTED_SECRET_LITERAL>` in Rust (`secrets::redact_raw_source`) before the response leaves the WASM worker so secret values are never echoed in comparison views.
- **Deterministic Supply-Chain & External Reference Pin Audit (`supply_chain_refs`):** Added static pin-status classification (`crates/pipeline-core/src/supply_chain.rs`) across all container images, Actions, Orbs, Templates, Includes, Tekton `taskRef`, Bitbucket Pipes, and Drone/Woodpecker Plugins (`sha_pinned`, `version_tagged`, `unpinned_floating`, `local_relative` with `low`/`medium`/`high` risk and EN/DE-CH remediation hints). Rendered in the `Feature Matrix` tab (`data-testid="supply-chain-audit"`), included in the JSON report and migration bundle export, and counted in the CLI summary (`refs=`).
- **Official ZeroLog Crystal ZL Brand Compliance (All Pages, Favicons, Manifest & OG):** Replaced the custom `icon.svg` everywhere with the official self-hosted ZeroLog crystal **ZL** assets copied directly from `luca/zerolog` (`/assets/zerolog-klein.webp` at `32x32` in Header and `24x24` in Footer matching `zerolog.ch`, `/assets/favicon.ico` + `/favicon.ico`, `/assets/icon-{32,128,192,512}.png`, `/assets/icon-maskable-512.png`, `/assets/apple-touch-icon.png` + `/apple-touch-icon.png`), updated `/manifest.webmanifest` to official PNG icons, and regenerated `/assets/og-image.png` compositing the official `icon-192.png` with zero external hotlinks (`img-src 'self'`).
- **Verification & E2E Coverage:** Added Rust unit & integration tests across all 5 security fixtures (`sanitized_source_yaml` zero-leak verification) and all 4 pin statuses, Vitest UI tests for `tab-compare`, `supply-chain-audit`, and official ZeroLog logo rendering, and Playwright smoke & deep E2E checks verifying SHA-256 identity of all 10 self-hosted official ZeroLog brand files, HTTP `404` for removed `icon.svg`, official Header/Footer/favicon/apple-touch-icon/manifest compliance across all 136 HTML pages (home, compatibility, docs, 132 direction pages, `/404.html`), zero secret leakage in Compare panes, and zero horizontal overflow for Compare + Supply-Chain Audit on `1440x900` and `390x844`.

## [0.6.0] — 2026-12-02 (Interactive Visual Execution DAG Preview & Local 12-Platform Source Auto-Detection)

### Added
- **Interactive Visual Execution DAG Preview (`tab-dag`):** Added a 6th result tab (`Execution DAG` / `Ausführungs-DAG`) backed by deterministic topological wave computation in the Rust/WASM engine (`dag_preview`). Displays topological execution waves, total waves, dependency edges, critical path length, cycle warnings, job cards with monospace IDs, optional stage tags, dependency chips (`after:` / `nach:`), step counts, approval gate badges, environment names, matrix indicators, service counts, and referenced secret counts (zero secret values). Also embedded in the JSON report and full migration bundle export.
- **Local 12-Platform Source Auto-Detection:** Added a pure, synchronous client-side detector (`web/src/utils/detectPlatform.ts`) covering all 12 supported platforms (`jenkins-declarative`, `tekton`, `argo-workflows`, `circleci`, `bitbucket-pipelines`, `azure-pipelines`, `drone-ci`, `woodpecker-ci`, `gitlab-ci`, `forgejo-actions`, `gitea-actions`, `github-actions`) with zero network calls. Pasting or dropping YAML or a `Jenkinsfile` from a different platform surfaces a subtle, accessible suggestion banner (`platform-detect-banner`) with 1-click source switching (`apply-detected-platform-btn`) that preserves the user's pasted pipeline intact and automatically resolves target platform collisions.
- **Verification & E2E Coverage:** Added Vitest unit tests covering all 12 golden samples for `detectSourcePlatform` (including Swiss German DE-CH zero-eszett and zero-emoji checks), UI tests for `tab-dag` and auto-detect switching, and Playwright deep E2E checks verifying `tab-dag` rendering, job node cards, and zero horizontal overflow on both `1440x900` and `390x844`.

## [0.5.0] — 2026-12-02 (Phase 3b Complete: CircleCI, Tekton Pipelines & Argo Workflows — All 12/12 Masterplan Platforms Live)

### Added
- **All 12/12 Masterplan Platforms / 132 Conversion Directions:** Added bidirectional **CircleCI** (`circleci`, `.circleci/config.yml`), **Tekton Pipelines** (`tekton`, `pipeline.yaml`, `tekton.dev/v1`), and **Argo Workflows** (`argo-workflows`, `workflow.yaml`, `argoproj.io/v1alpha1`) parsers and exporters across all 9 existing platforms (GitHub Actions, GitLab CI, Forgejo Actions, Woodpecker CI, Jenkins Declarative, Gitea Actions, Drone CI, Azure DevOps Pipelines, and Bitbucket Pipelines), completing the final platform milestone of the ZeroLog Public Good Masterplan v2 (§8).
- **CircleCI, Tekton Pipelines & Argo Workflows Security & Fidelity Guardrails:**
  - Maps CircleCI 2.1 `docker:` (primary image + sidecar containers), `restore_cache`/`save_cache`, `store_artifacts`, `workflows` + `requires:` DAGs, branch filters, `$SECRET` environment references, and `type: approval` manual gates (`PL-SEC-APPROVAL-GATE`), while analyzing CircleCI Orbs statically only (never fetched remotely).
  - Maps Tekton Pipelines `Pipeline` CRDs (`spec.workspaces`, `spec.tasks`, `runAfter:` DAGs, `taskSpec.steps`, `finally` tasks) and Kubernetes `valueFrom.secretKeyRef` secret references without exposing values, while flagging Kubernetes `ServiceAccount` / RBAC and cluster-level triggers explicitly.
  - Maps Argo Workflows `Workflow` / `WorkflowTemplate` CRDs (`spec.entrypoint`, `dag.tasks` + `dependencies:`/`depends:`, `steps`, `script:`/`container:` templates, `suspend: {}` approval gates -> `PL-SEC-APPROVAL-GATE`), blocks Kubernetes `securityContext.privileged: true` escalations (`PL-SEC-PERMISSIONS-LOSS`), and enforces `PL-SEC-SECRET-LITERAL` redaction across all 132 directions.
- **Frontend & Static SEO Expansion:**
  - Added `CircleCI`, `Tekton Pipelines`, and `Argo Workflows` platform selectors, deep-link aliases (`?from=circle` / `circleci` / `circle-ci`, `?from=tekton` / `tkn` / `tekton-pipelines`, `?to=argo` / `argo-workflows` / `argoworkflows`), container default-image override support for all 3 platforms, and realistic golden samples for each platform.
  - Expanded static bilingual (EN / DE-CH) SEO landing pages to all 132 active conversion directions (preserving all 72 legacy slugs verbatim + 60 new CircleCI, Tekton Pipelines, and Argo Workflows migration pages, 135 total indexed URLs) and updated `/compatibility/`, `/docs/`, `/status.json`, `/sitemap.xml`, `/manifest.webmanifest`, and `/llms.txt` to reflect 12/12 live platforms / 132 directions with zero remaining planned roadmap platforms.
- **Verification & E2E Tooling:**
  - Extended `scripts/verify-native-linters.mjs` to all 132 directions, adding built-in static schema & DAG validators for CircleCI (`validateCircleCi`), Tekton Pipelines (`validateTekton`), and Argo Workflows (`validateArgoWorkflows`), fixture discovery and Kubernetes `secretKeyRef` extraction, and Argo Workflows `securityContext.privileged: true` + literal secret negative checks.
  - Extended Playwright `smoke` and `deep` E2E suites to verify all 132 browser conversion directions, CircleCI / Tekton / Argo structural YAML output, 6 new Phase 3b SEO routes, `/status.json` (`>= 12` platforms, `>= 132` directions), `/sitemap.xml` (`>= 135` URLs), and Argo Workflows privileged + literal secret blocking.

## [0.4.0] — 2026-12-02 (Phase 3a: Azure DevOps Pipelines & Bitbucket Pipelines)

### Added
- **9 Active Platforms / 72 Conversion Directions:** Added bidirectional **Azure DevOps Pipelines** (`azure-pipelines`, `azure-pipelines.yml`) and **Bitbucket Pipelines** (`bitbucket-pipelines`, `bitbucket-pipelines.yml`) parsers and exporters across all 7 existing platforms (GitHub Actions, GitLab CI, Forgejo Actions, Woodpecker CI, Jenkins Declarative, Gitea Actions, and Drone CI), delivering Phase 3a.
- **Azure DevOps & Bitbucket Security & Fidelity Guardrails:**
  - Maps Azure DevOps `stages`/`jobs`/`deployment`, `dependsOn` DAG edges, `pool: vmImage`, `strategy.matrix`, `Cache@2`, `PublishPipelineArtifact@1`, `checkout: self` (`persistCredentials: false`), and `$(SECRET)` variable references without exposing values, while blocking protected `environment:` approval gates (`PL-SEC-APPROVAL-GATE`) and static-only `template:` references.
  - Maps Bitbucket Pipelines `image:`, `definitions.services`/`caches`, `pipelines` (`default`, `branches`, `pull-requests`, `tags`, `custom`), `parallel:` / `stage:` steps, `artifacts:`, `deployment:` + `trigger: manual`, and `oidc: true` OIDC identity boundaries (`PL-SEC-PERMISSIONS-LOSS` / `PL-SEC-APPROVAL-GATE`), while enforcing `PL-SEC-SECRET-LITERAL` redaction across all 72 directions.
- **Frontend & Static SEO Expansion:**
  - Added `Azure DevOps Pipelines` and `Bitbucket Pipelines` platform selectors, deep-link aliases (`?from=azure` / `ado` / `azure-devops` and `?to=bitbucket` / `bb`), container default-image override support for `bitbucket-pipelines`, and realistic golden samples for both platforms.
  - Expanded static bilingual (EN / DE-CH) SEO landing pages to all 72 active conversion directions (preserving all 42 legacy slugs verbatim + 30 new Azure DevOps and Bitbucket Pipelines migration pages, 75 total indexed URLs) and updated `/compatibility/`, `/docs/`, `/status.json`, `/sitemap.xml`, `/manifest.webmanifest`, and `/llms.txt` to reflect 9 live platforms / 72 directions and 3 remaining planned roadmap platforms (CircleCI, Tekton Pipelines, Argo Workflows).
- **Verification & E2E Tooling:**
  - Extended `scripts/verify-native-linters.mjs` to all 72 directions, adding built-in static schema & DAG validators for Azure DevOps Pipelines (`validateAzurePipelines`) and Bitbucket Pipelines (`validateBitbucketPipelines`), fixture discovery for both platforms, and Bitbucket OIDC + literal secret security negative checks.
  - Extended Playwright `smoke` and `deep` E2E suites to verify all 72 browser conversion directions, Azure DevOps and Bitbucket Pipelines structural YAML output, new Azure/Bitbucket SEO pages, `/status.json` (`>= 9` platforms, `>= 72` directions), `/sitemap.xml` (`>= 75` URLs), and Bitbucket OIDC + literal secret blocking.

## [0.3.0] — 2026-12-02 (Phase 2 Complete: Gitea Actions & Drone CI)

### Added
- **7 Active Platforms / 42 Conversion Directions:** Added bidirectional **Gitea Actions** (`gitea-actions`, `.gitea/workflows/*.yml`) and **Drone CI** (`drone-ci`, `.drone.yml`, `kind: pipeline`, `type: docker`) parsers and exporters across all existing platforms (GitHub Actions, GitLab CI, Forgejo Actions, Woodpecker CI, and Jenkins Declarative), completing Phase 2.
- **Drone CI Security & Fidelity Guardrails:** Preserves `from_secret:` names without exposing values, blocks `privileged: true` escalations with `PL-SEC-PERMISSIONS-LOSS`, flags missing native YAML matrix support in Drone CI 1.x transparently, and enforces `PL-SEC-SECRET-LITERAL` redaction across all 42 directions.
- **Frontend & Static SEO Expansion:**
  - Added `Gitea Actions` and `Drone CI` platform selectors, deep-link aliases (`?from=gitea` / `?to=drone`), container default-image override support for `drone-ci`, and realistic golden samples for both platforms.
  - Expanded static bilingual (EN / DE-CH) SEO landing pages to all 42 active conversion directions (preserving all 20 legacy slugs verbatim + 22 new Gitea Actions and Drone CI migration pages) and updated `/compatibility/`, `/docs/`, `/status.json`, `/sitemap.xml`, `/manifest.webmanifest`, and `/llms.txt` to reflect 7 live platforms / 42 directions and 5 remaining planned roadmap platforms.
- **Verification & E2E Tooling:**
  - Extended `scripts/verify-native-linters.mjs` to all 42 directions, routing Gitea Actions through `actionlint` 1.7.12, adding a built-in Drone CI 1.x Static Schema & DAG Validator (`validateDroneCi`), separating `gitea` vs `forgejo` fixture discovery, and adding Drone CI privileged + literal secret security negative checks.
  - Extended Playwright `smoke` and `deep` E2E suites to verify all 42 browser conversion directions, Drone CI `kind: pipeline` output, new Gitea/Drone SEO pages, and Drone CI privileged+secret blocking.

## [0.2.0] — 2026-12-02 (Phase 2: Jenkins Declarative)

### Added
- **5 Active Platforms / 20 Conversion Directions:** Added bidirectional **Jenkins (Declarative)** (`jenkins-declarative`, `Jenkinsfile`) parser and exporter across GitHub Actions, GitLab CI, Forgejo Actions, and Woodpecker CI.
- **Static-Only Scripted Jenkinsfile Analyser:** Scripted `Jenkinsfile` pipelines (`node { ... }`) are statically analyzed only (zero Groovy execution), redact any hardcoded secret literals (`PL-SEC-SECRET-LITERAL`), emit `PL-JENKINS-SCRIPTED-STATIC`, and always mark readiness as `blocked` with manual remediation guidance.
- **Frontend & Static SEO Expansion:**
  - Added `Jenkins (Declarative)` selector, deep-link aliases (`?from=jenkins` / `jenkinsfile` / `jenkins-declarative`), realistic Declarative `Jenkinsfile` golden sample, and `.Jenkinsfile` / `.groovy` file picker support.
  - Added 8 new bilingual (EN / DE-CH) static SEO migration pages (`*-to-jenkins` and `jenkins-to-*`) and updated `/compatibility/`, `/docs/`, `/status.json`, `/sitemap.xml`, and `/llms.txt` to reflect 5 live platforms / 20 directions and 7 remaining planned roadmap platforms.
- **Verification & E2E Tooling:**
  - Extended `scripts/verify-native-linters.mjs` with a built-in Declarative `Jenkinsfile` static validator (`validateJenkinsDeclarative`), `Jenkinsfile` fixture discovery, synthetic stage/secret DAG dry-run, and Scripted Jenkinsfile negative checks.
  - Extended Playwright `smoke` and `deep` E2E suites to verify all 20 browser conversion directions, Declarative `Jenkinsfile` syntax, and Scripted Jenkinsfile static-only blocking.

## [0.1.0] — 2026-12-02 (MVP Release)

### Added
- **Pipeline IR v1 & Rust Core Engine:** Deterministic parser, semantic validator, and exporter compiled to WebAssembly (Web Worker) and offline CLI (`zl-pipeline-convert`).
- **4 MVP Platforms / 12 Conversion Directions:** Full bidirectional conversion matrix between GitHub Actions, GitLab CI, Forgejo Actions, and Woodpecker CI.
- **Security Guardrails:**
  - Hard input limits (payload size, nesting depth, YAML alias-bomb rejection).
  - Pre-scan and post-scan literal secret blocking (`PL-SEC-SECRET-LITERAL`) without echoing secret values.
  - Explicit blockers for lost approval gates / protected environments (`PL-SEC-APPROVAL-GATE`) and token permission regressions (`PL-SEC-PERMISSIONS-LOSS`).
  - Supply-chain SHA-pin inspection (`PL-SEC-UNPINNED-REF`).
- **Static Web UI:** Aligned with `https://converter.zerolog.ch/` design tokens (`--bg`, `--card`, `--border`, `--fg`, `--accent`), Light/Dark theme persistence without flash, DE (Swiss spelling) / EN localization, direction landing pages, compatibility matrix, and documentation pages.
- **Operational & Verification Tooling:**
  - Static `/healthz` and `/status.json` monitoring endpoints.
  - Native linter & synthetic DAG dry-run verifier (`scripts/verify-native-linters.mjs`) using `actionlint`, `woodpecker-cli lint`, and GitLab CI JSON Schema (Ajv).
  - Playwright `smoke` and `deep` E2E suites (`tests/e2e/`) including strict zero-egress network privacy proof.
  - Complete documentation suite (`README.md`, `ARCHITECTURE.md` with ADR-001, `SECURITY.md`, `THREAT_MODEL.md`, `SUPPORT_MATRIX.md`, `DESIGN.md`, `TEST_PLAN.md`).
