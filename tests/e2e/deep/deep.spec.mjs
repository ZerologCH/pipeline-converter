#!/usr/bin/env node
/**
 * ZeroLog Pipeline Converter — Playwright E2E Deep Monitoring Suite
 *
 * Covers:
 *  1. All 132 conversion directions (12 platforms) with realistic Golden Fixtures
 *  2. Browser security negative tests (synthetic literal secret non-leak, approval gate / permissions blockers, Scripted Jenkinsfile static-only analysis, Drone CI privileged + literal secret, Bitbucket Pipelines OIDC + literal secret, Argo Workflows privileged + literal secret)
 *  3. Strict network privacy proof (ZERO external requests, ZERO POST/PUT/PATCH)
 *  4. All page types, SEO (canonical, hreflang, title, description, JSON-LD), sitemap 200s, zero broken internal links
 *  5. Exact design token parity with converter.zerolog.ch in Light and Dark modes
 *  6. Responsive viewports (1440x900 & 390x844) in both Light & Dark modes with zero horizontal overflow
 *  7. DE/EN localization, Swiss German spelling (zero eszett), zero emojis
 *  8. Accessibility basics (landmarks, single h1, keyboard focusability, aria-label on icon buttons, lang attribute)
 *
 * Usage:
 *   BASE_URL=http://127.0.0.1:4173 node deep/deep.spec.mjs
 *   BASE_URL=https://pipeline-converter.zerolog.ch node deep/deep.spec.mjs
 */

import assert from 'node:assert/strict';
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import yaml from 'js-yaml';
import { chromium } from 'playwright';

// Official ZeroLog crystal ZL brand assets (SHA-256 hashes from luca/zerolog)
const OFFICIAL_BRAND_SHA256 = {
  '/assets/zerolog-klein.webp': '473c7351ef764387d820a2b67ee61f83f4b8f1a70717257054ebf607a536d07e',
  '/assets/favicon.ico': 'adb360df72528f94fffbbd7bd93c667f30fd2c0571ccfab7a07ac6d6c5abea33',
  '/favicon.ico': 'adb360df72528f94fffbbd7bd93c667f30fd2c0571ccfab7a07ac6d6c5abea33',
  '/assets/icon-32.png': 'c3632eea72ec85cd48d53ff67504a1491041de7ea96a5f02a25417b00d5cb3a5',
  '/assets/icon-128.png': '699a85651bd7a20012d10cffd54d017d366f79bf8f769dafc672f2e08071b684',
  '/assets/icon-192.png': '6a7c0d0a9c514fd4df59114e72f8e691f87f559a6de68a4ce004d93eb369cdb1',
  '/assets/icon-512.png': 'ec8102b653b229d908d701561aaddeaa5fb6c17e7e5c6ce367fca6bc12075517',
  '/assets/icon-maskable-512.png': 'a1842e5656b0e97862b044db257f79077918b3172e07a0607658ee055225829f',
  '/assets/apple-touch-icon.png': '75488be0d4c8d1916fb6830e3b4e0926e462192d244a8cee918c6ee14b4a4fb3',
  '/apple-touch-icon.png': '75488be0d4c8d1916fb6830e3b4e0926e462192d244a8cee918c6ee14b4a4fb3',
};

const BASE_URL = (process.env.BASE_URL || 'http://127.0.0.1:4173').replace(/\/+$/, '');
const BASE_ORIGIN = new URL(BASE_URL).origin;

const EMOJI_RE = /\p{Extended_Pictographic}/u;
const ESZETT_RE = /\u00df/;

const SYNTHETIC_SECRET = 'gh' + 'p_TESTLITERALSECRETVALUE1234567890abcdef';

const PLATFORMS = [
  'github-actions',
  'gitlab-ci',
  'forgejo-actions',
  'gitea-actions',
  'woodpecker-ci',
  'drone-ci',
  'jenkins-declarative',
  'azure-pipelines',
  'bitbucket-pipelines',
  'circleci',
  'tekton',
  'argo-workflows',
];

const DIRECTIONS = [];
for (const src of PLATFORMS) {
  for (const dst of PLATFORMS) {
    if (src !== dst) DIRECTIONS.push([src, dst]);
  }
}

