# Architecture — ZeroLog Pipeline Converter

## 1. System Overview

ZeroLog Pipeline Converter translates CI/CD pipeline definitions deterministically between heterogeneous platforms without executing user code and without transmitting configurations over the network.

```text
+-------------------------------------------------------------------------+
| Browser (Static Site on Cloudflare Pages) OR Offline CLI Binary         |
|                                                                         |
|  [Input YAML]                                                           |
|       |                                                                 |
|       v                                                                 |
|  [1. Safe Ingestion & Guardrails]                                       |
|       - Max payload size, nesting depth, YAML alias/anchor budget       |
|       - Literal secret pre-scan (never echoes matched value)            |
|       |                                                                 |
|       v                                                                 |
|  [2. Platform Parser]  (GitHub Actions | GitLab CI | Forgejo | Woodp.)  |
|       |                                                                 |
|       v                                                                 |
|  [3. Pipeline IR v1]   (Typed, versioned, platform-neutral model)       |
|       |                                                                 |
|       v                                                                 |
|  [4. Semantic & Security Validator]                                     |
|       - DAG cycle check, dependency resolution, secret hygiene          |
|       - Approval gates, protected environments, permission regressions  |
|       - Supply-chain pin inspection (unpinned actions / floating tags)  |
|       |                                                                 |
|       v                                                                 |
|  [5. Target Exporter]  (GitHub Actions | GitLab CI | Forgejo | Woodp.)  |
|       |                                                                 |
|       v                                                                 |
|  [6. Output Validator & Post-Scan]                                      |
|       - Syntactic sanity check + secret non-leak assertion              |
|       - Readiness classification + per-feature status & diagnostics     |
|       |                                                                 |
|       v                                                                 |
|  [Export Bundle: Target YAML + JSON Report + Human Migration Guide]     |
+-------------------------------------------------------------------------+
```

## 2. Pipeline IR v1

Pipeline IR v1 (`ir_schema_version: "pipeline-ir/v1"`, bundle manifest `schema_version: "1.0"`) decouples `N` source parsers from `N` target exporters (`2N` adapters instead of `N*(N-1)` direct translators) and makes semantic differences auditable.

### Core IR Concepts

| IR Section | Modeled Concepts |
|---|---|
| `metadata` | Source platform (`github-actions`, `gitlab-ci`, `forgejo-actions`, `woodpecker-ci`), source dialect/version, workflow name, file path |
| `triggers` | Push/branch/tag filters, pull/merge request filters, cron schedules, manual dispatch (`workflow_dispatch` / `when: manual`), workflow call |
| `defaults` | Default shell, working directory, default container image, global concurrency/cancel-in-progress |
| `env` | Global and job/step-level environment variables (plain values separated from secret references) |
| `secrets` | Named secret references (`secrets.FOO`, `$FOO`, `from_secret: foo`) — names and scopes only, never values |
| `permissions` | Token permission scopes (`contents`, `packages`, `id-token`, `deployments`, `security-events`, etc.) with `read`/`write`/`none` granularity |
| `environments` | Deployment targets, environment URLs, protection flags, approval gate requirements |
| `jobs` | Ordered/DAG job nodes with `id`, `name`, `stage`, `needs` (DAG edges), `if`/conditions, `runs_on` / runner labels, `container` image, `services`, `matrix` axes/includes/excludes, `timeout`, `continue_on_error`, `allow_failure` |
| `steps` | Shell run steps, reusable action/plugin invocations (with ref/pin classification: SHA, tag, branch), checkout steps, working directory, step-level env and conditions |
| `artifacts` | Upload/download paths, retention period, artifact names, reports (JUnit, coverage, SARIF) |
| `caches` | Cache key templates, restore-key fallbacks, cached paths, cache policy (pull/push/pull-push) |
| `includes` | Local includes, templates, reusable workflows (`uses: ./.github/workflows/...`), external references (analyzed statically, never fetched remotely) |
| `diagnostics` | Structured findings with stable code (`PL-...`), severity (`blocker`, `warning`, `info`), source line/column, feature category, fidelity status, explanation, and concrete manual remediation step |

### Fidelity & Readiness Model

Every mapped construct receives one of six explicit statuses:

1. `exact` — Direct semantic equivalent in target platform.
2. `equivalent_with_conditions` — Functionally equivalent once target-side prerequisites (e.g., repository secret creation, runner label mapping) are satisfied.
3. `partial` — Core structure translated, but edge-case semantics differ and require review.
4. `unsupported` — Target platform has no native equivalent; emitted with comment/remediation guidance.
5. `blocked` — Security-critical regression or unsafe input (e.g., literal secret detected, lost approval gate, lost least-privilege permission boundary) that prevents marking the output production-ready.
6. `unknown` — Unrecognized or custom syntax that cannot be safely classified; never reported as successfully translated.

Overall conversion readiness is derived conservatively from the diagnostics (`Readiness` enum):
- `blocked`: At least one `blocker` diagnostic (e.g., `PL-SEC-SECRET-LITERAL`, `PL-SEC-APPROVAL-GATE`, `PL-SEC-PERMISSIONS-LOSS`, invalid YAML/resource limit exceeded).
- `review_required`: No blockers, but one or more `warning` / `partial` / `unsupported` / `unknown` diagnostics.
- `ready`: Only `exact` or `equivalent_with_conditions` items (with explicit target-side prerequisite checklist when secrets/runners are referenced).

