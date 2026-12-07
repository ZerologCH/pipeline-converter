#!/usr/bin/env node
/**
 * Static SEO, Monitoring & Cloudflare Pages Header Generator
 * Populates dist/ with:
 * - /compatibility/index.html
 * - /docs/index.html
 * - All active direction pages (/<slug>/index.html; 132 paths across 12 platforms; 135 static SEO pages total)
 * - /404.html
 * - /healthz, /status.json, /api/v1/status
 * - /robots.txt, /sitemap.xml, /manifest.webmanifest, /llms.txt, /_headers
 */
import crypto from 'node:crypto';
import { execSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  buildDirectionFeatures,
  DIRECTIONS,
  ENGINE_VERSION,
  IR_SCHEMA_VERSION,
  PLATFORM_BY_ID,
  PLATFORMS,
  ROADMAP_PLATFORMS,
  SERVICE_NAME,
  SITE_ORIGIN,
  VERSION,
} from './seo-data.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const WEB_DIR = path.resolve(__dirname, '..');
const PUBLIC_ASSETS_DIR = path.join(WEB_DIR, 'public', 'assets');
const DIST_DIR = path.join(WEB_DIR, 'dist');

const CSP_VALUE =
  "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'; style-src 'self'; img-src 'self' data: blob:; font-src 'self'; manifest-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

function escapeHtml(str) {
  return String(str)
    .replaceAll('&', '&amp;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;')
    .replaceAll("'", '&#39;');
}

function writeOut(relPath, content) {
  const fullPath = path.join(DIST_DIR, relPath);
  fs.mkdirSync(path.dirname(fullPath), { recursive: true });
  fs.writeFileSync(fullPath, content, 'utf8');
}

function getReleaseSha() {
  try {
    return execSync('git rev-parse --short HEAD', { cwd: WEB_DIR, stdio: ['ignore', 'pipe', 'ignore'] })
      .toString()
      .trim();
  } catch {
    return 'dev';
  }
}

function computeWasmSha256() {
  const candidates = [];
  const distAssets = path.join(DIST_DIR, 'assets');
  if (fs.existsSync(distAssets)) {
    for (const file of fs.readdirSync(distAssets)) {
      if (file.endsWith('.wasm')) {
        candidates.push(path.join(distAssets, file));
      }
    }
  }
  const wasmPkgDir = path.join(WEB_DIR, 'src', 'wasm-pkg');
  if (candidates.length === 0 && fs.existsSync(wasmPkgDir)) {
    for (const file of fs.readdirSync(wasmPkgDir)) {
      if (file.endsWith('.wasm')) {
        candidates.push(path.join(wasmPkgDir, file));
      }
    }
  }
  if (candidates.length === 0) {
    return null;
  }
  candidates.sort();
  const bytes = fs.readFileSync(candidates[0]);
  return crypto.createHash('sha256').update(bytes).digest('hex');
}

function syncPublicAssets() {
  const destAssets = path.join(DIST_DIR, 'assets');
  fs.mkdirSync(destAssets, { recursive: true });
  const publicRoot = path.join(WEB_DIR, 'public');
  for (const rootFile of ['favicon.ico', 'apple-touch-icon.png']) {
    const src = path.join(publicRoot, rootFile);
    if (fs.existsSync(src) && fs.statSync(src).isFile()) {
      fs.copyFileSync(src, path.join(DIST_DIR, rootFile));
    }
  }
  if (!fs.existsSync(PUBLIC_ASSETS_DIR)) return;
  for (const file of fs.readdirSync(PUBLIC_ASSETS_DIR)) {
    const src = path.join(PUBLIC_ASSETS_DIR, file);
    const dst = path.join(destAssets, file);
    if (fs.statSync(src).isFile()) {
      fs.copyFileSync(src, dst);
    }
  }
}

function badgeClass(status) {
  if (status === 'exact') return 'badge badge-tested';
  if (status === 'equivalent') return 'badge badge-partial';
  if (status === 'partial') return 'badge badge-experimental';
  if (status === 'blocked') return 'badge badge-warn';
  return 'badge';
}

