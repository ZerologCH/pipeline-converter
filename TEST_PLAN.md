# Test Plan — ZeroLog Pipeline Converter

## 1. Verification Philosophy

Every advertised conversion direction and security guarantee must be backed by automated, reproducible verification. Per Masterplan v2 §15: every bug discovered in development or live monitoring immediately becomes a permanent automated regression test.

## 2. Test Pyramid

| Layer | Scope | Tooling | Execution Command |
|---|---|---|---|
| **L1: Rust Unit & Parser Tests** | YAML parser guardrails, IR v1 round-trips, expression mapping, secret regexes, DAG cycle detection, path traversal rejection | `cargo test` | `cargo test` |
| **L2: Native Linter & Security Verifier** | All 12 MVP directions across Golden Fixtures validated against native linters + negative security tests + synthetic DAG/runner dry-run | `actionlint` 1.7.12, `woodpecker-cli lint` 3.21.0, Ajv + `schemas/gitlab-ci.schema.json`, Node dry-run engine | `node scripts/verify-native-linters.mjs` |
| **L3: E2E Smoke Suite (< 2 min)** | Health endpoints (`/healthz`, `/status.json`), page load without errors, theme persistence, DE/EN toggle (Swiss spelling, zero emojis), 1 full browser conversion | Playwright (`chromium`) | `cd tests/e2e && BASE_URL=... npm run test:smoke` |
| **L4: E2E Deep Suite** | All 12 MVP directions in browser, negative security UI tests, strict zero-egress network proof, SEO/sitemap/canonical/hreflang/links across all page types, exact CSS token parity in Light/Dark, responsive overflow (`1440x900` & `390x844`), accessibility checks | Playwright (`chromium`) + `js-yaml` | `cd tests/e2e && BASE_URL=... npm run test:deep` |

---

## 3. Golden Fixture Matrix

All fixtures are **100% synthetic** (zero real customer or ZeroLog production data). Fixtures cover:

1. **Core CI workflow:** Multi-job DAG (`build` -> `test` -> `package`), shell scripts, working directories, environment variables.
2. **Matrix & Services:** Multi-axis build matrix (`os` / `version` / `target`) + database/cache service containers.
3. **Cache & Artifacts:** Dependency cache keys/restore-keys + artifact upload/download + retention periods.
4. **Triggers & Schedules:** Branch/tag push filters, PR/MR triggers, cron schedule, manual dispatch.
5. **Secret References:** Named secrets (`secrets.DEPLOY_TOKEN`, `$DEPLOY_TOKEN`, `from_secret: deploy_token`) verifying names survive and no literal values appear.
6. **Deployments, Protected Environments, Approval Gates & Permissions:** Production deployment job with environment protection/approval gate, restricted token `permissions:`, and SHA-pinned actions.

### Mandatory Security Negative Fixtures

| Fixture | Expected Engine Behavior |
|---|---|
| **Literal Secret (`ghp_<36-char-synthetic-token>`)** | Readiness `blocked`; diagnostic `PL-SEC-SECRET-LITERAL` present; literal secret string NEVER appears in `output_yaml`, diagnostics, or logs |
| **YAML Alias Bomb ("billion laughs")** | Rejected deterministically within milliseconds; diagnostic `PL-SEC-YAML-ALIAS-BOMB` (or parser error); zero OOM/hang |
| **Approval Gate & Permissions Loss** | Emits `PL-SEC-APPROVAL-GATE` and/or `PL-SEC-PERMISSIONS-LOSS` blocker when migrating to targets unable to enforce them in YAML |
| **DAG Cycle (`job_a` needs `job_b` needs `job_a`)** | Rejected with `PL-DAG-CYCLE`; never infinite-loops |

---

## 4. Native Linter Validation Criteria (`scripts/verify-native-linters.mjs`)

