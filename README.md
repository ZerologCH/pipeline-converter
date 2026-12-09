# ZeroLog Pipeline Converter

Deterministic, local-first CI/CD pipeline converter running directly in the browser via Rust/WebAssembly (Web Worker) and as an offline CLI binary.

- **Canonical URL:** https://pipeline-converter.zerolog.ch/
- **Public Good Program:** https://zerolog.ch/public-good
- **License:** [MIT License](./LICENSE)
- **Release:** v0.14.0 (Engine `0.9.0`) covering 12 CI/CD platforms (132 directed conversion pairs) with interactive Execution DAG / Mermaid export, supply-chain pin auditing, redacted side-by-side comparison, and OASIS SARIF 2.1.0 security reports.

## Principles

- **100% local execution:** Pipeline files, environment variables, and secret references are parsed, auto-detected, validated, and converted entirely inside the browser Web Worker or offline CLI. No pipeline contents are transmitted to any server.
- **Deterministic, no LLM:** Every transformation passes through a strongly typed Intermediate Representation (IR v1) with explicit diagnostics, source line references, topological Execution DAG preview (waves, edges, critical path, approval gates), redacted side-by-side comparison, static supply-chain pin audit, and readiness classification.
- **Security-first reporting:** Literal secret detection blocks unsafe output without echoing secret values. Loss of protected environments, approval gates (including CircleCI `type: approval` and Argo `suspend: {}`), token/OIDC permissions, `privileged: true` runner/Kubernetes `securityContext` escalations, or supply-chain pinning is always surfaced explicitly and never silently dropped. Scripted Jenkinsfiles are statically analyzed only (never executed) and flagged `PL-JENKINS-SCRIPTED-STATIC`.
- **Free public good:** No account, no paywall, no ads, no tracking pixels, no third-party runtime scripts, and no dependency on ZeroLog Core.

## Supported Platforms (12 Active Platforms, 132 Directions)

| Source \ Target | GitHub Actions | GitLab CI | Forgejo Actions | Woodpecker CI | Jenkins (Declarative) | Gitea Actions | Drone CI | Azure DevOps | Bitbucket | CircleCI | Tekton | Argo Workflows |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **GitHub Actions** | — | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported |
| **GitLab CI** | Supported | — | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported |
| **Forgejo Actions** | Supported | Supported | — | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported |
| **Woodpecker CI** | Supported | Supported | Supported | — | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported |
| **Jenkins (Declarative)** | Supported | Supported | Supported | Supported | — | Supported | Supported | Supported | Supported | Supported | Supported | Supported |
| **Gitea Actions** | Supported | Supported | Supported | Supported | Supported | — | Supported | Supported | Supported | Supported | Supported | Supported |
| **Drone CI** | Supported | Supported | Supported | Supported | Supported | Supported | — | Supported | Supported | Supported | Supported | Supported |
| **Azure DevOps Pipelines** | Supported | Supported | Supported | Supported | Supported | Supported | Supported | — | Supported | Supported | Supported | Supported |
| **Bitbucket Pipelines** | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | — | Supported | Supported | Supported |
| **CircleCI** | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | — | Supported | Supported |
| **Tekton Pipelines** | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | — | Supported |
| **Argo Workflows** | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | Supported | — |

Scripted Jenkinsfiles (`node { ... }`) are statically analyzed only, never executed, and always flagged `PL-JENKINS-SCRIPTED-STATIC` (`blocked`). All 12 platforms are active in v0.14.0 alongside Execution DAG preview and Mermaid `.mmd` export (Web + CLI), local source auto-detection, redacted side-by-side comparison, supply-chain pin auditing with CSV export, zero-value secret rotation checklists, and OASIS SARIF 2.1.0 audit export. Feature-level fidelity (`exact`, `equivalent_with_conditions`, `partial`, `unsupported`, `blocked`) is documented in [SUPPORT_MATRIX.md](SUPPORT_MATRIX.md).

## Architecture Overview

```text
Input YAML / Jenkinsfile -> Safe Parser (size/depth/alias guards) -> Pipeline IR v1
                         -> Semantic & Security Validator -> Target Exporter
                         -> Output Validator -> Export Bundle (Config + Diagnostics + Report)
```