function renderShell({
  title,
  description,
  canonicalPath,
  activeNav,
  jsonLdBlocks = [],
  bodyHtml,
  noindex = false,
}) {
  const canonicalUrl = `${SITE_ORIGIN}${canonicalPath}`;
  const jsonLdHtml = jsonLdBlocks
    .map(
      (obj) =>
        `    <script type="application/ld+json">\n${JSON.stringify(obj, null, 2)}\n    </script>`
    )
    .join('\n');

  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>${escapeHtml(title)}</title>
    <meta name="description" content="${escapeHtml(description)}" />
    ${noindex ? '<meta name="robots" content="noindex, follow" />' : '<meta name="robots" content="index, follow" />'}
    <link rel="canonical" href="${canonicalUrl}" />
    <link rel="alternate" hreflang="en" href="${canonicalUrl}" />
    <link rel="alternate" hreflang="de-CH" href="${canonicalUrl}" />
    <link rel="alternate" hreflang="x-default" href="${canonicalUrl}" />
    <link rel="preload" as="image" href="/assets/zerolog-klein.webp" type="image/webp" />
    <link rel="icon" href="/assets/favicon.ico" sizes="any" />
    <link rel="icon" type="image/png" sizes="32x32" href="/assets/icon-32.png" />
    <link rel="icon" type="image/png" sizes="128x128" href="/assets/icon-128.png" />
    <link rel="icon" type="image/png" sizes="192x192" href="/assets/icon-192.png" />
    <link rel="apple-touch-icon" sizes="180x180" href="/assets/apple-touch-icon.png" />
    <link rel="manifest" href="/manifest.webmanifest" />
    <meta name="theme-color" content="#633BFF" />
    <meta property="og:type" content="website" />
    <meta property="og:site_name" content="ZeroLog Pipeline Converter" />
    <meta property="og:title" content="${escapeHtml(title)}" />
    <meta property="og:description" content="${escapeHtml(description)}" />
    <meta property="og:url" content="${canonicalUrl}" />
    <meta property="og:image" content="${SITE_ORIGIN}/assets/og-image.png" />
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content="${escapeHtml(title)}" />
    <meta name="twitter:description" content="${escapeHtml(description)}" />
    <meta name="twitter:image" content="${SITE_ORIGIN}/assets/og-image.png" />
    <link rel="stylesheet" href="/assets/seo.css" />
    <script src="/assets/theme-init.js"></script>
${jsonLdHtml}
  </head>
  <body>
    <header class="site-header">
      <div class="container header-inner">
        <a class="brand" href="/">
          <img src="/assets/zerolog-klein.webp" width="32" height="32" alt="" draggable="false" />
          <span class="brand-name">ZeroLog</span>
          <span class="brand-sep" aria-hidden="true"></span>
          <span class="brand-sub">Pipeline Converter</span>
        </a>

        <nav class="nav" aria-label="Primary">
          <a class="nav-link${activeNav === 'convert' ? ' nav-link-active' : ''}" href="/">
            <span class="lang-en">Convert</span>
            <span class="lang-de">Konvertieren</span>
          </a>
          <a class="nav-link${activeNav === 'compatibility' ? ' nav-link-active' : ''}" href="/compatibility/">
            <span class="lang-en">Compatibility</span>
            <span class="lang-de">Kompatibilität</span>
          </a>
          <a class="nav-link${activeNav === 'docs' ? ' nav-link-active' : ''}" href="/docs/">
            <span class="lang-en">Docs</span>
            <span class="lang-de">Dokumentation</span>
          </a>
          <a class="nav-link" href="https://zerolog.ch/public-good" target="_blank" rel="noopener noreferrer">Public Good</a>
        </nav>

        <div class="header-controls">
          <button id="seo-lang-toggle" class="ctrl-btn" type="button" aria-label="Switch language">DE</button>
          <button id="seo-theme-toggle" class="ctrl-btn" type="button" aria-label="Toggle color theme">
            <svg data-icon="sun" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" hidden>
              <circle cx="12" cy="12" r="4"></circle>
              <path d="M12 2v2"></path>
              <path d="M12 20v2"></path>
              <path d="m4.93 4.93 1.41 1.41"></path>
              <path d="m17.66 17.66 1.41 1.41"></path>
              <path d="M2 12h2"></path>
              <path d="M20 12h2"></path>
              <path d="m6.34 17.66-1.41 1.41"></path>
              <path d="m19.07 4.93-1.41 1.41"></path>
            </svg>
            <svg data-icon="moon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
              <path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"></path>
            </svg>
          </button>
        </div>
      </div>
    </header>

    <main class="site-main">
      <div class="container">
        <div class="content-wrap">
${bodyHtml}
        </div>
      </div>
    </main>

    <footer class="site-footer">
      <div class="container footer-inner">
        <div class="footer-brand">
          <img class="footer-logo" src="/assets/zerolog-klein.webp" width="24" height="24" alt="" draggable="false" loading="lazy" decoding="async" />
          <div>
            <span class="lang-en">ZeroLog Pipeline Converter · Local in browser · Zero server uploads · Public Good</span>
            <span class="lang-de">ZeroLog Pipeline Converter · Lokal im Browser · Keine Server-Uploads · Public Good</span>
          </div>
        </div>
        <div class="footer-links">
          <a href="https://zerolog.ch/public-good" target="_blank" rel="noopener noreferrer">Public Good</a>
          <a href="/compatibility/"><span class="lang-en">Compatibility</span><span class="lang-de">Kompatibilität</span></a>
          <a href="/docs/"><span class="lang-en">Docs</span><span class="lang-de">Dokumentation</span></a>
          <a href="/status.json">status.json</a>
        </div>
      </div>
    </footer>
    <script src="/assets/seo-controls.js"></script>
  </body>
</html>
`;
}

function generateCompatibilityPage() {
  const directionRows = DIRECTIONS.map((dir) => {
    const src = PLATFORM_BY_ID[dir.from];
    const dst = PLATFORM_BY_ID[dir.to];
    const isPhase3b =
      dir.from === 'circleci' ||
      dir.to === 'circleci' ||
      dir.from === 'tekton' ||
      dir.to === 'tekton' ||
      dir.from === 'argo-workflows' ||
      dir.to === 'argo-workflows';
    const isPhase3a =
      !isPhase3b &&
      (dir.from === 'azure-pipelines' ||
        dir.to === 'azure-pipelines' ||
        dir.from === 'bitbucket-pipelines' ||
        dir.to === 'bitbucket-pipelines');
    const isPhase2 =
      !isPhase3b &&
      !isPhase3a &&
      (dir.from === 'jenkins-declarative' ||
        dir.to === 'jenkins-declarative' ||
        dir.from === 'gitea-actions' ||
        dir.to === 'gitea-actions' ||
        dir.from === 'drone-ci' ||
        dir.to === 'drone-ci');
    const badgeEn = isPhase3b
      ? 'Live (Phase 3b)'
      : isPhase3a
        ? 'Live (Phase 3a)'
        : isPhase2
          ? 'Live (Phase 2)'
          : 'Live (MVP)';
    const badgeDe = isPhase3b
      ? 'Aktiv (Phase 3b)'
      : isPhase3a
        ? 'Aktiv (Phase 3a)'
        : isPhase2
          ? 'Aktiv (Phase 2)'
          : 'Aktiv (MVP)';
    return `
      <tr>
        <td class="cell-strong">${escapeHtml(src.name)}<span class="cell-sub"><code>${escapeHtml(src.file)}</code></span></td>
        <td class="cell-strong">${escapeHtml(dst.name)}<span class="cell-sub"><code>${escapeHtml(dst.file)}</code></span></td>
        <td><span class="badge badge-tested"><span class="lang-en">${badgeEn}</span><span class="lang-de">${badgeDe}</span></span></td>
        <td>
          <div class="pill-row">
            <a class="pill" href="/?from=${dir.from}&amp;to=${dir.to}"><span class="lang-en">Open in Converter</span><span class="lang-de">Im Konverter öffnen</span></a>
            <a class="pill" href="/${dir.slug}/"><span class="lang-en">Migration Guide</span><span class="lang-de">Migrationsguide</span></a>
          </div>
        </td>
      </tr>`;
  }).join('');

  const roadmapSectionHtml =
    ROADMAP_PLATFORMS.length === 0
      ? `
          <section class="section-card">
            <h2>
              <span class="lang-en">Masterplan Platform Milestone Complete (${PLATFORMS.length}/${PLATFORMS.length} Live)</span>
              <span class="lang-de">Masterplan-Plattform-Meilenstein abgeschlossen (${PLATFORMS.length}/${PLATFORMS.length} aktiv)</span>
            </h2>
            <div class="callout">
              <strong><span class="lang-en">All planned platforms active:</span><span class="lang-de">Alle geplanten Plattformen aktiv:</span></strong>
              <span class="lang-en"> All ${PLATFORMS.length}/${PLATFORMS.length} CI/CD platforms from the ZeroLog Public Good roadmap (${DIRECTIONS.length} directed conversion pairs) are now active in v${VERSION}, including CircleCI, Tekton Pipelines, and Argo Workflows. Every direction remains transparently scoped with explicit fidelity statuses and security blockers — zero inflated claims.</span>
              <span class="lang-de"> Alle ${PLATFORMS.length}/${PLATFORMS.length} geplanten CI/CD-Plattformen der ZeroLog-Public-Good-Roadmap (${DIRECTIONS.length} gerichtete Konvertierungspfade) sind in v${VERSION} aktiv, einschliesslich CircleCI, Tekton Pipelines und Argo Workflows. Jede Richtung bleibt transparent mit explizitem Abbildungsgrad und Sicherheits-Blockern dokumentiert — keine übertriebenen Versprechen.</span>
            </div>
          </section>`
      : `
          <section class="section-card">
            <h2>
              <span class="lang-en">Planned Roadmap Platforms (Not Yet Live)</span>
              <span class="lang-de">Geplante Roadmap-Plattformen (Noch nicht aktiv)</span>
            </h2>
            <div class="callout callout-warn">
              <strong><span class="lang-en">Honesty notice:</span><span class="lang-de">Hinweis zur Transparenz:</span></strong>
              <span class="lang-en"> The platforms below are tracked on our engineering roadmap and are explicitly marked <code>planned</code>. They are not active in the current v${VERSION} WASM release.</span>
              <span class="lang-de"> Die folgenden Plattformen befinden sich auf unserer Roadmap und sind ausdrücklich als <code>planned</code> markiert. Sie sind im aktuellen v${VERSION}-WASM-Release noch nicht aktiv.</span>
            </div>
            <div class="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th><span class="lang-en">Platform</span><span class="lang-de">Plattform</span></th>
                    <th>Status</th>
                    <th><span class="lang-en">Engineering Scope</span><span class="lang-de">Technischer Umfang</span></th>
                  </tr>
                </thead>
                <tbody>${ROADMAP_PLATFORMS.map(
                  (item) => `
      <tr>
        <td class="cell-strong">${escapeHtml(item.name)}</td>
        <td><span class="badge badge-experimental"><span class="lang-en">Planned</span><span class="lang-de">Geplant</span></span></td>
        <td>
          <span class="lang-en">${escapeHtml(item.noteEn)}</span>
          <span class="lang-de">${escapeHtml(item.noteDe)}</span>
        </td>
      </tr>`
                ).join('')}
                </tbody>
              </table>
            </div>
          </section>`;

  const bodyHtml = `
          <nav class="breadcrumb" aria-label="Breadcrumb">
            <a href="/">ZeroLog Pipeline Converter</a>
            <span>/</span>
            <span class="lang-en">Compatibility Matrix</span>
            <span class="lang-de">Kompatibilitätsmatrix</span>
          </nav>

          <section class="hero-card">
            <h1>
              <span class="lang-en">CI/CD Platform Compatibility Matrix</span>
              <span class="lang-de">CI/CD-Plattform-Kompatibilitätsmatrix</span>
            </h1>
            <p class="lead">
              <span class="lang-en">Honest support status across all ${PLATFORMS.length}/${PLATFORMS.length} live platforms (${DIRECTIONS.length} bidirectional migration paths, including CircleCI, Tekton Pipelines, Argo Workflows, and Declarative Jenkinsfile with static-only Scripted analysis). Zero inflated claims.</span>
              <span class="lang-de">Ehrlicher Support-Status über alle ${PLATFORMS.length}/${PLATFORMS.length} aktiven Plattformen (${DIRECTIONS.length} bidirektionale Migrationspfade, inklusive CircleCI, Tekton Pipelines, Argo Workflows und Declarative Jenkinsfile mit rein statischer Scripted-Analyse). Keine übertriebenen Versprechen.</span>
            </p>
            <div class="actions">
              <a class="btn btn-primary" href="/"><span class="lang-en">Open Local Converter</span><span class="lang-de">Lokalen Konverter öffnen</span></a>
              <a class="btn" href="/docs/"><span class="lang-en">Read Methodology &amp; Security</span><span class="lang-de">Methodik &amp; Sicherheit lesen</span></a>
            </div>
            <div class="privacy-strip">
              <span><strong>${PLATFORMS.length}</strong> <span class="lang-en">Live Platforms</span><span class="lang-de">Aktive Plattformen</span></span>
              <span><strong>${DIRECTIONS.length}</strong> <span class="lang-en">Bidirectional Directions</span><span class="lang-de">Bidirektionale Richtungen</span></span>
              <span><strong>${PLATFORMS.length}/${PLATFORMS.length + ROADMAP_PLATFORMS.length}</strong> <span class="lang-en">Masterplan Platforms Active</span><span class="lang-de">Masterplan-Plattformen aktiv</span></span>
              <span><strong>100%</strong> <span class="lang-en">Local WASM Processing</span><span class="lang-de">Lokale WASM-Verarbeitung</span></span>
            </div>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">Live Conversion Directions (${DIRECTIONS.length} Paths)</span>
              <span class="lang-de">Aktive Konvertierungsrichtungen (${DIRECTIONS.length} Pfade)</span>
            </h2>
            <p class="muted small">
              <span class="lang-en">Every direction converts via canonical Pipeline IR v1 with deterministic diagnostics, secret redaction, and honest readiness classification (Ready, Review Required, Blocked). Scripted Jenkinsfiles (<code>node {}</code>) are statically analyzed only, never executed, and always flagged <code>PL-JENKINS-SCRIPTED-STATIC</code>.</span>
              <span class="lang-de">Jede Richtung konvertiert über die kanonische Pipeline IR v1 mit deterministischen Diagnosen, Secret-Redaktion und ehrlicher Einstufung (Bereit, Prüfung erforderlich, Blockiert). Scripted Jenkinsfiles (<code>node {}</code>) werden nur statisch analysiert, niemals ausgeführt und stets mit <code>PL-JENKINS-SCRIPTED-STATIC</code> markiert.</span>
            </p>
            <div class="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th><span class="lang-en">Source</span><span class="lang-de">Quelle</span></th>
                    <th><span class="lang-en">Target</span><span class="lang-de">Ziel</span></th>
                    <th>Status</th>
                    <th><span class="lang-en">Actions</span><span class="lang-de">Aktionen</span></th>
                  </tr>
                </thead>
                <tbody>${directionRows}
                </tbody>
              </table>
            </div>
          </section>
${roadmapSectionHtml}`;

  const html = renderShell({
    title: 'Compatibility Matrix — ZeroLog Pipeline Converter',
    description: `Honest CI/CD pipeline migration compatibility matrix across all 12 live platforms (${DIRECTIONS.length} directions): GitHub Actions, GitLab CI/CD, Forgejo Actions, Gitea Actions, Woodpecker CI, Drone CI, Jenkins (Declarative), Azure DevOps Pipelines, Bitbucket Pipelines, CircleCI, Tekton Pipelines, and Argo Workflows.`,
    canonicalPath: '/compatibility/',
    activeNav: 'compatibility',
    jsonLdBlocks: [
      {
        '@context': 'https://schema.org',
        '@type': 'BreadcrumbList',
        itemListElement: [
          { '@type': 'ListItem', position: 1, name: 'ZeroLog Pipeline Converter', item: `${SITE_ORIGIN}/` },
          { '@type': 'ListItem', position: 2, name: 'Compatibility Matrix', item: `${SITE_ORIGIN}/compatibility/` },
        ],
      },
    ],
    bodyHtml,
  });

  writeOut('compatibility/index.html', html);
}

function generateDocsPage() {
  const bodyHtml = `
          <nav class="breadcrumb" aria-label="Breadcrumb">
            <a href="/">ZeroLog Pipeline Converter</a>
            <span>/</span>
            <span class="lang-en">Documentation &amp; Security</span>
            <span class="lang-de">Dokumentation &amp; Sicherheit</span>
          </nav>

          <section class="hero-card">
            <h1>
              <span class="lang-en">Architecture, Methodology &amp; Security Guarantees</span>
              <span class="lang-de">Architektur, Methodik &amp; Sicherheitsgarantien</span>
            </h1>
            <p class="lead">
              <span class="lang-en">How ZeroLog Pipeline Converter translates CI/CD definitions deterministically in WebAssembly using Pipeline IR v1 — with zero uploads, zero script execution, and explicit security gates.</span>
              <span class="lang-de">Wie der ZeroLog Pipeline Converter CI/CD-Definitionen deterministisch in WebAssembly über Pipeline IR v1 übersetzt — ohne Uploads, ohne Skriptausführung und mit expliziten Sicherheits-Gates.</span>
            </p>
            <div class="actions">
              <a class="btn btn-primary" href="/"><span class="lang-en">Launch Converter</span><span class="lang-de">Konverter starten</span></a>
              <a class="btn" href="/compatibility/"><span class="lang-en">View ${DIRECTIONS.length} Live Directions</span><span class="lang-de">Alle ${DIRECTIONS.length} Richtungen ansehen</span></a>
            </div>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">1. Pipeline IR v1 Deterministic Architecture</span>
              <span class="lang-de">1. Deterministische Pipeline-IR-v1-Architektur</span>
            </h2>
            <p class="muted">
              <span class="lang-en">Instead of brittle regex replacements or probabilistic LLMs, every conversion compiles through a strictly typed Rust intermediate representation (<code>${IR_SCHEMA_VERSION}</code>) executed inside a browser Web Worker.</span>
              <span class="lang-de">Statt fehleranfälliger Regex-Ersetzungen oder probabilistischer LLMs läuft jede Konvertierung über eine streng typisierte Rust-Zwischendarstellung (<code>${IR_SCHEMA_VERSION}</code>) in einem Browser-Web-Worker.</span>
            </p>
            <ol class="steps-list">
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Pure Static Parsing &amp; Pre-Scan</span><span class="lang-de">Reines statisches Parsing &amp; Pre-Scan</span></div>
                  <p class="step-text">
                    <span class="lang-en">Source YAML and Declarative <code>Jenkinsfile</code> definitions are parsed strictly as data. No shell scripts, Groovy code, containers, or third-party actions are ever executed; Scripted Jenkinsfiles are statically analyzed only and flagged <code>PL-JENKINS-SCRIPTED-STATIC</code>.</span>
                    <span class="lang-de">Quell-YAML und Declarative-<code>Jenkinsfile</code>-Definitionen werden strikt als Datenstruktur geparst. Weder Shell-Skripte noch Groovy-Code, Container oder externe Actions werden jemals ausgeführt; Scripted Jenkinsfiles werden nur statisch analysiert und mit <code>PL-JENKINS-SCRIPTED-STATIC</code> markiert.</span>
                  </p>
                </div>
              </li>
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Secret Literal Redaction Guard</span><span class="lang-de">Redaktionsschutz für Secret-Literale</span></div>
                  <p class="step-text">
                    <span class="lang-en">Any detected hardcoded API keys, tokens, or private key headers are immediately redacted before emission and trigger a <strong>Blocked</strong> readiness verdict. Only secret reference names are preserved.</span>
                    <span class="lang-de">Erkannte hartcodierte API-Keys, Tokens oder Private-Key-Header werden vor der Ausgabe redigiert und lösen den Status <strong>Blockiert</strong> aus. Nur Secret-Referenznamen bleiben erhalten.</span>
                  </p>
                </div>
              </li>
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Canonical IR Normalization &amp; Target Emission</span><span class="lang-de">Kanonische IR-Normalisierung &amp; Ziel-Emission</span></div>
                  <p class="step-text">
                    <span class="lang-en">Triggers, DAG dependencies, matrix dimensions, caches, artifacts, services, and permissions are mapped to the target platform dialect with per-construct fidelity tracking.</span>
                    <span class="lang-de">Trigger, DAG-Abhängigkeiten, Matrix-Dimensionen, Caches, Artefakte, Services und Berechtigungen werden mit genauer Statusverfolgung auf den Zieldialekt abgebildet.</span>
                  </p>
                </div>
              </li>
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Interactive Execution DAG, Readiness Scoring &amp; Rollback Guide</span><span class="lang-de">Interaktiver Ausführungs-DAG, Readiness-Bewertung &amp; Rollback-Leitfaden</span></div>
                  <p class="step-text">
                    <span class="lang-en">Every output includes a deterministic topological Execution DAG preview (waves, edges, critical path, approval gates), local 12-platform source auto-detection, a Markdown report, structured JSON manifest, and verification checklist so teams never deploy silently degraded security controls.</span>
                    <span class="lang-de">Jede Ausgabe enthält eine deterministische topologische Ausführungs-DAG-Vorschau (Wellen, Abhängigkeiten, kritischer Pfad, Freigabe-Gates), lokale 12-Plattform-Quellerkennung, einen Markdown-Bericht, ein strukturiertes JSON-Manifest und eine Prüf-Checkliste, damit keine still abgeschwächten Sicherheitskontrollen produktiv gehen.</span>
                  </p>
                </div>
              </li>
            </ol>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">2. Security Guarantees</span>
              <span class="lang-de">2. Sicherheitsgarantien</span>
            </h2>
            <div class="compare-grid">
              <div class="panel">
                <h3><span class="lang-en">Zero Data Egress &amp; Strict CSP</span><span class="lang-de">Kein Datenabfluss &amp; strikte CSP</span></h3>
                <ul class="bullet-list">
                  <li><strong><span class="lang-en">100% browser-local:</span><span class="lang-de">100 % lokal im Browser:</span></strong> <span class="lang-en">No backend API receives your YAML, Jenkinsfiles, internal hostnames, or secret names.</span><span class="lang-de">Kein Backend empfängt Ihr YAML, Jenkinsfiles, interne Hostnamen oder Secret-Namen.</span></li>
                  <li><strong><span class="lang-en">Strict CSP:</span><span class="lang-de">Strikte CSP:</span></strong> <code>default-src 'none'; connect-src 'self'</code> <span class="lang-en">enforces zero third-party requests or trackers.</span><span class="lang-de">erzwingt null Drittanbieter-Anfragen und null Tracker.</span></li>
                </ul>
              </div>
              <div class="panel">
                <h3><span class="lang-en">Security Gate &amp; Supply-Chain Checks</span><span class="lang-de">Sicherheits-Gates &amp; Supply-Chain-Prüfungen</span></h3>
                <ul class="bullet-list">
                  <li><strong><span class="lang-en">Approval gate blocking:</span><span class="lang-de">Freigabe-Gate-Schutz:</span></strong> <span class="lang-en">Loss of manual approval gates or OIDC/token permission boundaries raises a blocking diagnostic.</span><span class="lang-de">Der Verlust manueller Freigabe-Gates oder von Token-Berechtigungen erzeugt eine blockierende Diagnose.</span></li>
                  <li><strong><span class="lang-en">SHA pin auditing:</span><span class="lang-de">SHA-Pin-Prüfung:</span></strong> <span class="lang-en">Flags mutable tags (such as <code>@v4</code> or <code>:latest</code>) so teams can pin full 40-char commit SHAs.</span><span class="lang-de">Markiert mutable Tags (wie <code>@v4</code> oder <code>:latest</code>), damit Teams vollständige 40-Zeichen-SHAs pinnen können.</span></li>
                </ul>
              </div>
            </div>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">3. Offline CLI &amp; Native Linter Verification</span>
              <span class="lang-de">3. Offline-CLI &amp; Verifikation mit nativen Lintern</span>
            </h2>
            <p class="muted">
              <span class="lang-en">For air-gapped CI environments or batch repository migrations, run the identical Rust engine as a local CLI and validate emitted files with native platform linters:</span>
              <span class="lang-de">Für isolierte CI-Umgebungen oder Batch-Migrationen lässt sich dieselbe Rust-Engine als lokale CLI ausführen und mit nativen Plattform-Lintern prüfen:</span>
            </p>
            <pre><code># Convert locally via Rust CLI (all 12 platforms / 132 directions)
zl-pipeline-convert --from github-actions --to circleci --input .github/workflows/ci.yml --output .circleci/config.yml
zl-pipeline-convert --from circleci --to tekton --input .circleci/config.yml --output pipeline.yaml
zl-pipeline-convert --from tekton --to argo-workflows --input pipeline.yaml --output workflow.yaml

# Verify emitted workflows with native linters &amp; static validators (all 132 directions)
actionlint .github/workflows/ci.yml .gitea/workflows/ci.yml
woodpecker-cli lint .woodpecker.yml
node scripts/verify-native-linters.mjs</code></pre>
          </section>`;

  const html = renderShell({
    title: 'Documentation & Security — ZeroLog Pipeline Converter',
    description:
      'Methodology, Pipeline IR v1 architecture, secret redaction guard, approval gate protection, offline CLI usage, and native CI linter verification for ZeroLog Pipeline Converter.',
    canonicalPath: '/docs/',
    activeNav: 'docs',
    jsonLdBlocks: [
      {
        '@context': 'https://schema.org',
        '@type': 'BreadcrumbList',
        itemListElement: [
          { '@type': 'ListItem', position: 1, name: 'ZeroLog Pipeline Converter', item: `${SITE_ORIGIN}/` },
          { '@type': 'ListItem', position: 2, name: 'Documentation', item: `${SITE_ORIGIN}/docs/` },
        ],
      },
    ],
    bodyHtml,
  });

  writeOut('docs/index.html', html);
}

function generateDirectionPage(dir) {
  const src = PLATFORM_BY_ID[dir.from];
  const dst = PLATFORM_BY_ID[dir.to];
  const features = buildDirectionFeatures(dir.from, dir.to);
  const canonicalPath = `/${dir.slug}/`;
  const canonicalUrl = `${SITE_ORIGIN}${canonicalPath}`;

  const reverseDir = DIRECTIONS.find((d) => d.from === dir.to && d.to === dir.from);
  const siblingDirs = DIRECTIONS.filter((d) => d.from === dir.from && d.to !== dir.to);

  const featureRows = features
    .map(
      (f) => `
      <tr>
        <td class="cell-strong"><span class="lang-en">${escapeHtml(f.featureEn)}</span><span class="lang-de">${escapeHtml(f.featureDe)}</span></td>
        <td><span class="${badgeClass(f.status)}"><span class="lang-en">${escapeHtml(f.statusEn)}</span><span class="lang-de">${escapeHtml(f.statusDe)}</span></span></td>
        <td><span class="lang-en">${escapeHtml(f.notesEn)}</span><span class="lang-de">${escapeHtml(f.notesDe)}</span></td>
      </tr>`
    )
    .join('');

  const relatedCards = [
    ...(reverseDir ? [reverseDir] : []),
    ...siblingDirs,
  ]
    .map((rel) => {
      const rSrc = PLATFORM_BY_ID[rel.from];
      const rDst = PLATFORM_BY_ID[rel.to];
      return `
        <a class="link-card" href="/${rel.slug}/">
          <span class="link-card-title">${escapeHtml(rSrc.name)} → ${escapeHtml(rDst.name)}</span>
          <span class="link-card-desc"><code>${escapeHtml(rSrc.file)}</code> → <code>${escapeHtml(rDst.file)}</code></span>
        </a>`;
    })
    .join('');

  const bodyHtml = `
          <nav class="breadcrumb" aria-label="Breadcrumb">
            <a href="/">ZeroLog Pipeline Converter</a>
            <span>/</span>
            <a href="/compatibility/"><span class="lang-en">Compatibility</span><span class="lang-de">Kompatibilität</span></a>
            <span>/</span>
            <span>${escapeHtml(src.name)} → ${escapeHtml(dst.name)}</span>
          </nav>

          <section class="hero-card">
            <h1>
              <span class="lang-en">Convert ${escapeHtml(src.name)} to ${escapeHtml(dst.name)}</span>
              <span class="lang-de">${escapeHtml(src.name)} nach ${escapeHtml(dst.name)} konvertieren</span>
            </h1>
            <p class="lead">
              <span class="lang-en">Migrate <code>${escapeHtml(src.file)}</code> to <code>${escapeHtml(dst.file)}</code> deterministically in your browser with WebAssembly. Zero server uploads, automatic secret literal redaction, and full diagnostic reporting.</span>
              <span class="lang-de">Migrieren Sie <code>${escapeHtml(src.file)}</code> deterministisch in WebAssembly nach <code>${escapeHtml(dst.file)}</code>. Keine Server-Uploads, automatische Redaktion von Secret-Literalen und vollständiger Diagnosebericht.</span>
            </p>
            <div class="actions">
              <a class="btn btn-primary" href="/?from=${dir.from}&amp;to=${dir.to}">
                <span class="lang-en">Convert ${escapeHtml(src.name)} → ${escapeHtml(dst.name)} Now</span>
                <span class="lang-de">Jetzt ${escapeHtml(src.name)} → ${escapeHtml(dst.name)} konvertieren</span>
              </a>
              ${
                reverseDir
                  ? `<a class="btn" href="/${reverseDir.slug}/"><span class="lang-en">Reverse: ${escapeHtml(dst.name)} → ${escapeHtml(src.name)}</span><span class="lang-de">Umgekehrt: ${escapeHtml(dst.name)} → ${escapeHtml(src.name)}</span></a>`
                  : ''
              }
            </div>
            <div class="privacy-strip">
              <span><strong><span class="lang-en">Source:</span><span class="lang-de">Quelle:</span></strong> <code>${escapeHtml(src.file)}</code></span>
              <span><strong><span class="lang-en">Target:</span><span class="lang-de">Ziel:</span></strong> <code>${escapeHtml(dst.file)}</code></span>
              <span><strong><span class="lang-en">Engine:</span><span class="lang-de">Engine:</span></strong> Rust WASM (${IR_SCHEMA_VERSION})</span>
            </div>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">Platform Comparison</span>
              <span class="lang-de">Plattform-Vergleich</span>
            </h2>
            <div class="compare-grid">
              <div class="panel">
                <h3>${escapeHtml(src.name)} (<span class="lang-en">Source</span><span class="lang-de">Quelle</span>)</h3>
                <ul class="kv-list">
                  <li><span class="kv-key"><span class="lang-en">Config file</span><span class="lang-de">Konfigurationsdatei</span></span><span class="kv-val"><code>${escapeHtml(src.file)}</code></span></li>
                  <li><span class="kv-key"><span class="lang-en">Runner model</span><span class="lang-de">Runner-Modell</span></span><span class="kv-val"><span class="lang-en">${escapeHtml(src.runnerModelEn)}</span><span class="lang-de">${escapeHtml(src.runnerModelDe)}</span></span></li>
                  <li><span class="kv-key">Secrets</span><span class="kv-val"><span class="lang-en">${escapeHtml(src.secretsModelEn)}</span><span class="lang-de">${escapeHtml(src.secretsModelDe)}</span></span></li>
                  <li><span class="kv-key"><span class="lang-en">Approval gates</span><span class="lang-de">Freigabe-Gates</span></span><span class="kv-val"><span class="lang-en">${escapeHtml(src.approvalModelEn)}</span><span class="lang-de">${escapeHtml(src.approvalModelDe)}</span></span></li>
                </ul>
              </div>
              <div class="panel">
                <h3>${escapeHtml(dst.name)} (<span class="lang-en">Target</span><span class="lang-de">Ziel</span>)</h3>
                <ul class="kv-list">
                  <li><span class="kv-key"><span class="lang-en">Config file</span><span class="lang-de">Konfigurationsdatei</span></span><span class="kv-val"><code>${escapeHtml(dst.file)}</code></span></li>
                  <li><span class="kv-key"><span class="lang-en">Runner model</span><span class="lang-de">Runner-Modell</span></span><span class="kv-val"><span class="lang-en">${escapeHtml(dst.runnerModelEn)}</span><span class="lang-de">${escapeHtml(dst.runnerModelDe)}</span></span></li>
                  <li><span class="kv-key">Secrets</span><span class="kv-val"><span class="lang-en">${escapeHtml(dst.secretsModelEn)}</span><span class="lang-de">${escapeHtml(dst.secretsModelDe)}</span></span></li>
                  <li><span class="kv-key"><span class="lang-en">Recommended linter</span><span class="lang-de">Empfohlener Linter</span></span><span class="kv-val"><code>${escapeHtml(dst.linter)}</code></span></li>
                </ul>
              </div>
            </div>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">Feature Mapping Fidelity</span>
              <span class="lang-de">Abbildungsgrad der Pipeline-Features</span>
            </h2>
            <div class="table-wrap">
              <table>
                <thead>
                  <tr>
                    <th>Feature</th>
                    <th><span class="lang-en">Fidelity</span><span class="lang-de">Status</span></th>
                    <th><span class="lang-en">Migration Notes</span><span class="lang-de">Migrationshinweise</span></th>
                  </tr>
                </thead>
                <tbody>${featureRows}
                </tbody>
              </table>
            </div>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">How to Migrate Safely in 4 Steps</span>
              <span class="lang-de">In 4 Schritten sicher migrieren</span>
            </h2>
            <ol class="steps-list">
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Open the converter pre-configured for ${escapeHtml(src.name)} → ${escapeHtml(dst.name)}</span><span class="lang-de">Konverter direkt für ${escapeHtml(src.name)} → ${escapeHtml(dst.name)} öffnen</span></div>
                  <p class="step-text"><span class="lang-en">Paste or drop your <code>${escapeHtml(src.file)}</code> file. Processing happens exclusively in a local Web Worker.</span><span class="lang-de">Fügen Sie Ihre Datei <code>${escapeHtml(src.file)}</code> ein oder ziehen Sie sie ins Feld. Die Verarbeitung läuft ausschliesslich lokal im Web Worker.</span></p>
                </div>
              </li>
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Inspect Readiness &amp; Security Diagnostics</span><span class="lang-de">Readiness-Banner &amp; Sicherheitsdiagnosen prüfen</span></div>
                  <p class="step-text"><span class="lang-en">Review any Blocked or Review Required items including approval gates, token scopes, and SHA pins.</span><span class="lang-de">Prüfen Sie alle blockierten oder hinweispflichtigen Punkte wie Freigabe-Gates, Token-Rechte und SHA-Pins.</span></p>
                </div>
              </li>
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Re-register secrets by name in ${escapeHtml(dst.name)}</span><span class="lang-de">Secrets namentlich in ${escapeHtml(dst.name)} anlegen</span></div>
                  <p class="step-text"><span class="lang-en">Use the Secrets Referenced list to configure masked credentials in your target repository settings.</span><span class="lang-de">Nutzen Sie die Liste der referenzierten Secret-Namen, um die Zugangsdaten geschützt im Ziel-Repository zu hinterlegen.</span></p>
                </div>
              </li>
              <li>
                <div>
                  <div class="step-title"><span class="lang-en">Validate with ${escapeHtml(dst.linter)} before merging</span><span class="lang-de">Vor dem Merge mit ${escapeHtml(dst.linter)} validieren</span></div>
                  <p class="step-text"><span class="lang-en">Export <code>${escapeHtml(dst.file)}</code> and the Markdown migration report, test on a feature branch, and keep the rollback checklist handy.</span><span class="lang-de">Exportieren Sie <code>${escapeHtml(dst.file)}</code> sowie den Markdown-Bericht, testen Sie auf einem Feature-Branch und halten Sie die Rollback-Checkliste bereit.</span></p>
                </div>
              </li>
            </ol>
          </section>

          <section class="section-card">
            <h2>
              <span class="lang-en">Related Migration Paths</span>
              <span class="lang-de">Verwandte Migrationspfade</span>
            </h2>
            <div class="card-grid">${relatedCards}
            </div>
          </section>`;

  const html = renderShell({
    title: `${src.name} to ${dst.name} Converter — ZeroLog Pipeline Converter`,
    description: `Convert ${src.name} (${src.file}) to ${dst.name} (${dst.file}) 100% locally in WebAssembly. Zero uploads, deterministic Rust IR engine, secret redaction, and security diagnostics.`,
    canonicalPath,
    activeNav: 'compatibility',
    jsonLdBlocks: [
      {
        '@context': 'https://schema.org',
        '@type': 'BreadcrumbList',
        itemListElement: [
          { '@type': 'ListItem', position: 1, name: 'ZeroLog Pipeline Converter', item: `${SITE_ORIGIN}/` },
          { '@type': 'ListItem', position: 2, name: 'Compatibility Matrix', item: `${SITE_ORIGIN}/compatibility/` },
          { '@type': 'ListItem', position: 3, name: `${src.name} to ${dst.name}`, item: canonicalUrl },
        ],
      },
      {
        '@context': 'https://schema.org',
        '@type': 'HowTo',
        name: `How to convert ${src.name} to ${dst.name} locally`,
        description: `Migrate ${src.file} to ${dst.file} in your browser using ZeroLog Pipeline Converter with zero server uploads.`,
        step: [
          {
            '@type': 'HowToStep',
            position: 1,
            name: `Load ${src.file} in the local converter`,
            text: `Open ${SITE_ORIGIN}/?from=${dir.from}&to=${dir.to} and paste or drop your ${src.name} configuration.`,
          },
          {
            '@type': 'HowToStep',
            position: 2,
            name: 'Review readiness and security diagnostics',
            text: 'Check approval gates, permission boundaries, secret literal redaction, and supply-chain SHA pins.',
          },
          {
            '@type': 'HowToStep',
            position: 3,
            name: `Configure referenced secrets in ${dst.name}`,
            text: `Add all referenced secret names in ${dst.name} repository or environment settings without exposing values.`,
          },
          {
            '@type': 'HowToStep',
            position: 4,
            name: `Export ${dst.file} and lint`,
            text: `Download ${dst.file} and verify it with ${dst.linter} on a feature branch before merging.`,
          },
        ],
      },
    ],
    bodyHtml,
  });

  writeOut(`${dir.slug}/index.html`, html);
}

function generate404Page() {
  const bodyHtml = `
          <section class="hero-card">
            <h1>
              <span class="lang-en">404 — Page Not Found</span>
              <span class="lang-de">404 — Seite nicht gefunden</span>
            </h1>
            <p class="lead">
              <span class="lang-en">The requested migration path or documentation route does not exist on ZeroLog Pipeline Converter.</span>
              <span class="lang-de">Der angeforderte Migrationspfad oder Dokumentationslink existiert auf dem ZeroLog Pipeline Converter nicht.</span>
            </p>
            <div class="actions">
              <a class="btn btn-primary" href="/"><span class="lang-en">Back to Converter</span><span class="lang-de">Zurück zum Konverter</span></a>
              <a class="btn" href="/compatibility/"><span class="lang-en">Compatibility Matrix</span><span class="lang-de">Kompatibilitätsmatrix</span></a>
              <a class="btn" href="/docs/"><span class="lang-en">Documentation</span><span class="lang-de">Dokumentation</span></a>
            </div>
          </section>`;

  const html = renderShell({
    title: '404 Not Found — ZeroLog Pipeline Converter',
    description: 'Page not found on ZeroLog Pipeline Converter.',
    canonicalPath: '/404.html',
    activeNav: '',
    noindex: true,
    bodyHtml,
  });

  writeOut('404.html', html);
}

function generateOperationalFiles() {
  const builtAt = new Date().toISOString();
  const releaseSha = getReleaseSha();
  const wasmSha256 = computeWasmSha256();

  // 1. /healthz
  writeOut('healthz', 'ok\n');

  // 2. /status.json and /api/v1/status
  const statusPayload = {
    service: SERVICE_NAME,
    status: 'ok',
    version: VERSION,
    release_sha: releaseSha,
    engine_version: ENGINE_VERSION,
    ir_schema_version: IR_SCHEMA_VERSION,
    local_only: true,
    wasm_sha256: wasmSha256,
    platforms: PLATFORMS.map((p) => p.id),
    directions: DIRECTIONS.map((d) => ({
      from: d.from,
      to: d.to,
      slug: d.slug,
      url: `${SITE_ORIGIN}/${d.slug}/`,
    })),
    built_at: builtAt,
  };
  const statusJson = JSON.stringify(statusPayload, null, 2) + '\n';
  writeOut('status.json', statusJson);
  writeOut('api/v1/status', statusJson);

  // 3. /robots.txt
  writeOut(
    'robots.txt',
    `User-agent: *\nAllow: /\n\nSitemap: ${SITE_ORIGIN}/sitemap.xml\n`
  );

  // 4. /sitemap.xml
  const sitemapUrls = [
    { loc: `${SITE_ORIGIN}/`, priority: '1.0' },
    { loc: `${SITE_ORIGIN}/compatibility/`, priority: '0.9' },
    { loc: `${SITE_ORIGIN}/docs/`, priority: '0.8' },
    ...DIRECTIONS.map((d) => ({ loc: `${SITE_ORIGIN}/${d.slug}/`, priority: '0.85' })),
  ];
  const lastmod = builtAt.slice(0, 10);
  const sitemapXml = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${sitemapUrls
  .map(
    (u) => `  <url>
    <loc>${u.loc}</loc>
    <lastmod>${lastmod}</lastmod>
    <priority>${u.priority}</priority>
  </url>`
  )
  .join('\n')}
</urlset>
`;
  writeOut('sitemap.xml', sitemapXml);

  // 5. /manifest.webmanifest
  const manifest = {
    name: 'ZeroLog Pipeline Converter',
    short_name: 'Pipeline Converter',
    description:
      'Migrate across all 12 platforms (132 directions): GitHub Actions, GitLab CI/CD, Forgejo Actions, Gitea Actions, Woodpecker CI, Drone CI, Jenkins (Declarative), Azure DevOps Pipelines, Bitbucket Pipelines, CircleCI, Tekton Pipelines, and Argo Workflows locally in WebAssembly with zero uploads.',
    start_url: '/',
    scope: '/',
    display: 'standalone',
    background_color: '#0D0D10',
    theme_color: '#633BFF',
    icons: [
      {
        src: '/assets/icon-192.png',
        sizes: '192x192',
        type: 'image/png',
        purpose: 'any',
      },
      {
        src: '/assets/icon-512.png',
        sizes: '512x512',
        type: 'image/png',
        purpose: 'any',
      },
      {
        src: '/assets/icon-maskable-512.png',
        sizes: '512x512',
        type: 'image/png',
        purpose: 'maskable',
      },
    ],
  };
  writeOut('manifest.webmanifest', JSON.stringify(manifest, null, 2) + '\n');

  // 6. /llms.txt
  const plannedNames = ROADMAP_PLATFORMS.map((p) => p.name.replace(/\s*\([^)]*\)$/, '')).join(', ');
  const honestyLine =
    ROADMAP_PLATFORMS.length === 0
      ? `- Honesty policy: All ${PLATFORMS.length}/${PLATFORMS.length} Masterplan platforms (${DIRECTIONS.length} directed pairs) are live in v${VERSION}; every direction reports explicit fidelity statuses and security blockers with zero inflated claims.`
      : `- Honesty policy: Planned roadmap platforms (${plannedNames}) are explicitly marked planned and never advertised as live.`;
  const llmsTxt = `# ZeroLog Pipeline Converter

> Deterministic, security-first CI/CD pipeline migration running 100% locally in WebAssembly. Zero uploads, zero trackers, Public Good by ZeroLog.

## Core URLs
- Converter App: ${SITE_ORIGIN}/
- Compatibility Matrix: ${SITE_ORIGIN}/compatibility/
- Documentation & Security: ${SITE_ORIGIN}/docs/
- Status Endpoint: ${SITE_ORIGIN}/status.json
- Health Check: ${SITE_ORIGIN}/healthz

## Live Platforms (${PLATFORMS.length} Platforms, ${DIRECTIONS.length} Bidirectional Paths)
${PLATFORMS.map((p) => `- ${p.name} (${p.file})`).join('\n')}

## Live Migration Guides
${DIRECTIONS.map((d) => `- ${PLATFORM_BY_ID[d.from].name} to ${PLATFORM_BY_ID[d.to].name}: ${SITE_ORIGIN}/${d.slug}/`).join('\n')}

## Security & Architecture
- Intermediate Representation: ${IR_SCHEMA_VERSION}
- Execution model: Compiled Rust WASM in browser Web Worker; YAML and Declarative Jenkinsfile parsed purely as data (no script or Groovy execution).
- Transparency & UX: Deterministic topological Execution DAG preview (waves, edges, critical path, approval gates) and 100% client-side 12-platform source auto-detection.
- Scripted Jenkinsfiles: Statically analyzed only, never executed, and always flagged with PL-JENKINS-SCRIPTED-STATIC (blocked readiness).
- Secret handling: Referenced secret names are translated; hardcoded secret literals are redacted and block export.
${honestyLine}
`;
  writeOut('llms.txt', llmsTxt);

  // 7. /_headers (Cloudflare Pages)
  const headersContent = `/*
  Content-Security-Policy: ${CSP_VALUE}
  Strict-Transport-Security: max-age=63072000; includeSubDomains; preload
  Cross-Origin-Opener-Policy: same-origin
  Cross-Origin-Resource-Policy: same-origin
  X-Frame-Options: DENY
  X-Content-Type-Options: nosniff
  Referrer-Policy: no-referrer
  Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=(), usb=()

/assets/*
  Cache-Control: public, max-age=31536000, immutable

/healthz
  Content-Type: text/plain; charset=utf-8
  Cache-Control: no-store

/status.json
  Content-Type: application/json; charset=utf-8
  Cache-Control: public, max-age=60

/api/v1/status
  Content-Type: application/json; charset=utf-8
  Cache-Control: public, max-age=60

/manifest.webmanifest
  Content-Type: application/manifest+json; charset=utf-8
  Cache-Control: public, max-age=3600
`;
  writeOut('_headers', headersContent);
}

function main() {
  fs.mkdirSync(DIST_DIR, { recursive: true });
  syncPublicAssets();
  generateCompatibilityPage();
  generateDocsPage();
  for (const dir of DIRECTIONS) {
    generateDirectionPage(dir);
  }
  generate404Page();
  generateOperationalFiles();
  console.log(
    `Generated static SEO pages (compatibility, docs, ${DIRECTIONS.length} directions, 404) and operational files in ${DIST_DIR}`
  );
}

main();
