# Threat Model — ZeroLog Pipeline Converter

## 1. Scope & Assets

### System Boundary
ZeroLog Pipeline Converter consists of:
1. Static web application hosted on Cloudflare Pages (`https://pipeline-converter.zerolog.ch/`).
2. Rust/WASM conversion engine executing inside a browser Web Worker.
3. Offline CLI binary (`zl-pipeline-convert`) executing locally on an engineer's workstation or CI runner.

There is **no backend conversion server**, no database, and no user account system.

### Assets to Protect
1. **User CI/CD pipeline confidentiality:** Internal repository structures, runner hostnames, secret names, deployment topologies, and accidentally pasted literal secrets.
2. **Target CI/CD pipeline security posture:** Approval gates, protected environments, least-privilege token permissions, OIDC trust boundaries, and pinned action/plugin digests.
3. **Browser and CLI availability/integrity:** Preventing crashes, hangs, XSS, or arbitrary file writes when processing untrusted or adversarial YAML inputs.
4. **Site integrity & reputation:** Ensuring `pipeline-converter.zerolog.ch` never loads third-party scripts or exfiltrates data.

## 2. Trust Boundaries

| Boundary | Untrusted Side | Trusted Side | Enforcement Mechanism |
|---|---|---|---|
| **TB-1: User Input -> Parser** | Arbitrary YAML files pasted or uploaded by users (potentially malformed, adversarial, or containing literal secrets) | Rust parser & IR v1 builder | Hard size/depth/alias limits, strict UTF-8 & YAML syntax validation, secret pre-scan |
| **TB-2: Engine Output -> Browser DOM** | Diagnostic messages, extracted job names, YAML output containing user-controlled strings | Web UI DOM | Strict text-node rendering (`textContent`), CSP without unsafe third-party scripts |
| **TB-3: Browser -> Network** | Client-side JavaScript & WASM runtime | External Internet | CSP `connect-src 'self'`, zero analytics/CDN dependencies, automated Playwright zero-egress test |
| **TB-4: Export Bundle -> Local Filesystem** | Generated filenames & bundle contents | User workstation / CLI output directory | Sanitized filenames, explicit rejection of path traversal (`..`, absolute paths), no automatic execution |

## 3. STRIDE Threat Analysis

### S — Spoofing

| ID | Threat | Impact | Mitigation | Verification |
|---|---|---|---|---|
| **T-S1** | Malicious supply-chain dependency or CDN compromise spoofs UI or injects credential harvester | Exfiltration of pasted pipelines | Zero runtime CDN scripts; pinned lockfiles (`Cargo.lock`, `package-lock.json`); strict CSP (`script-src 'self' 'wasm-unsafe-eval'`, `connect-src 'self'`) | CSP headers + Playwright E2E network audit |
| **T-S2** | Action/plugin reference silently downgraded from immutable commit SHA to mutable tag/branch during conversion | Supply-chain compromise in target CI | Preserve commit SHAs where supported; flag unpinned or translated references with `PL-SEC-UNPINNED-REF` | Golden fixture tests + linter checks |

### T — Tampering

| ID | Threat | Impact | Mitigation | Verification |
|---|---|---|---|---|
| **T-T1** | Silent loss of `permissions:` restrictions when translating to a platform without per-job token scoping (e.g., GitHub Actions -> Woodpecker / GitLab CI) | Over-privileged CI jobs in target platform | Detect explicit permission scopes; emit `PL-SEC-PERMISSIONS-LOSS` blocker/warning and manual hardening checklist | Security negative fixtures in `verify-native-linters.mjs` and `deep.spec.mjs` |
| **T-T2** | Silent loss of protected environment / manual approval gate when migrating deployment jobs | Unapproved production deployments | Detect `environment:` / `when: manual` / approval semantics; emit `PL-SEC-APPROVAL-GATE` blocker and mark output `blocked` until reviewed | Security negative fixtures in Rust, CLI verifier, and Playwright deep suite |
| **T-T3** | Expression / shell injection introduced by naive string interpolation during variable translation (`${{ github.event.issue.title }}` -> unquoted shell variable) | Command injection in generated target pipeline | Keep untrusted event expressions scoped to environment variables where possible; emit `PL-EXP-SHELL-QUOTING` / `PL-EXP-UNMAPPED-CONTEXT` warnings | Unit tests + `actionlint` expression & shellcheck validation |
| **T-T4** | Stored or reflected XSS via crafted YAML keys, workflow names, or URL parameters | Arbitrary JS execution in user's browser origin | Render all YAML and diagnostics via `textContent` / safe DOM APIs; sanitize route params; enforce CSP | Code review + Playwright XSS/error checks |