- **Core engine:** Rust crate compiled to both WebAssembly (`wasm32-unknown-unknown`, executed in a dedicated Web Worker) and a native offline CLI (`zl-pipeline-convert`).
- **Frontend:** Static site matching the design language and CSS custom properties of [converter.zerolog.ch](https://converter.zerolog.ch/), supporting Light/Dark themes and German (Swiss spelling) / English localization.
- **Hosting:** Static hosting (Cloudflare Pages) with strict Content Security Policy (`connect-src 'self'`), zero backend state, and static operational endpoints (`/healthz`, `/status.json`).

See [ARCHITECTURE.md](ARCHITECTURE.md) for the full design and ADR-001.

## Quick Start

### Offline CLI

Build and run the native Rust CLI (including zero-secret OASIS SARIF 2.1.0 & Mermaid DAG export):

```bash
cargo build --release
./target/release/zl-pipeline-convert convert \
  --from github-actions \
  --to gitlab-ci \
  --input fixtures/github-actions/ci-cd.yml \
  --sarif migration-audit.sarif.json \
  --mermaid execution-dag.mmd
```

### Local Web Preview

Serve the built static site locally (default `http://127.0.0.1:4173`):

```bash
# Build WASM + static assets (see project build script / Makefile)
# Serve dist/ on 127.0.0.1:4173
```

### Verification and Test Suites

1. **Rust unit and fixture tests:**
   ```bash
   cargo test
   ```
2. **Native linter and security dry-run verification** (`actionlint` for GitHub Actions, Forgejo Actions, and Gitea Actions; `woodpecker-cli lint`; GitLab CI JSON Schema via Ajv; built-in Jenkins Declarative static validator; built-in Drone CI 1.x, Azure DevOps Pipelines, Bitbucket Pipelines, CircleCI 2.1, Tekton Pipelines v1/v1beta1, and Argo Workflows v1alpha1 static schema & DAG validators; security negative tests including Scripted Jenkinsfiles, Drone privileged+secret, Bitbucket OIDC+secret, and Argo Workflows privileged+secret fixtures; and DAG runner dry-run across all 132 directions):
   ```bash
   node scripts/verify-native-linters.mjs
   ```
3. **Playwright E2E suites (local or live):**
   ```bash
   cd tests/e2e
   BASE_URL=http://127.0.0.1:4173 npm run test:smoke
   BASE_URL=http://127.0.0.1:4173 npm run test:deep
   ```

## Documentation Map

| Document | Purpose |
|---|---|
| [ARCHITECTURE.md](ARCHITECTURE.md) | System architecture, Pipeline IR v1 schema, and ADR-001 |
| [SUPPORT_MATRIX.md](SUPPORT_MATRIX.md) | Feature-by-feature compatibility matrix across all 132 active directions (12 platforms live) |
| [SECURITY.md](SECURITY.md) | Security guarantees, input limits, secret handling, CSP, and vulnerability reporting |
| [THREAT_MODEL.md](THREAT_MODEL.md) | Structured STRIDE threat model, attack surfaces, and concrete mitigations |
| [DESIGN.md](DESIGN.md) | Design system parity audit against `converter.zerolog.ch`, token map, and responsive/a11y rules |
| [TEST_PLAN.md](TEST_PLAN.md) | Verification pyramid: unit, golden fixtures, native linters, synthetic DAG dry-run, and Playwright E2E |
| [CHANGELOG.md](CHANGELOG.md) | Release history and notable changes |

## License & Contributing

- **License:** [MIT License](./LICENSE) (free to use without accounts or tracking; see `THIRD-PARTY-NOTICES.md` for dependency attributions).
- **Live tool:** https://pipeline-converter.zerolog.ch/
- **Source repository:** https://github.com/ZerologCH/pipeline-converter
- **Contributing:** See [CONTRIBUTING.md](./CONTRIBUTING.md) and [SECURITY.md](./SECURITY.md).

## Related ZeroLog Projects

- [zerolog-migrate](https://github.com/ZerologCH/zerolog-migrate) (MIT) - Offline WebAssembly VMware ESXi-to-Proxmox VE migration planner and local Rust runner.
- [monitoring-converter](https://github.com/ZerologCH/monitoring-converter) (MIT) - Local-first Rust/WASM monitoring and alerting converter across 11 platforms.
- [proxy-converter](https://github.com/ZerologCH/proxy-converter) (MIT) - Local-first Rust/WASM reverse proxy and Kubernetes Ingress/Gateway API converter across 12 platforms.
- [policy-converter](https://github.com/ZerologCH/policy-converter) (MIT) - Local-first Rust/WASM Windows GPO to Intune and PowerShell DSC converter.
- [zal](https://github.com/ZerologCH/zal) (BSL 1.1 source-available, converts to Apache 2.0 after 4 years) - Statically typed agent workflow language, IR, VM, and Cranelift backend.
- [native-music-player](https://github.com/ZerologCH/native-music-player) (MIT) - Native Rust music player for Windows, Linux, and Android 16 without Electron.
- [ZeroLog Public Good](https://zerolog.ch/public-good) - Full catalog of free public ZeroLog tools.