// Realistic Golden Fixtures per source platform (Matrix, Cache, Secret Refs,
// Trigger/Cron, Artifacts, Deployments, Environments, Approval Gates, Permissions, Supply-Chain Pins)
const GOLDEN_FIXTURES = {
  'github-actions': {
    expectedSecrets: ['DEPLOY_TOKEN', 'REGISTRY_USER'],
    yaml: `name: Full CI/CD Pipeline
on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
  schedule:
    - cron: '0 3 * * 1'

permissions:
  contents: read
  id-token: write

jobs:
  test:
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    strategy:
      fail-fast: false
      matrix:
        node: ['20', '22']
    steps:
      - name: Checkout
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Cache npm
        uses: actions/cache@0c907a75c2c80ebcb7f088228285e798b750cf8f
        with:
          path: ~/.npm
          key: npm-\${{ runner.os }}-\${{ matrix.node }}
      - name: Install and test
        run: |
          npm ci
          npm test
      - name: Upload coverage
        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: coverage-\${{ matrix.node }}
          path: coverage/
          retention-days: 7

  deploy:
    needs: [test]
    if: github.ref == 'refs/heads/main' && github.event_name == 'push'
    runs-on: ubuntu-24.04
    environment:
      name: production
      url: https://app.example.invalid
    env:
      DEPLOY_TOKEN: \${{ secrets.DEPLOY_TOKEN }}
      REGISTRY_USER: \${{ secrets.REGISTRY_USER }}
    steps:
      - name: Checkout
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Deploy release
        run: ./scripts/deploy.sh --env production
`,
  },

  'gitlab-ci': {
    expectedSecrets: ['PROD_API_KEY'],
    yaml: `stages:
  - test
  - build
  - deploy

default:
  image: node:22-alpine
  timeout: 15m

cache:
  key: npm-\${CI_COMMIT_REF_SLUG}
  paths:
    - .npm/

unit_test:
  stage: test
  parallel:
    matrix:
      - NODE_VERSION: ["20", "22"]
  image: node:\${NODE_VERSION}-alpine
  before_script:
    - npm ci --cache .npm --prefer-offline
  script:
    - npm test
  artifacts:
    expire_in: 7 days
    paths:
      - coverage/
  rules:
    - if: '$CI_PIPELINE_SOURCE == "merge_request_event"'
    - if: '$CI_COMMIT_BRANCH == "main"'
    - if: '$CI_PIPELINE_SOURCE == "schedule"'

build_bundle:
  stage: build
  needs:
    - unit_test
  script:
    - npm run build
  artifacts:
    expire_in: 14 days
    paths:
      - dist/

deploy_production:
  stage: deploy
  needs:
    - build_bundle
  environment:
    name: production
    url: https://app.example.invalid
  when: manual
  variables:
    API_KEY: $PROD_API_KEY
  script:
    - ./scripts/deploy.sh --env production
  rules:
    - if: '$CI_COMMIT_BRANCH == "main"'
`,
  },

  'forgejo-actions': {
    expectedSecrets: ['RELEASE_TOKEN'],
    yaml: `name: Forgejo CI Pipeline
on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
  schedule:
    - cron: '30 2 * * *'

permissions:
  contents: read

jobs:
  build_and_test:
    runs-on: ubuntu-24.04
    strategy:
      matrix:
        rust: ['1.84', '1.85']
    steps:
      - name: Checkout
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Run tests
        run: cargo test --locked
      - name: Upload artifact
        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: bin-\${{ matrix.rust }}
          path: target/release/

  release:
    needs: [build_and_test]
    runs-on: ubuntu-24.04
    environment:
      name: production
    env:
      RELEASE_TOKEN: \${{ secrets.RELEASE_TOKEN }}
    steps:
      - name: Publish release
        run: ./scripts/publish.sh
`,
  },

  'gitea-actions': {
    expectedSecrets: ['GITEA_DEPLOY_TOKEN'],
    yaml: `name: Gitea Actions CI
on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
  schedule:
    - cron: '15 4 * * 1'

permissions:
  contents: read

jobs:
  test:
    runs-on: ubuntu-latest
    timeout-minutes: 15
    strategy:
      matrix:
        node: ['20', '22']
    steps:
      - name: Checkout
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Run tests
        run: |
          npm ci
          npm test
      - name: Upload coverage
        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: coverage-\${{ matrix.node }}
          path: coverage/

  deploy:
    needs: [test]
    runs-on: ubuntu-latest
    environment: production
    env:
      GITEA_DEPLOY_TOKEN: \${{ secrets.GITEA_DEPLOY_TOKEN }}
    steps:
      - name: Deploy release
        run: ./scripts/deploy.sh --env production
`,
  },

  'woodpecker-ci': {
    expectedSecrets: ['DEPLOY_KEY'],
    yaml: `when:
  - event: push
    branch: main
  - event: pull_request
  - event: cron
    cron: nightly

matrix:
  GO_VERSION:
    - "1.23"
    - "1.24"

steps:
  - name: test
    image: golang:\${GO_VERSION}-alpine
    commands:
      - go test ./...

  - name: build
    image: golang:\${GO_VERSION}-alpine
    depends_on:
      - test
    commands:
      - go build -o dist/app ./cmd/app

  - name: deploy
    image: alpine:3.21
    depends_on:
      - build
    environment:
      DEPLOY_KEY:
        from_secret: deploy_key
    when:
      event: push
      branch: main
    commands:
      - ./scripts/deploy.sh
`,
  },

  'drone-ci': {
    expectedSecrets: ['DRONE_DEPLOY_TOKEN'],
    yaml: `kind: pipeline
type: docker
name: default

trigger:
  branch:
    - main
  event:
    - push
    - pull_request

services:
  - name: cache-redis
    image: redis:7-alpine

steps:
  - name: test
    image: golang:1.24-alpine
    commands:
      - go test -race ./...

  - name: build
    image: golang:1.24-alpine
    depends_on:
      - test
    commands:
      - go build -o dist/app ./cmd/app

  - name: deploy
    image: alpine:3.21
    depends_on:
      - build
    environment:
      DEPLOY_ENV: production
      DRONE_DEPLOY_TOKEN:
        from_secret: drone_deploy_token
    when:
      branch:
        - main
      event:
        - push
        - promote
    commands:
      - ./scripts/deploy.sh --env production
`,
  },

  'jenkins-declarative': {
    expectedSecrets: ['NPM_TOKEN', 'DEPLOY_TOKEN'],
    yaml: `pipeline {
    agent {
        docker {
            image 'node:22-alpine'
        }
    }

    triggers {
        cron('0 3 * * 1')
    }

    options {
        timeout(time: 15, unit: 'MINUTES')
        disableConcurrentBuilds()
    }

    environment {
        NPM_TOKEN = credentials('NPM_TOKEN')
    }

    stages {
        stage('Test') {
            matrix {
                axes {
                    axis {
                        name 'NODE_VERSION'
                        values '20', '22'
                    }
                }
                stages {
                    stage('Unit Tests') {
                        steps {
                            sh 'npm ci'
                            sh 'npm test'
                        }
                    }
                }
            }
        }

        stage('Deploy Production') {
            when {
                branch 'main'
            }
            input {
                message 'Approve production deploy?'
            }
            steps {
                withCredentials([string(credentialsId: 'DEPLOY_TOKEN', variable: 'DEPLOY_TOKEN')]) {
                    sh './scripts/deploy.sh --env production'
                }
            }
        }
    }
}
`,
  },

  'azure-pipelines': {
    expectedSecrets: ['DEPLOY_TOKEN'],
    yaml: `trigger:
  branches:
    include:
      - main

pr:
  branches:
    include:
      - main

schedules:
  - cron: '0 3 * * 1'
    displayName: Weekly Monday build
    branches:
      include:
        - main

pool:
  vmImage: 'ubuntu-latest'

stages:
  - stage: Test
    displayName: Test
    jobs:
      - job: UnitTest
        timeoutInMinutes: 15
        strategy:
          matrix:
            node20:
              NODE_VERSION: '20'
            node22:
              NODE_VERSION: '22'
        steps:
          - checkout: self
            persistCredentials: false
          - task: Cache@2
            inputs:
              key: 'npm | "$(Agent.OS)" | package-lock.json'
              path: $(Pipeline.Workspace)/.npm
          - script: |
              npm ci
              npm test
            displayName: Install and test
          - task: PublishPipelineArtifact@1
            inputs:
              targetPath: coverage/
              artifact: coverage-$(NODE_VERSION)

  - stage: Deploy
    displayName: Deploy Production
    dependsOn: Test
    condition: and(succeeded(), eq(variables['Build.SourceBranch'], 'refs/heads/main'))
    jobs:
      - deployment: DeployProd
        environment: production
        strategy:
          runOnce:
            deploy:
              steps:
                - script: ./scripts/deploy.sh --env production
                  displayName: Deploy release
                  env:
                    DEPLOY_TOKEN: $(DEPLOY_TOKEN)
`,
  },

  'bitbucket-pipelines': {
    expectedSecrets: ['DEPLOY_TOKEN'],
    yaml: `image: node:22-alpine

definitions:
  services:
    postgres:
      image: postgres:16-alpine
      variables:
        POSTGRES_DB: app_test
        POSTGRES_HOST_AUTH_METHOD: trust
  caches:
    npm: ~/.npm

pipelines:
  default:
    - parallel:
        - step:
            name: Lint and Test
            caches:
              - npm
            services:
              - postgres
            script:
              - npm ci
              - npm test
            artifacts:
              - coverage/**
        - step:
            name: Build Bundle
            caches:
              - npm
            script:
              - npm ci
              - npm run build
            artifacts:
              - dist/**

  branches:
    main:
      - step:
          name: Test on Main
          caches:
            - npm
          script:
            - npm ci
            - npm test
      - step:
          name: Deploy Production
          deployment: production
          trigger: manual
          script:
            - ./scripts/deploy.sh --env production --token "$DEPLOY_TOKEN"
`,
  },

  circleci: {
    expectedSecrets: ['DEPLOY_TOKEN'],
    yaml: `version: 2.1

jobs:
  test:
    docker:
      - image: cimg/node:22.0
      - image: cimg/postgres:16.4
        environment:
          POSTGRES_DB: app_test
          POSTGRES_HOST_AUTH_METHOD: trust
    steps:
      - checkout
      - restore_cache:
          keys:
            - npm-v1-{{ checksum "package-lock.json" }}
      - run:
          name: Install and test
          command: |
            npm ci
            npm test
      - save_cache:
          key: npm-v1-{{ checksum "package-lock.json" }}
          paths:
            - ~/.npm
      - store_artifacts:
          path: coverage

  deploy:
    docker:
      - image: cimg/node:22.0
    steps:
      - checkout
      - run:
          name: Deploy production
          command: ./scripts/deploy.sh --env production --token "$DEPLOY_TOKEN"

workflows:
  build_and_deploy:
    jobs:
      - test
      - approve_prod:
          type: approval
          requires:
            - test
          filters:
            branches:
              only: main
      - deploy:
          requires:
            - approve_prod
          filters:
            branches:
              only: main
`,
  },

  tekton: {
    expectedSecrets: ['DEPLOY_TOKEN'],
    yaml: `apiVersion: tekton.dev/v1
kind: Pipeline
metadata:
  name: build-and-deploy
spec:
  workspaces:
    - name: source
  tasks:
    - name: test
      workspaces:
        - name: source
          workspace: source
      taskSpec:
        workspaces:
          - name: source
        steps:
          - name: run-tests
            image: node:22-alpine
            workingDir: $(workspaces.source.path)
            script: |
              #!/bin/sh
              set -e
              npm ci
              npm test

    - name: build
      runAfter:
        - test
      workspaces:
        - name: source
          workspace: source
      taskSpec:
        workspaces:
          - name: source
        steps:
          - name: compile-bundle
            image: node:22-alpine
            workingDir: $(workspaces.source.path)
            script: |
              #!/bin/sh
              set -e
              npm run build

    - name: deploy
      runAfter:
        - build
      workspaces:
        - name: source
          workspace: source
      taskSpec:
        workspaces:
          - name: source
        steps:
          - name: release-prod
            image: node:22-alpine
            workingDir: $(workspaces.source.path)
            env:
              - name: DEPLOY_TOKEN
                valueFrom:
                  secretKeyRef:
                    name: pipeline-secrets
                    key: DEPLOY_TOKEN
            script: |
              #!/bin/sh
              set -e
              ./scripts/deploy.sh --env production
`,
  },

  'argo-workflows': {
    expectedSecrets: ['DEPLOY_TOKEN'],
    yaml: `apiVersion: argoproj.io/v1alpha1
kind: Workflow
metadata:
  generateName: build-and-deploy-
spec:
  entrypoint: ci-dag
  templates:
    - name: ci-dag
      dag:
        tasks:
          - name: test
            template: run-tests
          - name: approve-prod
            dependencies: [test]
            template: manual-approval
          - name: deploy
            dependencies: [approve-prod]
            template: deploy-prod

    - name: run-tests
      script:
        image: node:22-alpine
        command: [sh]
        source: |
          set -e
          npm ci
          npm test

    - name: manual-approval
      suspend: {}

    - name: deploy-prod
      script:
        image: node:22-alpine
        command: [sh]
        env:
          - name: DEPLOY_TOKEN
            valueFrom:
              secretKeyRef:
                name: pipeline-secrets
                key: DEPLOY_TOKEN
        source: |
          set -e
          ./scripts/deploy.sh --env production
`,
  },
};