For every Golden Fixture and every target direction:
- **Target = GitHub Actions or Forgejo Actions:** Output YAML is written to a temporary `.github/workflows/converted.yml` and linted with `actionlint`. Fatal syntax/schema errors fail the build.
- **Target = Woodpecker CI:** Output YAML is written to a temporary `.woodpecker.yml` and linted with `woodpecker-cli lint`. Non-zero exit fails the build.
- **Target = GitLab CI:** Output YAML is parsed with `js-yaml` and validated via Ajv against `schemas/gitlab-ci.schema.json` (official GitLab CI draft-07 schema). Schema violations fail the build.
- **Synthetic DAG / Runner Dry-Run:** Every converted output is passed through a deterministic structural DAG executor in `verify-native-linters.mjs` that verifies:
  1. Valid YAML document with >= 1 runnable job/step.
  2. All `needs:` / `depends_on:` references resolve to existing jobs/steps.
  3. Topological sort succeeds (acyclic execution plan).
  4. All referenced secret names from the source fixture are preserved in the target pipeline.
  5. Every executable job/step defines at least one command, script, action (`uses:`), or plugin image.

---

## 5. Browser E2E Coverage (`tests/e2e/`)

### Smoke Suite (`tests/e2e/smoke/smoke.spec.mjs`)
- Runs in under 2 minutes against `BASE_URL` (default `http://127.0.0.1:4173`, overrideable to `https://pipeline-converter.zerolog.ch/`).
- Checks `/healthz` (`200`, `ok`) and `/status.json` (`status === "ok"`, `local_only === true`, `platforms.length >= 4`, `directions.length >= 12`).
- Verifies `/` loads at `1440x900` with zero `console.error`, zero `pageerror`, and zero failed same-origin requests.
- Verifies Light/Dark theme toggle persists across `page.reload()` without flash.
- Verifies DE/EN language toggle works and German UI contains zero `\u00df` and zero emojis.
- Executes a full GitHub Actions -> GitLab CI conversion using the Golden Sample, checking non-empty YAML output, readiness banner, diagnostics tab, and download action.

### Deep Suite (`tests/e2e/deep/deep.spec.mjs`)
- Converts all 12 MVP directions in the browser, asserting valid parseable YAML, preserved secret names, populated diagnostics, and accurate readiness status.
- Runs browser security negative tests (synthetic literal secret non-leak + `PL-SEC-SECRET-LITERAL`; approval gate & permissions loss -> `PL-SEC-APPROVAL-GATE` / `PL-SEC-PERMISSIONS-LOSS`).
- Proves strict network privacy via `page.on('request')`: zero requests to external origins and zero `POST`/`PUT`/`PATCH` requests during input, conversion, tab switching, and export.
- Audits all routes (`/`, `/compatibility/`, `/docs/`, `/github-actions-to-gitlab/`, `/gitlab-to-github-actions/`, `/github-actions-to-woodpecker/`, `/404.html`, `/robots.txt`, `/sitemap.xml`, `/manifest.webmanifest`, `/status.json`, `/healthz`) for canonical URL, `hreflang` (`en`, `de-CH`, `x-default`), title, meta description, JSON-LD, sitemap HTTP 200 resolution, and zero broken internal links.
- Verifies computed CSS custom properties (`--bg`, `--card`, `--border`, `--fg`, `--accent`) match `converter.zerolog.ch` in both Light and Dark modes.
- Verifies zero horizontal overflow at `1440x900` and `390x844` in both Light and Dark modes.
- Verifies Swiss German spelling, zero emojis, and accessibility landmarks (`<main>`, `<header>`, `<footer>`, single `<h1>`, keyboard focusability, `aria-label` on icon buttons, `lang` attribute).

## 6. Release & Regression Gate

A release or fix is considered verified only when:
1. `cargo test` passes with zero failures.
2. `node scripts/verify-native-linters.mjs` passes all 12 directions, all negative security checks, and all DAG dry-runs.
3. `tests/e2e/smoke/smoke.spec.mjs` and `tests/e2e/deep/deep.spec.mjs` pass against both local preview and live `https://pipeline-converter.zerolog.ch/`.
4. Per Masterplan v2 §15, any live bug fix is closed only after **two consecutive green monitoring runs**.
