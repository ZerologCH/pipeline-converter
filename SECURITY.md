# Security Policy — ZeroLog Pipeline Converter

## 1. Core Security Guarantees

1. **Zero Data Egress (Local-Only Processing):**
   All parsing, validation, and YAML generation run locally inside the browser Web Worker (WASM) or the offline CLI binary. Pipeline definitions, variable names, and secret references are never transmitted to ZeroLog servers or any third party.
2. **Secret Hygiene (Names Only, Never Values):**
   - Secret references (`${{ secrets.DEPLOY_KEY }}`, `$DEPLOY_KEY`, `from_secret: deploy_key`) are mapped by name only.
   - If the input contains high-confidence literal secret patterns (e.g., GitHub personal access tokens `ghp_*` / `github_pat_*`, GitLab tokens `glpat-*`, AWS access keys `AKIA*`, private key PEM blocks, or hardcoded sensitive credentials), conversion flags `PL-SEC-SECRET-LITERAL`, sets readiness to `blocked`, redacts/omits the literal secret from generated output, and **never echoes the secret value** in diagnostics, UI banners, or console logs.
3. **No Silent Security Regression:**
   Loss or weakening of security controls during cross-platform translation is never silently discarded:
   - **Protected environments & approval gates:** Emits `PL-SEC-APPROVAL-GATE` / `PL-SEC-PROTECTED-ENV` (`blocker`) whenever a target platform cannot enforce approval gates natively in YAML (e.g., GitHub protected environment reviewers or GitLab manual approval rules migrating to Woodpecker).
   - **Least-privilege token permissions:** Emits `PL-SEC-PERMISSIONS-LOSS` (`blocker` or high-severity warning depending on scope) when granular `permissions:` declarations (e.g., `contents: read`, `id-token: write`) cannot be represented identically in the target workflow syntax.
   - **Supply-chain pinning:** Detects mutable action/plugin references (e.g., `@main`, `@master`, `:latest`) and preserves SHA pins or flags `PL-SEC-UNPINNED-REF`.
4. **No Script Execution & No Remote Fetching:**
   - Shell scripts, expressions, templates, and future Groovy/Jenkinsfile blocks are analyzed strictly as static text. Nothing is executed.
   - External includes, reusable workflows, and remote templates are never fetched over HTTP/S. Local includes are accepted only when explicitly provided by the user.

## 2. Parser Guardrails & Input Limits

To prevent denial-of-service and parser exploitation against untrusted YAML inputs, the Rust parser enforces hard limits before constructing IR nodes:

| Guardrail | Policy | Diagnostic on Breach |
|---|---|---|
| Maximum input file size | Bounded payload limit (`MAX_INPUT_BYTES = 2 MiB`) | `PL-SEC-OVERSIZE` (`blocked`) |
| Maximum YAML nesting depth | Bounded recursion depth (`MAX_NESTING_DEPTH = 64`) | `PL-SEC-MAX-DEPTH` (`blocked`) |
| YAML anchor / alias expansion ("billion laughs") | Strict anchor/alias budgets (`MAX_ANCHORS = 64`, `MAX_ALIASES = 64`, `MAX_EXPANSION_FACTOR = 4096`, `MAX_AST_NODES = 50_000`) | `PL-SEC-YAML-ALIAS-BOMB` (`blocked`) |
| NUL byte / malformed YAML | Rejects NUL bytes and invalid YAML syntax | `PL-SEC-NUL-BYTE` / `PL-PARSE-YAML` (`blocked`) |
| Archive / multi-file path safety | Strict filename normalization rejecting `..`, absolute paths, Windows drive prefixes, and control characters (Zip Slip / Path Traversal prevention) | `PL-SEC-PATH-TRAVERSAL` (`blocked`) |
| Execution timeout (Browser) | Runs inside a dedicated Web Worker; UI remains responsive and can abort long-running inputs | Worker reset with clean error state |

## 3. Web Application Hardening

The static frontend is configured with strict HTTP response headers:

- **Content-Security-Policy (CSP):**
  - `default-src 'self'`
  - `script-src 'self' 'wasm-unsafe-eval'` (required for WebAssembly instantiation; zero inline script execution, zero third-party script origins)
  - `connect-src 'self'` (browser-enforced guarantee that client code cannot exfiltrate pipelines to external origins)
  - `img-src 'self' data:`
  - `style-src 'self' 'unsafe-inline'` (minimal; only if required for dynamic theme/layout tokens — zero external stylesheet origins)
  - `object-src 'none'`
  - `frame-ancestors 'none'`
  - `base-uri 'self'`
  - `form-action 'none'`
- **Additional headers:** `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Permissions-Policy` disabling camera, microphone, geolocation, and payment APIs.
- **XSS defense:** All user-supplied pipeline names, job IDs, YAML snippets, and diagnostic strings are rendered via safe DOM text nodes (`textContent`), never `innerHTML`.

## 4. Supply-Chain & Build Hygiene

- Rust and Node dependencies are pinned via lockfiles (`Cargo.lock`, `package-lock.json`).
- Zero third-party analytics, tag managers, CDN fonts, or external JS libraries are loaded at runtime.
- CI runs unit tests, negative security tests (literal secret non-leak, alias bomb rejection, approval gate blockers), native linters (`actionlint`, `woodpecker-cli lint`, GitLab CI JSON schema validation), and Playwright network-privacy checks.

## 5. Reporting a Vulnerability

If you discover a security issue (such as a secret-leak bypass, parser crash/OOM on crafted YAML, XSS in diagnostic rendering, or unexpected network egress):

1. Do **not** include real production credentials or private customer pipelines in your report; use synthetic reproduction fixtures.
2. Report privately with the [GitHub form for private reports](https://github.com/ZerologCH/pipeline-converter/security/advisories/new) or to the contact in https://zerolog.ch/.well-known/security.txt.
3. Include: reproduction input, source/target platform pair, affected version (from `/status.json` or `zl-pipeline-convert --version`), and observed vs. expected behavior.