const EXPECTED_TOKENS = {
  light: {
    '--bg': '#FFFFFF',
    '--card': '#FAFAFA',
    '--border': '#E4E4E7',
    '--fg': '#09090B',
    '--accent': '#633BFF',
  },
  dark: {
    '--bg': '#0D0D10',
    '--card': '#141417',
    '--border': '#303036',
    '--fg': '#FAFAFA',
    '--accent': '#633BFF',
  },
};

const HTML_ROUTES = [
  '/',
  '/compatibility/',
  '/docs/',
  '/github-actions-to-gitlab/',
  '/gitlab-to-github-actions/',
  '/github-actions-to-woodpecker/',
  '/github-actions-to-jenkins/',
  '/jenkins-to-github-actions/',
  '/github-actions-to-gitea/',
  '/gitea-to-github-actions/',
  '/github-actions-to-drone/',
  '/drone-to-github-actions/',
  '/github-actions-to-azure-devops/',
  '/azure-devops-to-github-actions/',
  '/github-actions-to-bitbucket/',
  '/bitbucket-to-github-actions/',
  '/github-actions-to-circleci/',
  '/circleci-to-github-actions/',
  '/github-actions-to-tekton/',
  '/tekton-to-github-actions/',
  '/github-actions-to-argo-workflows/',
  '/argo-workflows-to-github-actions/',
];

function resolveChromiumLaunchOptions() {
  const env = { ...process.env };
  const chromeLibs = process.env.CHROME_LIB_DIR || '';
  const fontConf = process.env.CHROME_FONTCONFIG_FILE || '';

  if (chromeLibs && fs.existsSync(chromeLibs)) {
    const existing = env.LD_LIBRARY_PATH || '';
    if (!existing.includes(chromeLibs)) {
      env.LD_LIBRARY_PATH = existing ? `${chromeLibs}:${existing}` : chromeLibs;
    }
  }
  if (!env.FONTCONFIG_FILE && fontConf && fs.existsSync(fontConf)) {
    env.FONTCONFIG_FILE = fontConf;
  }

  let executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH || undefined;
  if (!executablePath) {
    const defaultExe = chromium.executablePath();
    if (!fs.existsSync(defaultExe)) {
      const cacheRoot = path.join(os.homedir(), '.cache', 'ms-playwright');
      if (fs.existsSync(cacheRoot)) {
        const dirs = fs
          .readdirSync(cacheRoot)
          .filter((d) => d.startsWith('chromium_headless_shell-'))
          .sort()
          .reverse();
        for (const d of dirs) {
          const candidate = path.join(
            cacheRoot,
            d,
            'chrome-headless-shell-linux64',
            'chrome-headless-shell'
          );
          if (fs.existsSync(candidate)) {
            executablePath = candidate;
            break;
          }
        }
      }
    }
  }

  return {
    headless: true,
    ...(executablePath ? { executablePath } : {}),
    env,
  };
}

function normalizeColor(raw) {
  const s = (raw || '').trim();
  if (s.startsWith('#')) {
    if (s.length === 4) {
      return `#${s[1]}${s[1]}${s[2]}${s[2]}${s[3]}${s[3]}`.toUpperCase();
    }
    return s.toUpperCase();
  }
  const rgb = s.match(/^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i);
  if (rgb) {
    const hex = [rgb[1], rgb[2], rgb[3]]
      .map((n) => Number(n).toString(16).padStart(2, '0'))
      .join('')
      .toUpperCase();
    return `#${hex}`;
  }
  return s.toUpperCase();
}

const results = [];

async function runCheck(name, fn) {
  const t0 = Date.now();
  try {
    await fn();
    const ms = Date.now() - t0;
    results.push({ name, ok: true, ms });
    console.log(`  PASS  ${name} (${ms} ms)`);
  } catch (err) {
    const ms = Date.now() - t0;
    results.push({ name, ok: false, ms, error: err });
    console.error(`  FAIL  ${name} (${ms} ms)\n        ${err?.message || err}`);
  }
}

async function setTheme(page, mode) {
  const isDark = await page.evaluate(() =>
    document.documentElement.classList.contains('dark')
  );
  if ((mode === 'dark' && !isDark) || (mode === 'light' && isDark)) {
    const toggle = page.locator('[data-testid="theme-toggle"], #seo-theme-toggle, #theme-toggle, button[aria-label*="theme" i], button[aria-label*="Design" i]').first();
    await toggle.click();
    await page.waitForFunction(
      (wantDark) => document.documentElement.classList.contains('dark') === wantDark,
      mode === 'dark'
    );
  }
}

async function setLang(page, lang) {
  const current = await page.evaluate(() => document.documentElement.lang.toLowerCase());
  const wantDe = lang === 'de';
  if ((wantDe && !current.startsWith('de')) || (!wantDe && current.startsWith('de'))) {
    const toggle = page.locator('[data-testid="lang-toggle"], #seo-lang-toggle, #lang-toggle').first();
    await toggle.click();
    await page.waitForFunction(
      (isDe) => document.documentElement.lang.toLowerCase().startsWith(isDe ? 'de' : 'en'),
      wantDe
    );
  }
}

async function convertInBrowser(page, src, dst, inputYaml) {
  await page.getByTestId('source-platform').selectOption(src);
  await page.getByTestId('target-platform').selectOption(dst);
  await page.getByTestId('pipeline-input').fill(inputYaml);
  await page.getByTestId('convert-btn').click();
  await page.waitForSelector('[data-testid="result-card"]', { timeout: 20_000 });
  // Ensure YAML tab is active to read output-yaml
  await page.getByTestId('tab-yaml').click();
  const outputYaml = (await page.getByTestId('output-yaml').textContent()) || '';
  const readiness = await page.getByTestId('readiness-banner').getAttribute('data-readiness');
  await page.getByTestId('tab-diagnostics').click();
  const diagText = (await page.locator('[role="tabpanel"]').innerText()) || '';
  return { outputYaml, readiness, diagText };
}