### R — Repudiation

| ID | Threat | Impact | Mitigation | Verification |
|---|---|---|---|---|
| **T-R1** | User deploys partially converted pipeline believing it is 100% equivalent | Outages or misconfigured security gates with unclear provenance | Every conversion emits a structured diagnostic report with per-feature fidelity (`exact`, `equivalent_with_conditions`, `partial`, `unsupported`, `blocked`, `unknown`), line references, and explicit readiness banner | E2E readiness assertions + `SUPPORT_MATRIX.md` |

### I — Information Disclosure

| ID | Threat | Impact | Mitigation | Verification |
|---|---|---|---|---|
| **T-I1** | Pipeline YAML transmitted to remote server or third-party telemetry | Exposure of proprietary infrastructure, secret names, or credentials | 100% client-side Rust/WASM execution; zero server API; zero third-party requests; `Referrer-Policy: no-referrer` | Playwright `page.on('request')` zero-external-request & zero-POST proof |
| **T-I2** | Accidentally pasted literal secret echoed in converted YAML, diagnostic message, URL fragment, or browser console | Secret leakage into committed target YAML or logs | Pre-scan and post-scan for known secret token prefixes/PEM blocks/hardcoded credentials; strip/redact from output; emit `PL-SEC-SECRET-LITERAL` without echoing value; set readiness `blocked` | Synthetic secret literal (`ghp_<36-char-synthetic-token>`) negative tests in CLI and Playwright |
| **T-I3** | Persistence of sensitive pasted YAML in `localStorage` or browser history | Local disclosure on shared workstations | Only persist non-sensitive preferences (theme, language) in `localStorage`; never persist user pipeline YAML in storage or URL query strings | Frontend code inspection + E2E check |

### D — Denial of Service

| ID | Threat | Impact | Mitigation | Verification |
|---|---|---|---|---|
| **T-D1** | YAML alias bomb ("billion laughs" exponential anchor expansion) crashes browser tab or exhausts CLI memory | Browser tab freeze / OOM | Explicit anchor/alias expansion budgets (`MAX_ANCHORS=64`, `MAX_ALIASES=64`, `MAX_EXPANSION_FACTOR=4096`) and depth limit (`MAX_NESTING_DEPTH=64`) enforced in Rust parser before IR construction; returns `PL-SEC-YAML-ALIAS-BOMB` | Negative alias-bomb fixture in `verify-native-linters.mjs` and Rust tests |
| **T-D2** | Deeply nested or multi-megabyte YAML freezes UI main thread | Unusable browser interface | Size cap + depth cap + execution isolated inside Web Worker | Rust unit tests + Worker architecture |

### E — Elevation of Privilege

| ID | Threat | Impact | Mitigation | Verification |
|---|---|---|---|---|
| **T-E1** | Path traversal / Zip Slip in multi-file export or include paths (`../../.ssh/authorized_keys`) | Overwriting files outside output directory in CLI or downloaded archive | Strict relative path allowlist rejecting `..`, leading `/`, drive letters, and control characters | Parser/exporter path-safety unit tests |
| **T-E2** | Arbitrary code execution via embedded pipeline scripts (shell, JS actions, future Groovy Jenkinsfiles) | RCE on workstation or CI | Converter performs purely static lexical/AST analysis; never invokes shells, interpreters, or Docker | Static architecture guarantee + zero `std::process::Command` in converter core crate |

## 4. Residual Risks & Explicit Non-Goals

- **Heuristic secret detection limits:** Pattern-based detection catches common token formats (GitHub, GitLab, AWS, generic high-entropy credential assignments, private keys) reliably, but cannot mathematically prove that an arbitrary short string is not a secret. Users must still avoid pasting real credentials and use secret managers.
- **Target runtime environment differences:** A syntactically valid, linter-clean target YAML can still fail at runtime if the target runner lacks required tools, container images, network access, or pre-created repository secrets. This is why `equivalent_with_conditions` and manual verification checklists are always included in the migration report.
- **Native linter coverage differences:** `actionlint` validates GitHub/Forgejo Actions expressions and shellcheck rules thoroughly; `woodpecker-cli lint` validates Woodpecker schema and plugin semantics; GitLab CI validation offline uses the official GitLab CI JSON Schema (draft-07) because `gitlab-ci-lint` requires an authenticated GitLab instance API.