## 3. Diagnostic Code Taxonomy

| Prefix | Domain | Examples |
|---|---|---|
| `PL-PARSE-*` | YAML syntax & structural parsing | `PL-PARSE-EMPTY`, `PL-PARSE-YAML` |
| `PL-SEC-*` | Security, parser guardrails & supply-chain findings | `PL-SEC-SECRET-LITERAL`, `PL-SEC-APPROVAL-GATE`, `PL-SEC-PERMISSIONS-LOSS`, `PL-SEC-UNPINNED-REF`, `PL-SEC-OVERSIZE`, `PL-SEC-MAX-DEPTH`, `PL-SEC-YAML-ALIAS-BOMB`, `PL-SEC-PATH-TRAVERSAL`, `PL-SEC-NUL-BYTE` |
| `PL-DAG-*` | Graph & execution semantics | `PL-DAG-CYCLE`, `PL-DAG-STAGE-SYNTHESIS`, `PL-DAG-CONDITION-APPROX` |
| `PL-FEAT-*` | Feature portability gaps | `PL-FEAT-MATRIX-PARTIAL`, `PL-FEAT-CACHE-POLICY`, `PL-FEAT-ARTIFACT-RETENTION`, `PL-FEAT-REUSABLE-WORKFLOW`, `PL-FEAT-SERVICE-PORT` |
| `PL-EXP-*` | Expression & variable translation | `PL-EXP-UNMAPPED-CONTEXT`, `PL-EXP-SHELL-QUOTING` |

## 4. Runtime Boundaries

### Browser Execution Model
- UI shell loads minimal HTML/CSS/JS immediately (targeting LCP <= 2.5 s, CLS <= 0.1).
- Rust/WASM module is lazy-loaded inside a dedicated Web Worker so parsing and conversion never block the main thread and can be terminated cleanly on timeout.
- No network requests are issued during conversion (`connect-src 'self'` enforced by CSP; verified by Playwright request interception in `tests/e2e/deep/`).

### Offline CLI Execution Model
- Same Rust core crate compiled into `target/release/zl-pipeline-convert`.
- Reads local files or stdin, writes deterministic YAML and/or JSON diagnostic reports to stdout or specified output directory.
- Zero network client dependencies compiled into the CLI binary.

### Operational Endpoints (Static)
- `GET /healthz`: Static `200 OK` plain text (`ok`) confirming static asset delivery is live.
- `GET /status.json`: Static build metadata JSON (`status`, `version`, `build_time`, `local_only: true`, `platforms`, `directions`).

---

## ADR-001: Stack, IR v1, Security Model, and Static Hosting Decision

- **Status:** Accepted
- **Date:** 2026-12-02
- **Context:** ZeroLog Public Good Masterplan v2 (§3, §4, §8, §13) mandates a deterministic, local-only CI/CD pipeline converter visually aligned with `https://converter.zerolog.ch/`, supporting GitHub Actions, GitLab CI, Forgejo Actions, and Woodpecker CI for MVP, with an offline CLI and automated E2E monitoring.

### Decisions

1. **Core Engine in Rust compiled to WASM + Native CLI:**
   - **Why:** Memory safety when parsing untrusted YAML, deterministic output across browser and CLI, high execution speed without server infrastructure, and direct alignment with ZeroLog Network Converter (`converter.zerolog.ch`).
   - **Trade-off:** Requires `wasm-pack`/Rust toolchain in CI and careful WASM bundle size management (mitigated by lazy Worker loading and minimal crate graph).

2. **Typed Pipeline IR v1 instead of Direct Pairwise Templates:**
   - **Why:** With 4 MVP platforms (12 directions) expanding to 12+ platforms (132+ directions), direct pairwise translation scales quadratically and obscures security regressions. IR v1 keeps adapter complexity linear (`O(N)`) and centralizes security validation (secret hygiene, approval gates, permission boundaries, DAG validation).
   - **Trade-off:** Platform-specific idioms (e.g., GitLab `rules:` vs. GitHub `if:` expressions) require explicit fidelity annotations (`equivalent_with_conditions` / `partial`) rather than pretending 1:1 equivalence.

3. **Zero-Execution Static Analysis & Fail-Closed Security Model:**
   - **Why:** Pipelines frequently contain shell scripts, templating expressions, and (for future Jenkins support) Groovy DSL. Executing untrusted expressions or fetching remote includes/actions would introduce RCE and SSRF vulnerabilities.
   - **Decision:** Never execute embedded scripts; never fetch remote includes, reusable workflows, or container images; enforce hard size/depth/alias budgets before parsing; block literal secrets without echoing their values; surface every security boundary loss as a visible blocker.

4. **Static Hosting on Cloudflare Pages (No Backend Server):**
   - **Why:** Because conversion runs 100% client-side in WASM, there is no legitimate need for a backend conversion API. Hosting purely static assets eliminates server-side data exposure risk, scales globally with minimal operational overhead, stays decoupled from ZeroLog Core, and matches `converter.zerolog.ch`.
   - **Consequence:** Monitoring endpoints (`/healthz`, `/status.json`) are generated deterministically at build time and served statically with strict security headers (`Content-Security-Policy`, `X-Content-Type-Options`, `Referrer-Policy`, `Permissions-Policy`).