function assertDeclarativeJenkinsfile(text) {
  const stack = [];
  const pairs = { '{': '}', '(': ')', '[': ']' };
  const closers = new Set(['}', ')', ']']);
  let codeOnly = '';
  let i = 0;
  const n = text.length;

  while (i < n) {
    const ch = text[i];
    const next = i + 1 < n ? text[i + 1] : '';
    const next2 = i + 2 < n ? text[i + 2] : '';

    if (ch === '/' && next === '/') {
      i += 2;
      while (i < n && text[i] !== '\n') i += 1;
      continue;
    }
    if (ch === '/' && next === '*') {
      i += 2;
      while (i < n && !(text[i] === '*' && i + 1 < n && text[i + 1] === '/')) {
        if (text[i] === '\n') codeOnly += '\n';
        i += 1;
      }
      assert.ok(i < n, 'Unclosed block comment in Jenkinsfile');
      i += 2;
      continue;
    }
    if ((ch === "'" && next === "'" && next2 === "'") || (ch === '"' && next === '"' && next2 === '"')) {
      const q = ch;
      codeOnly += q + q;
      i += 3;
      let closed = false;
      while (i < n) {
        if (text[i] === '\\' && i + 1 < n) {
          if (text[i + 1] === '\n') codeOnly += '\n';
          i += 2;
          continue;
        }
        if (text[i] === q && i + 2 < n && text[i + 1] === q && text[i + 2] === q) {
          i += 3;
          closed = true;
          break;
        }
        if (text[i] === '\n') codeOnly += '\n';
        i += 1;
      }
      assert.ok(closed, `Unclosed triple-quoted string (${q}${q}${q}) in Jenkinsfile`);
      continue;
    }
    if (ch === "'" || ch === '"') {
      const q = ch;
      codeOnly += q + q;
      i += 1;
      let closed = false;
      while (i < n) {
        if (text[i] === '\\' && i + 1 < n) {
          i += 2;
          continue;
        }
        if (text[i] === q) {
          i += 1;
          closed = true;
          break;
        }
        assert.notEqual(text[i], '\n', `Unclosed string literal (${q}) in Jenkinsfile`);
        i += 1;
      }
      assert.ok(closed, `Unclosed string literal (${q}) in Jenkinsfile`);
      continue;
    }
    if (pairs[ch]) {
      stack.push(pairs[ch]);
    } else if (closers.has(ch)) {
      const expected = stack.pop();
      assert.equal(ch, expected, `Unbalanced delimiter in Jenkinsfile: expected '${expected}', got '${ch}'`);
    }
    codeOnly += ch;
    i += 1;
  }

  assert.equal(stack.length, 0, `Unclosed delimiters remaining in Jenkinsfile: ${stack.join(', ')}`);
  assert.ok(/(?:^|\n)\s*pipeline\s*\{/.test(codeOnly), 'Jenkinsfile missing top-level pipeline { block');
  assert.ok(/\bstages\s*\{/.test(codeOnly), 'Jenkinsfile missing stages { block');
  assert.ok(/\bstage\s*\(/.test(codeOnly), 'Jenkinsfile missing stage(...) declaration');
}

async function main() {
  const startedAt = Date.now();
  console.log('=== ZeroLog Pipeline Converter — E2E Deep Suite ===');
  console.log(`Target BASE_URL: ${BASE_URL}\n`);

  const browser = await chromium.launch(resolveChromiumLaunchOptions());

  try {
    // -----------------------------------------------------------------------
    // 1. All 132 Conversion Directions in Browser
    // -----------------------------------------------------------------------
    console.log(`--- [1/8] All ${DIRECTIONS.length} Conversion Directions ---`);
    {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        acceptDownloads: true,
      });
      const page = await context.newPage();
      const errors = [];
      page.on('console', (m) => { if (m.type() === 'error') errors.push(m.text()); });
      page.on('pageerror', (e) => errors.push(e.message));

      await page.goto(`${BASE_URL}/`, { waitUntil: 'networkidle', timeout: 30_000 });

      for (const [src, dst] of DIRECTIONS) {
        await runCheck(`Direction ${src} -> ${dst}`, async () => {
          const fixture = GOLDEN_FIXTURES[src];
          const { outputYaml, readiness, diagText } = await convertInBrowser(
            page,
            src,
            dst,
            fixture.yaml
          );

          assert.ok(outputYaml.trim().length > 40, 'Converted output is empty');

          // Validate target syntax (Declarative Jenkinsfile vs YAML)
          if (dst === 'jenkins-declarative') {
            assertDeclarativeJenkinsfile(outputYaml);
          } else {
            const docs = yaml.loadAll(outputYaml).filter((d) => d !== null && d !== undefined);
            assert.ok(docs.length >= 1, 'Output YAML parsed to zero documents');
            assert.equal(typeof docs[0], 'object', 'Output YAML root is not an object');
            if (dst === 'drone-ci') {
              assert.equal(docs[0].kind, 'pipeline', 'Drone CI output missing kind: pipeline');
              assert.ok(
                Array.isArray(docs[0].steps) && docs[0].steps.length >= 1,
                'Drone CI output missing non-empty steps array'
              );
            } else if (dst === 'azure-pipelines') {
              const hasStages = Array.isArray(docs[0].stages) && docs[0].stages.length >= 1;
              const hasJobs = Array.isArray(docs[0].jobs) && docs[0].jobs.length >= 1;
              const hasSteps = Array.isArray(docs[0].steps) && docs[0].steps.length >= 1;
              assert.ok(
                hasStages || hasJobs || hasSteps,
                'Azure DevOps Pipelines output missing non-empty stages, jobs, or steps array'
              );
            } else if (dst === 'bitbucket-pipelines') {
              assert.ok(
                docs[0].pipelines &&
                  typeof docs[0].pipelines === 'object' &&
                  !Array.isArray(docs[0].pipelines) &&
                  Object.keys(docs[0].pipelines).length >= 1,
                'Bitbucket Pipelines output missing non-empty pipelines object'
              );
            } else if (dst === 'circleci') {
              assert.ok(
                docs[0].version !== undefined && Number(docs[0].version) >= 2 && Number(docs[0].version) < 3,
                `CircleCI output missing version 2.x (got ${JSON.stringify(docs[0].version)})`
              );
              assert.ok(
                docs[0].jobs &&
                  typeof docs[0].jobs === 'object' &&
                  !Array.isArray(docs[0].jobs) &&
                  Object.keys(docs[0].jobs).length >= 1,
                'CircleCI output missing non-empty jobs mapping'
              );
              assert.ok(
                docs[0].workflows &&
                  typeof docs[0].workflows === 'object' &&
                  !Array.isArray(docs[0].workflows) &&
                  Object.keys(docs[0].workflows).length >= 1,
                'CircleCI output missing non-empty workflows mapping'
              );
            } else if (dst === 'tekton') {
              const pipelineDoc = docs.find((d) => d && d.kind === 'Pipeline') || docs[0];
              assert.ok(
                typeof pipelineDoc.apiVersion === 'string' && pipelineDoc.apiVersion.startsWith('tekton.dev/'),
                `Tekton output missing tekton.dev/ apiVersion (got ${JSON.stringify(pipelineDoc.apiVersion)})`
              );
              assert.equal(pipelineDoc.kind, 'Pipeline', `Tekton output expected kind 'Pipeline', got '${pipelineDoc.kind}'`);
              assert.ok(
                Array.isArray(pipelineDoc.spec?.tasks) && pipelineDoc.spec.tasks.length >= 1,
                'Tekton output missing non-empty spec.tasks array'
              );
            } else if (dst === 'argo-workflows') {
              const wfDoc = docs.find((d) => d && d.kind === 'Workflow') || docs[0];
              assert.ok(
                typeof wfDoc.apiVersion === 'string' && wfDoc.apiVersion.startsWith('argoproj.io/'),
                `Argo Workflows output missing argoproj.io/ apiVersion (got ${JSON.stringify(wfDoc.apiVersion)})`
              );
              assert.equal(wfDoc.kind, 'Workflow', `Argo Workflows output expected kind 'Workflow', got '${wfDoc.kind}'`);
              assert.ok(
                Array.isArray(wfDoc.spec?.templates) && wfDoc.spec.templates.length >= 1,
                'Argo Workflows output missing non-empty spec.templates array'
              );
            }
          }

          // Secret names preserved (case-insensitive for Woodpecker/Drone lowercase from_secret)
          const upperYaml = outputYaml.toUpperCase();
          for (const sec of fixture.expectedSecrets) {
            const dashed = sec.replace(/_/g, '-');
            assert.ok(
              upperYaml.includes(sec) || upperYaml.includes(dashed),
              `Secret name '${sec}' was not preserved in ${src} -> ${dst} output`
            );
          }

          // Readiness valid & diagnostics populated
          assert.ok(
            ['ready', 'review_required', 'blocked'].includes(readiness || ''),
            `Invalid readiness '${readiness}'`
          );
          assert.ok(diagText.trim().length > 0, 'Diagnostics panel is empty');
        });
      }

      await runCheck(`Zero console/page errors across all ${DIRECTIONS.length} browser conversions`, async () => {
        assert.deepEqual(errors, [], `Browser errors: ${errors.join('; ')}`);
      });

      await context.close();
    }

    // -----------------------------------------------------------------------
    // 2. Security Negative Tests in Browser
    // -----------------------------------------------------------------------
    console.log('\n--- [2/8] Browser Security Negative Tests ---');
    {
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await context.newPage();
      await page.goto(`${BASE_URL}/`, { waitUntil: 'networkidle' });

      await runCheck('Synthetic literal secret is blocked, never leaked, and emits PL-SEC-SECRET-LITERAL', async () => {
        const secretYaml = `name: Secret Leak Negative Test
on: [push]
jobs:
  deploy:
    runs-on: ubuntu-24.04
    env:
      GH_TOKEN: "${SYNTHETIC_SECRET}"
    steps:
      - name: Deploy
        run: echo "deploying"
`;
        const { outputYaml, readiness, diagText } = await convertInBrowser(
          page,
          'github-actions',
          'gitlab-ci',
          secretYaml
        );

        assert.ok(
          !outputYaml.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into output_yaml!'
        );
        const resultCardText = await page.getByTestId('result-card').innerText();
        assert.ok(
          !resultCardText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into rendered result card!'
        );
        assert.equal(readiness, 'blocked', `Expected readiness 'blocked', got '${readiness}'`);
        assert.ok(
          diagText.includes('PL-SEC-SECRET-LITERAL'),
          `Expected PL-SEC-SECRET-LITERAL in diagnostics, got:\n${diagText.slice(0, 400)}`
        );

        // Verify Compare tab shows redaction notice and NEVER leaks literal secret in source or target pane
        await page.getByTestId('tab-compare').click();
        await page.waitForSelector('[data-testid="compare-panel"]', { timeout: 10_000 });
        await page.waitForSelector('[data-testid="compare-redacted-notice"]', { timeout: 5_000 });
        const compareSourceText = await page.getByTestId('compare-source-pane').innerText();
        const compareTargetText = await page.getByTestId('compare-target-pane').innerText();
        assert.ok(
          !compareSourceText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Compare source pane!'
        );
        assert.ok(
          !compareTargetText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Compare target pane!'
        );
        assert.ok(
          compareSourceText.includes('<REDACTED_SECRET_LITERAL>'),
          'Expected <REDACTED_SECRET_LITERAL> placeholder in Compare source pane'
        );

        // Verify Secret Setup & Rotation Checklist shows rotation guidance and NEVER leaks literal secret
        await page.getByTestId('tab-matrix').click();
        await page.waitForSelector('[data-testid="secret-checklist-section"]', { timeout: 10_000 });
        const checklistText = await page.getByTestId('secret-checklist-section').innerText();
        assert.ok(
          !checklistText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Secret Setup Checklist!'
        );
        assert.ok(
          checklistText.includes('GH_TOKEN') && checklistText.includes('Rotate immediately'),
          'Expected GH_TOKEN with rotation warning in Secret Setup Checklist'
        );
      });

      await runCheck('Protected environment / approval gate & restricted permissions surface blockers', async () => {
        const gatedYaml = `name: Protected Production Pipeline
on:
  push:
    branches: [main]
permissions:
  contents: read
  id-token: write
  deployments: write
jobs:
  deploy_prod:
    runs-on: ubuntu-24.04
    environment:
      name: production
      url: https://prod.example.invalid
    env:
      DEPLOY_TOKEN: \${{ secrets.DEPLOY_TOKEN }}
    steps:
      - name: Deploy
        run: ./deploy.sh
`;
        const { readiness, diagText } = await convertInBrowser(
          page,
          'github-actions',
          'woodpecker-ci',
          gatedYaml
        );
        assert.equal(readiness, 'blocked', `Expected readiness 'blocked', got '${readiness}'`);
        assert.ok(
          diagText.includes('PL-SEC-APPROVAL-GATE') || diagText.includes('PL-SEC-PERMISSIONS-LOSS'),
          `Expected PL-SEC-APPROVAL-GATE or PL-SEC-PERMISSIONS-LOSS in diagnostics, got:\n${diagText.slice(0, 500)}`
        );
      });

      await runCheck('Scripted Jenkinsfile is statically analyzed only, blocked, never leaks secrets, and emits PL-JENKINS-SCRIPTED-STATIC', async () => {
        const scriptedJenkins = `node('linux') {
  stage('Deploy') {
    withEnv(["DEPLOY_TOKEN=${SYNTHETIC_SECRET}"]) {
      sh './deploy.sh'
    }
  }
}
`;
        const { outputYaml, readiness, diagText } = await convertInBrowser(
          page,
          'jenkins-declarative',
          'github-actions',
          scriptedJenkins
        );

        assert.ok(
          !outputYaml.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Scripted Jenkinsfile output!'
        );
        const resultCardText = await page.getByTestId('result-card').innerText();
        assert.ok(
          !resultCardText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Scripted Jenkinsfile result card!'
        );
        assert.equal(readiness, 'blocked', `Expected readiness 'blocked', got '${readiness}'`);
        assert.ok(
          diagText.includes('PL-JENKINS-SCRIPTED-STATIC'),
          `Expected PL-JENKINS-SCRIPTED-STATIC in diagnostics, got:\n${diagText.slice(0, 500)}`
        );
        assert.ok(
          diagText.includes('PL-SEC-SECRET-LITERAL'),
          `Expected PL-SEC-SECRET-LITERAL in diagnostics, got:\n${diagText.slice(0, 500)}`
        );
      });

      await runCheck('Drone CI privileged step with literal secret is blocked, redacted, and emits PL-SEC-SECRET-LITERAL + PL-SEC-PERMISSIONS-LOSS', async () => {
        const dronePrivilegedSecret = `kind: pipeline
type: docker
name: privileged-secret-test

steps:
  - name: release
    image: alpine:3.21
    privileged: true
    environment:
      DEPLOY_TOKEN: "${SYNTHETIC_SECRET}"
    commands:
      - echo "releasing"
`;
        const { outputYaml, readiness, diagText } = await convertInBrowser(
          page,
          'drone-ci',
          'github-actions',
          dronePrivilegedSecret
        );

        assert.ok(
          !outputYaml.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Drone CI output_yaml!'
        );
        const resultCardText = await page.getByTestId('result-card').innerText();
        assert.ok(
          !resultCardText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Drone CI rendered result card!'
        );
        assert.equal(readiness, 'blocked', `Expected readiness 'blocked', got '${readiness}'`);
        assert.ok(
          diagText.includes('PL-SEC-SECRET-LITERAL'),
          `Expected PL-SEC-SECRET-LITERAL in Drone CI diagnostics, got:\n${diagText.slice(0, 500)}`
        );
        assert.ok(
          diagText.includes('PL-SEC-PERMISSIONS-LOSS'),
          `Expected PL-SEC-PERMISSIONS-LOSS in Drone CI diagnostics, got:\n${diagText.slice(0, 500)}`
        );
      });

      await runCheck('Bitbucket Pipelines OIDC step with literal secret is blocked, redacted, and emits PL-SEC-SECRET-LITERAL', async () => {
        const bitbucketOidcSecret = `image: alpine:3.21

pipelines:
  branches:
    main:
      - step:
          name: Deploy with OIDC
          oidc: true
          deployment: production
          trigger: manual
          script:
            - export DEPLOY_TOKEN="${SYNTHETIC_SECRET}"
            - echo "deploying"
`;
        const { outputYaml, readiness, diagText } = await convertInBrowser(
          page,
          'bitbucket-pipelines',
          'github-actions',
          bitbucketOidcSecret
        );

        assert.ok(
          !outputYaml.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Bitbucket Pipelines output_yaml!'
        );
        const resultCardText = await page.getByTestId('result-card').innerText();
        assert.ok(
          !resultCardText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Bitbucket Pipelines rendered result card!'
        );
        assert.equal(readiness, 'blocked', `Expected readiness 'blocked', got '${readiness}'`);
        assert.ok(
          diagText.includes('PL-SEC-SECRET-LITERAL'),
          `Expected PL-SEC-SECRET-LITERAL in Bitbucket Pipelines diagnostics, got:\n${diagText.slice(0, 500)}`
        );
      });

      await runCheck('Argo Workflows privileged container with literal secret is blocked, redacted, and emits PL-SEC-SECRET-LITERAL + PL-SEC-PERMISSIONS-LOSS', async () => {
        const argoPrivilegedSecret = `apiVersion: argoproj.io/v1alpha1
kind: Workflow
metadata:
  generateName: privileged-secret-test-
spec:
  entrypoint: release
  templates:
    - name: release
      container:
        image: alpine:3.21
        securityContext:
          privileged: true
        env:
          - name: DEPLOY_TOKEN
            value: "${SYNTHETIC_SECRET}"
        command: [sh, -c]
        args: ["echo releasing"]
`;
        const { outputYaml, readiness, diagText } = await convertInBrowser(
          page,
          'argo-workflows',
          'github-actions',
          argoPrivilegedSecret
        );

        assert.ok(
          !outputYaml.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Argo Workflows output_yaml!'
        );
        const resultCardText = await page.getByTestId('result-card').innerText();
        assert.ok(
          !resultCardText.includes(SYNTHETIC_SECRET),
          'CRITICAL: Synthetic literal secret leaked into Argo Workflows rendered result card!'
        );
        assert.equal(readiness, 'blocked', `Expected readiness 'blocked', got '${readiness}'`);
        assert.ok(
          diagText.includes('PL-SEC-SECRET-LITERAL'),
          `Expected PL-SEC-SECRET-LITERAL in Argo Workflows diagnostics, got:\n${diagText.slice(0, 500)}`
        );
        assert.ok(
          diagText.includes('PL-SEC-PERMISSIONS-LOSS'),
          `Expected PL-SEC-PERMISSIONS-LOSS in Argo Workflows diagnostics, got:\n${diagText.slice(0, 500)}`
        );
      });

      await context.close();
    }

    // -----------------------------------------------------------------------
    // 3. Strict Network Privacy Proof
    // -----------------------------------------------------------------------
    console.log('\n--- [3/8] Strict Network Privacy Proof (Zero Egress) ---');
    {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 900 },
        acceptDownloads: true,
      });
      const page = await context.newPage();

      await page.goto(`${BASE_URL}/`, { waitUntil: 'networkidle' });

      const externalRequests = [];
      const mutatingRequests = [];

      // Attach listener BEFORE loading input, converting, switching tabs, and exporting
      page.on('request', (req) => {
        const url = req.url();
        const method = req.method().toUpperCase();

        // Browser-local blob:/data: URLs for client-side download/workers are not network egress
        if (url.startsWith('blob:') || url.startsWith('data:')) {
          return;
        }

        if (['POST', 'PUT', 'PATCH'].includes(method)) {
          mutatingRequests.push(`${method} ${url}`);
        }
        try {
          const parsed = new URL(url);
          if (parsed.origin !== BASE_ORIGIN) {
            externalRequests.push(`${method} ${url}`);
          }
        } catch {
          externalRequests.push(`${method} ${url}`);
        }
      });

      await runCheck('Zero external requests and zero POST/PUT/PATCH during convert, tab switches & export', async () => {
        await page.getByTestId('source-platform').selectOption('github-actions');
        await page.getByTestId('target-platform').selectOption('gitlab-ci');
        await page.getByTestId('pipeline-input').fill(GOLDEN_FIXTURES['github-actions'].yaml);
        await page.getByTestId('convert-btn').click();
        await page.waitForSelector('[data-testid="result-card"]', { timeout: 20_000 });

        // Switch through all output tabs and verify #tab= URL hash sync
        for (const tabId of ['tab-compare', 'tab-dag', 'tab-diagnostics', 'tab-matrix', 'tab-report-md', 'tab-report-json', 'tab-yaml']) {
          await page.getByTestId(tabId).click();
          const expectedHash = `#tab=${tabId.replace(/^tab-/, '')}`;
          assert.equal(new URL(page.url()).hash, expectedHash, `Expected URL hash ${expectedHash} after clicking ${tabId}`);
        }

        // Verify redacted source & target copy buttons in Compare tab
        await page.getByTestId('tab-compare').click();
        assert.ok(
          (await page.getByTestId('copy-compare-source-btn').count()) === 1,
          'Expected copy-compare-source-btn in Compare tab'
        );
        assert.ok(
          (await page.getByTestId('copy-compare-target-btn').count()) === 1,
          'Expected copy-compare-target-btn in Compare tab'
        );
        await page.getByTestId('tab-yaml').click();

        // Export YAML & Bundle
        const dl1 = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-yaml-btn').click();
        await dl1;

        await page.getByTestId('tab-report-json').click();
        assert.ok((await page.getByTestId('copy-json-btn').count()) === 1, 'Expected copy-json-btn in Report (.json) tab');
        assert.ok((await page.getByTestId('copy-sarif-btn').count()) === 1, 'Expected copy-sarif-btn in Report (.json) tab');
        await page.getByTestId('view-sarif-btn').click();
        const sarifPreviewText = await page.getByTestId('report-json-preview').innerText();
        assert.ok(sarifPreviewText.includes('"version": "2.1.0"'), 'Expected SARIF 2.1.0 preview in Report (.json) tab');
        const dlSarif = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-sarif-btn').click();
        assert.equal((await dlSarif).suggestedFilename(), 'pipeline-migration-audit.sarif.json');
        await page.getByTestId('view-json-report-btn').click();
        const dl2 = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-bundle-btn').click();
        await dl2;

        // Filter Supply-Chain Pin Audit pills & export Supply-Chain CSV + zero-value .env.example + target secret setup script locally
        await page.getByTestId('tab-matrix').click();
        await page.getByTestId('pin-filter-sha_pinned').click();
        await page.getByTestId('pin-filter-all').click();
        const dlCsv = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-supply-chain-csv-btn').click();
        assert.equal((await dlCsv).suggestedFilename(), 'pipeline-supply-chain-audit.csv');

        assert.ok(
          (await page.getByTestId('copy-secret-script-btn').count()) === 1,
          'Expected copy-secret-script-btn in Secret Setup Checklist'
        );
        assert.ok(
          (await page.getByTestId('copy-secret-cli-btn').count()) >= 1,
          'Expected per-secret copy-secret-cli-btn in Secret Setup Checklist'
        );
        const dl3 = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-env-example-btn').click();
        assert.equal((await dl3).suggestedFilename(), 'pipeline-secrets.env.example');

        const dl4 = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-secret-script-btn').click();
        assert.equal((await dl4).suggestedFilename(), 'setup-target-secrets.sh');

        // Export Execution DAG Mermaid (.mmd) locally
        await page.getByTestId('tab-dag').click();
        assert.ok(
          (await page.getByTestId('copy-dag-mermaid-btn').count()) === 1,
          'Expected copy-dag-mermaid-btn in Execution DAG tab'
        );
        const dlMermaid = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-dag-mermaid-btn').click();
        assert.equal((await dlMermaid).suggestedFilename(), 'pipeline-execution-dag.mmd');

        // Filter diagnostics locally via instant search input
        await page.getByTestId('tab-diagnostics').click();
        const searchBox = page.getByTestId('diag-search-input');
        if ((await searchBox.count()) > 0) {
          await searchBox.fill('PL-');
          await page.getByTestId('diag-search-clear').click();
        }

        // Export zero-secret PR Migration Checklist Markdown locally
        await page.getByTestId('tab-report-md').click();
        const dl5 = page.waitForEvent('download', { timeout: 10_000 });
        await page.getByTestId('download-pr-checklist-btn').click();
        assert.equal((await dl5).suggestedFilename(), 'pipeline-pr-checklist.md');

        assert.deepEqual(
          externalRequests,
          [],
          `Forbidden external requests observed: ${externalRequests.join(', ')}`
        );
        assert.deepEqual(
          mutatingRequests,
          [],
          `Forbidden POST/PUT/PATCH requests observed: ${mutatingRequests.join(', ')}`
        );
      });

      await context.close();
    }

    // -----------------------------------------------------------------------
    // 4. All Page Types, SEO, Sitemap & Broken Internal Links
    // -----------------------------------------------------------------------
    console.log('\n--- [4/8] All Page Types, SEO, Sitemap & Internal Links ---');
    {
      // Static operational & crawlability files
      await runCheck('Static endpoints (/healthz, /status.json, /robots.txt, /sitemap.xml, /manifest.webmanifest, /404.html)', async () => {
        const healthz = await fetch(`${BASE_URL}/healthz`);
        assert.equal(healthz.status, 200);
        assert.equal((await healthz.text()).trim(), 'ok');

        const statusRes = await fetch(`${BASE_URL}/status.json`);
        assert.equal(statusRes.status, 200);
        const statusJson = await statusRes.json();
        assert.equal(statusJson.status, 'ok');
        assert.equal(statusJson.local_only, true);
        assert.ok(statusJson.platforms.length >= 12);
        assert.ok(statusJson.directions.length >= 132);

        const robots = await fetch(`${BASE_URL}/robots.txt`);
        assert.equal(robots.status, 200);
        const robotsText = await robots.text();
        assert.ok(/sitemap:/i.test(robotsText), 'robots.txt missing Sitemap directive');

        const manifest = await fetch(`${BASE_URL}/manifest.webmanifest`);
        assert.equal(manifest.status, 200);
        const manifestJson = await manifest.json();
        assert.ok(manifestJson.name, 'manifest.webmanifest missing name');
        assert.ok(Array.isArray(manifestJson.icons) && manifestJson.icons.length >= 3, 'manifest.webmanifest missing official PNG icons');
        for (const icon of manifestJson.icons) {
          assert.ok(icon.src.startsWith('/assets/icon-'), `manifest icon must be official self-hosted PNG, got '${icon.src}'`);
          assert.ok(!icon.src.includes('icon.svg'), `manifest icon must not reference custom icon.svg`);
          assert.equal(icon.type, 'image/png', `manifest icon '${icon.src}' must be image/png`);
        }

        const notFound = await fetch(`${BASE_URL}/404.html`);
        assert.ok(
          notFound.status === 200 || notFound.status === 404,
          `Unexpected /404.html status ${notFound.status}`
        );
        const notFoundBody = await notFound.text();
        assert.ok(notFoundBody.includes('404'), '/404.html does not mention 404');
        assert.ok(notFoundBody.includes('/assets/zerolog-klein.webp'), '/404.html missing official /assets/zerolog-klein.webp logo');
        assert.ok(notFoundBody.includes('/assets/favicon.ico'), '/404.html missing official /assets/favicon.ico');
        assert.ok(notFoundBody.includes('/assets/apple-touch-icon.png'), '/404.html missing official /assets/apple-touch-icon.png');
        assert.ok(!notFoundBody.includes('icon.svg'), '/404.html references forbidden icon.svg');
      });

      await runCheck('Official self-hosted ZeroLog crystal ZL brand assets match luca/zerolog SHA-256 & icon.svg is absent', async () => {
        for (const [assetPath, expectedSha] of Object.entries(OFFICIAL_BRAND_SHA256)) {
          const res = await fetch(`${BASE_URL}${assetPath}`);
          assert.equal(res.status, 200, `Official brand asset ${assetPath} returned HTTP ${res.status}`);
          const bytes = Buffer.from(await res.arrayBuffer());
          const actualSha = crypto.createHash('sha256').update(bytes).digest('hex');
          assert.equal(
            actualSha,
            expectedSha,
            `Official brand asset ${assetPath} SHA-256 mismatch: expected ${expectedSha}, got ${actualSha}`
          );
        }
        const forbiddenSvg = await fetch(`${BASE_URL}/assets/icon.svg`);
        assert.equal(
          forbiddenSvg.status,
          404,
          `Forbidden custom /assets/icon.svg must return 404, got HTTP ${forbiddenSvg.status}`
        );
      });

      await runCheck('Every URL in /sitemap.xml resolves with HTTP 200 and uses official ZeroLog brand icons (zero icon.svg)', async () => {
        const res = await fetch(`${BASE_URL}/sitemap.xml`);
        assert.equal(res.status, 200, `Expected 200 on /sitemap.xml, got ${res.status}`);
        const xml = await res.text();
        const locs = [...xml.matchAll(/<loc>\s*([^<\s]+)\s*<\/loc>/g)].map((m) => m[1]);
        assert.ok(locs.length >= 135, `Expected >= 135 URLs in sitemap.xml, found ${locs.length}`);

        for (const loc of locs) {
          const parsed = new URL(loc);
          const mappedUrl = `${BASE_URL}${parsed.pathname}${parsed.search}`;
          const r = await fetch(mappedUrl);
          assert.equal(r.status, 200, `Sitemap URL ${loc} (mapped to ${mappedUrl}) returned HTTP ${r.status}`);
          const html = await r.text();
          assert.ok(!html.includes('icon.svg'), `${parsed.pathname}: forbidden icon.svg reference found`);
          assert.ok(!/https?:\/\/zerolog\.ch\/(img|brand)\//.test(html), `${parsed.pathname}: forbidden cross-origin zerolog.ch image hotlink`);
          assert.ok(html.includes('/assets/favicon.ico'), `${parsed.pathname}: missing official /assets/favicon.ico`);
          assert.ok(html.includes('/assets/icon-32.png'), `${parsed.pathname}: missing official /assets/icon-32.png`);
          assert.ok(html.includes('/assets/apple-touch-icon.png'), `${parsed.pathname}: missing official /assets/apple-touch-icon.png`);
          if (parsed.pathname !== '/') {
            assert.ok(html.includes('/assets/zerolog-klein.webp'), `${parsed.pathname}: missing official /assets/zerolog-klein.webp`);
          }
        }
      });

      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await context.newPage();
      const internalLinks = new Set();

      for (const route of HTML_ROUTES) {
        await runCheck(`SEO, official ZeroLog logo & zero errors on ${route}`, async () => {
          const pageErrors = [];
          const consoleErrors = [];
          const onConsole = (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); };
          const onPageError = (e) => pageErrors.push(e.message);
          page.on('console', onConsole);
          page.on('pageerror', onPageError);

          try {
            const resp = await page.goto(`${BASE_URL}${route}`, { waitUntil: 'networkidle', timeout: 30_000 });
            assert.ok(resp && resp.status() === 200, `Route ${route} returned ${resp?.status()}`);

            const seo = await page.evaluate(() => {
              const title = document.title?.trim() || '';
              const desc = document.querySelector('meta[name="description"]')?.getAttribute('content')?.trim() || '';
              const canonical = document.querySelector('link[rel="canonical"]')?.getAttribute('href')?.trim() || '';
              const hreflangs = [...document.querySelectorAll('link[rel="alternate"][hreflang]')].map((el) => ({
                lang: el.getAttribute('hreflang'),
                href: el.getAttribute('href'),
              }));
              const jsonLdScripts = [...document.querySelectorAll('script[type="application/ld+json"]')].map(
                (el) => el.textContent || ''
              );
              const hrefs = [...document.querySelectorAll('a[href]')].map((a) => a.getAttribute('href') || '');
              const headerImg = document.querySelector('header a[href="/"] img');
              const footerImg = document.querySelector('footer img');
              const allImgSrcs = [...document.querySelectorAll('img')].map((el) => el.getAttribute('src') || '');
              const iconHrefs = [...document.querySelectorAll('head link[rel*="icon"]')].map((el) => el.getAttribute('href') || '');
              return {
                title,
                desc,
                canonical,
                hreflangs,
                jsonLdScripts,
                hrefs,
                headerImg: headerImg
                  ? {
                      src: headerImg.getAttribute('src') || '',
                      width: headerImg.getAttribute('width') || '',
                      height: headerImg.getAttribute('height') || '',
                      complete: headerImg.complete,
                      naturalWidth: headerImg.naturalWidth,
                    }
                  : null,
                footerImg: footerImg
                  ? {
                      src: footerImg.getAttribute('src') || '',
                      width: footerImg.getAttribute('width') || '',
                      height: footerImg.getAttribute('height') || '',
                    }
                  : null,
                allImgSrcs,
                iconHrefs,
              };
            });

            assert.ok(seo.title.length >= 10, `${route}: missing or too-short <title>`);
            assert.ok(seo.desc.length >= 25, `${route}: missing or too-short meta description`);
            assert.ok(seo.canonical.startsWith('https://'), `${route}: invalid canonical '${seo.canonical}'`);
            assert.ok(seo.headerImg, `${route}: missing header ZeroLog logo <img>`);
            assert.equal(seo.headerImg.src, '/assets/zerolog-klein.webp', `${route}: header logo must be /assets/zerolog-klein.webp`);
            assert.equal(seo.headerImg.width, '32', `${route}: header logo width must be 32`);
            assert.equal(seo.headerImg.height, '32', `${route}: header logo height must be 32`);
            assert.ok(seo.headerImg.complete && seo.headerImg.naturalWidth > 0, `${route}: header logo failed to load`);
            assert.ok(seo.footerImg, `${route}: missing footer ZeroLog logo <img>`);
            assert.equal(seo.footerImg.src, '/assets/zerolog-klein.webp', `${route}: footer logo must be /assets/zerolog-klein.webp`);
            for (const src of seo.allImgSrcs) {
              assert.ok(!src.includes('icon.svg'), `${route}: forbidden icon.svg in <img>`);
              assert.ok(!src.startsWith('http'), `${route}: external image hotlink forbidden (${src})`);
            }
            assert.ok(seo.iconHrefs.includes('/assets/favicon.ico'), `${route}: missing /assets/favicon.ico`);
            assert.ok(seo.iconHrefs.includes('/assets/apple-touch-icon.png'), `${route}: missing /assets/apple-touch-icon.png`);

            const langsPresent = new Set(seo.hreflangs.map((h) => h.lang));
            for (const requiredLang of ['en', 'de-CH', 'x-default']) {
              assert.ok(
                langsPresent.has(requiredLang),
                `${route}: missing hreflang='${requiredLang}' (found: ${[...langsPresent].join(', ')})`
              );
            }

            assert.ok(seo.jsonLdScripts.length >= 1, `${route}: missing JSON-LD script`);
            for (const rawJsonLd of seo.jsonLdScripts) {
              const parsedLd = JSON.parse(rawJsonLd);
              assert.ok(parsedLd['@context'], `${route}: JSON-LD missing @context`);
            }

            for (const href of seo.hrefs) {
              if (!href || href.startsWith('#') || href.startsWith('mailto:') || href.startsWith('javascript:')) {
                continue;
              }
              const resolved = new URL(href, `${BASE_URL}${route}`);
              if (resolved.origin === BASE_ORIGIN) {
                internalLinks.add(resolved.pathname + resolved.search);
              }
            }

            assert.deepEqual(consoleErrors, [], `${route} console errors: ${consoleErrors.join('; ')}`);
            assert.deepEqual(pageErrors, [], `${route} page errors: ${pageErrors.join('; ')}`);
          } finally {
            page.off('console', onConsole);
            page.off('pageerror', onPageError);
          }
        });
      }

      await runCheck(`Zero broken internal links across checked pages (${internalLinks.size} unique links)`, async () => {
        const broken = [];
        for (const relLink of internalLinks) {
          const r = await fetch(`${BASE_URL}${relLink}`);
          if (r.status >= 400) {
            broken.push(`${r.status} ${relLink}`);
          }
        }
        assert.deepEqual(broken, [], `Broken internal links: ${broken.join(', ')}`);
      });

      await context.close();
    }

    // -----------------------------------------------------------------------
    // 5. Design Consistency with converter.zerolog.ch
    // -----------------------------------------------------------------------
    console.log('\n--- [5/8] Design Token Parity (converter.zerolog.ch) ---');
    {
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await context.newPage();
      await page.goto(`${BASE_URL}/`, { waitUntil: 'networkidle' });

      for (const mode of ['light', 'dark']) {
        await runCheck(`Exact CSS custom properties match converter.zerolog.ch in ${mode} mode`, async () => {
          await setTheme(page, mode);
          const actual = await page.evaluate((tokenNames) => {
            const cs = getComputedStyle(document.documentElement);
            const out = {};
            for (const name of tokenNames) {
              out[name] = cs.getPropertyValue(name).trim();
            }
            return out;
          }, Object.keys(EXPECTED_TOKENS[mode]));

          for (const [token, expectedHex] of Object.entries(EXPECTED_TOKENS[mode])) {
            assert.equal(
              normalizeColor(actual[token]),
              expectedHex,
              `Token ${token} in ${mode} mode: expected ${expectedHex}, got '${actual[token]}'`
            );
          }
        });
      }

      await context.close();
    }

    // -----------------------------------------------------------------------
    // 6. Responsive Viewports (1440x900 & 390x844 in Light & Dark)
    // -----------------------------------------------------------------------
    console.log('\n--- [6/8] Responsive Viewports & Zero Horizontal Overflow ---');
    {
      const viewports = [
        { name: 'desktop-1440x900', width: 1440, height: 900 },
        { name: 'mobile-390x844', width: 390, height: 844 },
      ];

      for (const vp of viewports) {
        const context = await browser.newContext({ viewport: { width: vp.width, height: vp.height } });
        const page = await context.newPage();
        await page.goto(`${BASE_URL}/`, { waitUntil: 'networkidle' });

        for (const mode of ['light', 'dark']) {
          await runCheck(`Zero horizontal overflow on ${vp.name} (${mode})`, async () => {
            await setTheme(page, mode);
            const metrics = await page.evaluate(() => ({
              scrollWidth: document.documentElement.scrollWidth,
              innerWidth: window.innerWidth,
            }));
            assert.ok(
              metrics.scrollWidth <= metrics.innerWidth,
              `Horizontal overflow on ${vp.name} (${mode}): scrollWidth=${metrics.scrollWidth} > innerWidth=${metrics.innerWidth}`
            );
          });
        }

        await runCheck(`Execution DAG preview renders >= 2 job nodes with zero horizontal overflow on ${vp.name}`, async () => {
          await page.getByTestId('source-platform').selectOption('github-actions');
          await page.getByTestId('target-platform').selectOption('gitlab-ci');
          await page.getByTestId('pipeline-input').fill(GOLDEN_FIXTURES['github-actions'].yaml);
          await page.getByTestId('convert-btn').click();
          await page.waitForSelector('[data-testid="result-card"]', { timeout: 20_000 });

          await page.getByTestId('tab-dag').click();
          await page.waitForSelector('[data-testid="dag-preview-panel"]', { timeout: 10_000 });

          const jobNodeCount = await page.locator('[data-testid="dag-job-node"]').count();
          assert.ok(
            jobNodeCount >= 2,
            `Expected >= 2 dag-job-node cards in Execution DAG on ${vp.name}, found ${jobNodeCount}`
          );

          const metrics = await page.evaluate(() => ({
            scrollWidth: document.documentElement.scrollWidth,
            innerWidth: window.innerWidth,
          }));
          assert.ok(
            metrics.scrollWidth <= metrics.innerWidth,
            `Horizontal overflow in Execution DAG on ${vp.name}: scrollWidth=${metrics.scrollWidth} > innerWidth=${metrics.innerWidth}`
          );

          await page.getByTestId('tab-compare').click();
          await page.waitForSelector('[data-testid="compare-panel"]', { timeout: 10_000 });
          const cmpMetrics = await page.evaluate(() => ({
            scrollWidth: document.documentElement.scrollWidth,
            innerWidth: window.innerWidth,
          }));
          assert.ok(
            cmpMetrics.scrollWidth <= cmpMetrics.innerWidth + 1,
            `Horizontal overflow in Compare tab on ${vp.name}: scrollWidth=${cmpMetrics.scrollWidth} > innerWidth=${cmpMetrics.innerWidth}`
          );

          await page.getByTestId('tab-matrix').click();
          await page.waitForSelector('[data-testid="supply-chain-audit"]', { timeout: 10_000 });
          const scRowCount = await page.locator('[data-testid="supply-chain-row"]').count();
          assert.ok(
            scRowCount >= 1,
            `Expected >= 1 supply-chain-row in Supply-Chain Pin Audit on ${vp.name}, found ${scRowCount}`
          );
          await page.waitForSelector('[data-testid="supply-chain-search-input"]', { timeout: 5_000 });
          await page.getByTestId('supply-chain-search-input').fill('checkout');
          const scFilteredCount = await page.locator('[data-testid="supply-chain-row"]').count();
          assert.ok(
            scFilteredCount >= 1 && scFilteredCount <= scRowCount,
            `Expected supply-chain search 'checkout' to filter cleanly on ${vp.name} (got ${scFilteredCount}/${scRowCount})`
          );
          await page.getByTestId('supply-chain-clear-search').click();
          await page.waitForSelector('[data-testid="secret-checklist-section"]', { timeout: 10_000 });
          const secRowCount = await page.locator('[data-testid="secret-checklist-row"]').count();
          assert.ok(
            secRowCount >= 1,
            `Expected >= 1 secret-checklist-row in Secret Setup Checklist on ${vp.name}, found ${secRowCount}`
          );
          const scMetrics = await page.evaluate(() => ({
            scrollWidth: document.documentElement.scrollWidth,
            innerWidth: window.innerWidth,
          }));
          assert.ok(
            scMetrics.scrollWidth <= scMetrics.innerWidth + 1,
            `Horizontal overflow in Supply-Chain Audit & Secret Checklist on ${vp.name}: scrollWidth=${scMetrics.scrollWidth} > innerWidth=${scMetrics.innerWidth}`
          );
        });

        await context.close();
      }
    }

    // -----------------------------------------------------------------------
    // 7. DE/EN & Swiss Spelling & Zero Emojis
    // -----------------------------------------------------------------------
    console.log('\n--- [7/8] DE/EN Localization, Swiss Spelling & Zero Emojis ---');
    {
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await context.newPage();

      for (const route of ['/', '/compatibility/', '/docs/']) {
        await runCheck(`DE/EN, Swiss spelling (no eszett) & zero emojis on ${route}`, async () => {
          await page.goto(`${BASE_URL}${route}`, { waitUntil: 'networkidle' });
          await setLang(page, 'de');
          const deText = await page.evaluate(() => document.body.innerText || '');
          assert.ok(!ESZETT_RE.test(deText), `${route} (DE) contains forbidden sharp-s character`);
          assert.ok(!EMOJI_RE.test(deText), `${route} (DE) contains forbidden emoji`);

          await setLang(page, 'en');
          const enText = await page.evaluate(() => document.body.innerText || '');
          assert.ok(!EMOJI_RE.test(enText), `${route} (EN) contains forbidden emoji`);
          assert.notEqual(enText, deText, `${route}: DE and EN text are identical`);
        });
      }

      await context.close();
    }

    // -----------------------------------------------------------------------
    // 8. Accessibility Basics
    // -----------------------------------------------------------------------
    console.log('\n--- [8/8] Accessibility Landmarks, Focus & ARIA ---');
    {
      const context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
      const page = await context.newPage();

      for (const route of ['/', '/compatibility/', '/docs/']) {
        await runCheck(`Accessibility landmarks, single h1, lang & icon aria-labels on ${route}`, async () => {
          await page.goto(`${BASE_URL}${route}`, { waitUntil: 'networkidle' });

          const a11y = await page.evaluate(() => {
            const hasMain = document.querySelectorAll('main').length === 1;
            const hasHeader = document.querySelectorAll('header').length >= 1;
            const hasFooter = document.querySelectorAll('footer').length >= 1;
            const h1Count = document.querySelectorAll('h1').length;
            const lang = document.documentElement.getAttribute('lang') || '';

            const unlabeledIconButtons = [];
            for (const btn of document.querySelectorAll('button')) {
              const style = getComputedStyle(btn);
              if (style.display === 'none' || style.visibility === 'hidden') continue;
              const text = (btn.innerText || '').trim();
              const ariaLabel = (btn.getAttribute('aria-label') || '').trim();
              const ariaLabelledBy = (btn.getAttribute('aria-labelledby') || '').trim();
              if (!text && !ariaLabel && !ariaLabelledBy) {
                unlabeledIconButtons.push(btn.outerHTML.slice(0, 120));
              }
            }

            return { hasMain, hasHeader, hasFooter, h1Count, lang, unlabeledIconButtons };
          });

          assert.ok(a11y.hasMain, `${route}: expected single <main> landmark`);
          assert.ok(a11y.hasHeader, `${route}: missing <header> landmark`);
          assert.ok(a11y.hasFooter, `${route}: missing <footer> landmark`);
          assert.equal(a11y.h1Count, 1, `${route}: expected single <h1>, found ${a11y.h1Count}`);
          assert.ok(
            a11y.lang === 'en' || a11y.lang === 'de-CH' || a11y.lang === 'de',
            `${route}: invalid html lang='${a11y.lang}'`
          );
          assert.deepEqual(
            a11y.unlabeledIconButtons,
            [],
            `${route}: icon buttons missing aria-label: ${a11y.unlabeledIconButtons.join('; ')}`
          );
        });
      }

      await runCheck('Keyboard focusability via Tab on /', async () => {
        await page.goto(`${BASE_URL}/`, { waitUntil: 'networkidle' });
        const skipHref = await page.getByTestId('skip-to-content').getAttribute('href');
        assert.equal(skipHref, '#main-content', 'Expected skip-to-content href="#main-content"');
        const hasMainId = await page.evaluate(() => Boolean(document.getElementById('main-content')));
        assert.ok(hasMainId, 'Expected <main id="main-content"> target for skip link');
        const focusedTags = [];
        for (let i = 0; i < 6; i += 1) {
          await page.keyboard.press('Tab');
          const tag = await page.evaluate(() => document.activeElement?.tagName || '');
          if (tag && tag !== 'BODY') focusedTags.push(tag);
        }
        assert.ok(
          focusedTags.length >= 3,
          `Expected keyboard Tab to focus interactive elements, only focused: ${JSON.stringify(focusedTags)}`
        );
      });

      await context.close();
    }
  } finally {
    await browser.close();
  }

  const totalMs = Date.now() - startedAt;
  const failed = results.filter((r) => !r.ok);
  console.log(`\n=== Deep Summary: ${results.length - failed.length}/${results.length} passed in ${(totalMs / 1000).toFixed(2)}s ===`);

  if (failed.length > 0) {
    process.exit(1);
  }
}

main().catch((err) => {
  console.error('Fatal deep suite error:', err);
  process.exit(1);
});
