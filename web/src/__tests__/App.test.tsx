import { beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { App } from '../App';
import type { ConvertRequest, ConvertResponse } from '../types';

function makeMockResponse(overrides: Partial<ConvertResponse> = {}): ConvertResponse {
  return {
    ok: true,
    error: null,
    ir_schema_version: 'pipeline-ir/v1',
    engine_version: '0.7.0',
    source_platform: 'github-actions',
    target_platform: 'gitlab-ci',
    target_filename: '.gitlab-ci.yml',
    readiness: 'review_required',
    output_yaml: 'stages:\n  - test\n\ntest:\n  stage: test\n  script:\n    - npm test\n',
    sanitized_source_yaml: 'name: CI\non: [push]\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - run: npm test\n',
    summary: {
      jobs_total: 2,
      steps_total: 5,
      secrets_referenced: 2,
      secret_literals_redacted: 0,
      exact_count: 3,
      equivalent_count: 1,
      partial_count: 1,
      unsupported_count: 0,
      blocked_count: 0,
    },
    diagnostics: [
      {
        code: 'SEC_ENV_APPROVAL',
        severity: 'warning',
        status: 'partial',
        feature: 'approval_gate',
        source_line: 42,
        source_path: 'jobs.deploy.environment',
        message_en: 'Production approval gate mapped to when: manual; configure protected environment in GitLab.',
        message_de: 'Produktions-Freigabe-Gate wurde auf when: manual abgebildet; geschütztes Environment in GitLab konfigurieren.',
        manual_step_en: 'Configure required approvers under GitLab Settings > CI/CD > Protected Environments.',
        manual_step_de: 'Pflicht-Reviewer in GitLab unter Einstellungen > CI/CD > Geschützte Environments hinterlegen.',
      },
      {
        code: 'MAP_CACHE_OK',
        severity: 'info',
        status: 'exact',
        feature: 'cache',
        source_line: 20,
        source_path: 'jobs.test.steps[1]',
        message_en: 'Cache step mapped directly.',
        message_de: 'Cache-Schritt wurde direkt abgebildet.',
        manual_step_en: '',
        manual_step_de: '',
      },
    ],
    feature_matrix: [
      {
        feature: 'jobs_and_steps',
        status: 'exact',
        detail_en: '2 jobs and 5 steps converted.',
        detail_de: '2 Jobs und 5 Schritte konvertiert.',
      },
      {
        feature: 'approval_gate',
        status: 'partial',
        detail_en: 'Manual verification required.',
        detail_de: 'Manuelle Prüfung erforderlich.',
      },
    ],
    supply_chain_refs: [
      {
        kind: 'action',
        reference: 'actions/checkout@v4',
        pin_status: 'version_tagged',
        risk: 'medium',
        location: 'jobs.test.steps[0]',
        recommendation_en: 'Pin to a full 40-character commit SHA.',
        recommendation_de: 'Auf einen vollständigen 40-stelligen Commit-SHA pinnen.',
      },
      {
        kind: 'container_image',
        reference: 'postgres:16-alpine',
        pin_status: 'version_tagged',
        risk: 'medium',
        location: 'jobs.test.services.postgres',
        recommendation_en: 'Pin to an immutable @sha256 digest.',
        recommendation_de: 'Auf einen unveränderlichen @sha256-Digest pinnen.',
      },
    ],
    dag_preview: {
      total_waves: 2,
      total_edges: 1,
      critical_path_len: 2,
      has_cycle: false,
      waves: [
        {
          wave_index: 0,
          jobs: [
            {
              id: 'test',
              name: 'Unit Tests',
              stage: 'test',
              depends_on: [],
              steps_count: 3,
              has_approval_gate: false,
              environment: null,
              has_matrix: true,
              secrets_count: 0,
              services_count: 1,
            },
          ],
        },
        {
          wave_index: 1,
          jobs: [
            {
              id: 'deploy',
              name: 'Deploy Production',
              stage: 'deploy',
              depends_on: ['test'],
              steps_count: 2,
              has_approval_gate: true,
              environment: 'production',
              has_matrix: false,
              secrets_count: 2,
              services_count: 0,
            },
          ],
        },
      ],
    },
    report_markdown_en: '# Migration Report\n\n- Readiness: review_required\n',
    report_markdown_de: '# Migrationsbericht\n\n- Status: review_required\n',
    rollback_guide_en: '1. Keep .github/workflows/ci.yml until green on main.',
    rollback_guide_de: '1. Behalten Sie .github/workflows/ci.yml bis main grün ist.',
    manifest: {
      schema_version: '1.0',
      source_platform: 'github-actions',
      target_platform: 'gitlab-ci',
      target_filename: '.gitlab-ci.yml',
      readiness: 'review_required',
      secrets_referenced: 2,
      secret_literals_redacted: 0,
      local_only: true,
    },
    ...overrides,
  };
}

describe('ZeroLog Pipeline Converter UI', () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.classList.remove('dark');
    window.history.replaceState({}, '', '/');
  });

  it('renders the official self-hosted ZeroLog crystal logo in Header and Footer with zero custom icon.svg', () => {
    const { container } = render(<App />);
    const headerImg = container.querySelector('header a[href="/"] img') as HTMLImageElement | null;
    expect(headerImg).not.toBeNull();
    expect(headerImg?.getAttribute('src')).toBe('/assets/zerolog-klein.webp');
    expect(headerImg?.getAttribute('width')).toBe('32');
    expect(headerImg?.getAttribute('height')).toBe('32');
    expect(headerImg?.getAttribute('alt')).toBe('');
    expect(headerImg?.getAttribute('draggable')).toBe('false');

    const footerImg = container.querySelector('footer img') as HTMLImageElement | null;
    expect(footerImg).not.toBeNull();
    expect(footerImg?.getAttribute('src')).toBe('/assets/zerolog-klein.webp');
    expect(footerImg?.getAttribute('width')).toBe('24');
    expect(footerImg?.getAttribute('height')).toBe('24');
    expect(footerImg?.getAttribute('alt')).toBe('');
    expect(footerImg?.getAttribute('draggable')).toBe('false');

    const allImgs = Array.from(container.querySelectorAll('img'));
    for (const img of allImgs) {
      const src = img.getAttribute('src') || '';
      expect(src).not.toContain('icon.svg');
      expect(src.startsWith('http')).toBe(false);
    }
  });

  it('toggles DE/EN language and updates documentElement.lang + localStorage', () => {
    render(<App />);
    expect(document.documentElement.lang).toBe('en');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('CI/CD Pipeline Converter');

    fireEvent.click(screen.getByTestId('lang-toggle'));
    expect(document.documentElement.lang).toBe('de-CH');
    expect(localStorage.getItem('zl-pipeline-lang')).toBe('de');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('CI/CD-Pipeline-Konverter');
  });

  it('toggles light/dark theme class on documentElement and persists to localStorage', () => {
    render(<App />);
    expect(document.documentElement.classList.contains('dark')).toBe(false);

    fireEvent.click(screen.getByTestId('theme-toggle'));
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    expect(localStorage.getItem('zl-pipeline-theme')).toBe('dark');

    fireEvent.click(screen.getByTestId('theme-toggle'));
    expect(document.documentElement.classList.contains('dark')).toBe(false);
    expect(localStorage.getItem('zl-pipeline-theme')).toBe('light');
  });

  it('renders all 12 active platforms in source and target selectors', () => {
    render(<App />);
    const sourceSelect = screen.getByTestId('source-platform') as HTMLSelectElement;
    const targetSelect = screen.getByTestId('target-platform') as HTMLSelectElement;
    expect(sourceSelect.options).toHaveLength(12);
    expect(targetSelect.options).toHaveLength(12);
    const values = Array.from(sourceSelect.options).map((o) => o.value);
    expect(values).toEqual([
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
    ]);
  });

  it('reads ?from=...&to=... query parameters for SEO deep links and swaps platforms cleanly', () => {
    window.history.replaceState({}, '', '/?from=gitlab-ci&to=woodpecker-ci');
    render(<App />);

    const sourceSelect = screen.getByTestId('source-platform') as HTMLSelectElement;
    const targetSelect = screen.getByTestId('target-platform') as HTMLSelectElement;
    expect(sourceSelect.value).toBe('gitlab-ci');
    expect(targetSelect.value).toBe('woodpecker-ci');

    fireEvent.click(screen.getByTestId('swap-platforms'));
    expect(sourceSelect.value).toBe('woodpecker-ci');
    expect(targetSelect.value).toBe('gitlab-ci');
  });

  it('supports Gitea Actions and Drone CI deep link aliases and loads golden samples', () => {
    window.history.replaceState({}, '', '/?from=gitea&to=drone');
    render(<App />);

    const sourceSelect = screen.getByTestId('source-platform') as HTMLSelectElement;
    const targetSelect = screen.getByTestId('target-platform') as HTMLSelectElement;
    expect(sourceSelect.value).toBe('gitea-actions');
    expect(targetSelect.value).toBe('drone-ci');

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    const input = screen.getByTestId('pipeline-input') as HTMLTextAreaElement;
    expect(input.value).toContain('Gitea Actions CI');
    expect(input.value).toContain('ubuntu-latest');

    fireEvent.click(screen.getByTestId('swap-platforms'));
    expect(sourceSelect.value).toBe('drone-ci');
    expect(targetSelect.value).toBe('gitea-actions');

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    expect(input.value).toContain('kind: pipeline');
    expect(input.value).toContain('type: docker');
    expect(input.value).toContain('from_secret: deploy_token');
  });

  it('supports Jenkins Declarative deep link aliases and loads Declarative Jenkinsfile sample', () => {
    window.history.replaceState({}, '', '/?from=jenkins&to=github-actions');
    render(<App />);

    const sourceSelect = screen.getByTestId('source-platform') as HTMLSelectElement;
    const targetSelect = screen.getByTestId('target-platform') as HTMLSelectElement;
    expect(sourceSelect.value).toBe('jenkins-declarative');
    expect(targetSelect.value).toBe('github-actions');

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    const input = screen.getByTestId('pipeline-input') as HTMLTextAreaElement;
    expect(input.value).toContain('pipeline {');
    expect(input.value).toContain("credentials('NPM_TOKEN')");
  });

  it('supports Azure DevOps and Bitbucket deep link aliases, loads golden samples, and maps default_image for Bitbucket target', async () => {
    window.history.replaceState({}, '', '/?from=azure&to=bitbucket');
    const mockConvert = vi.fn(async (_req: ConvertRequest) =>
      makeMockResponse({
        source_platform: 'azure-pipelines',
        target_platform: 'bitbucket-pipelines',
        target_filename: 'bitbucket-pipelines.yml',
      })
    );
    render(<App converterFn={mockConvert} />);

    const sourceSelect = screen.getByTestId('source-platform') as HTMLSelectElement;
    const targetSelect = screen.getByTestId('target-platform') as HTMLSelectElement;
    expect(sourceSelect.value).toBe('azure-pipelines');
    expect(targetSelect.value).toBe('bitbucket-pipelines');

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    const input = screen.getByTestId('pipeline-input') as HTMLTextAreaElement;
    expect(input.value).toContain('vmImage:');
    expect(input.value).toContain('Cache@2');
    expect(input.value).toContain('PublishPipelineArtifact@1');
    expect(input.value).toContain('$(DEPLOY_TOKEN)');

    // Verify default_image override applies cleanly when targeting bitbucket-pipelines
    fireEvent.click(screen.getByTestId('advanced-toggle'));
    fireEvent.change(screen.getByTestId('opt-default-runner'), {
      target: { value: 'node:22-alpine' },
    });
    fireEvent.click(screen.getByTestId('convert-btn'));

    await waitFor(() => {
      expect(mockConvert).toHaveBeenCalledTimes(1);
    });
    expect(mockConvert.mock.calls[0][0].options.default_image).toBe('node:22-alpine');
    expect(mockConvert.mock.calls[0][0].options.default_runner).toBeUndefined();

    // Swap to Bitbucket -> Azure DevOps and load Bitbucket golden sample
    fireEvent.click(screen.getByTestId('swap-platforms'));
    expect(sourceSelect.value).toBe('bitbucket-pipelines');
    expect(targetSelect.value).toBe('azure-pipelines');

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    expect(input.value).toContain('pipelines:');
    expect(input.value).toContain('definitions:');
    expect(input.value).toContain('deployment: production');
    expect(input.value).toContain('trigger: manual');
    expect(input.value).toContain('$DEPLOY_TOKEN');
  });

  it('supports CircleCI, Tekton, and Argo Workflows deep link aliases, loads golden samples, and maps default_image for container targets', async () => {
    window.history.replaceState({}, '', '/?from=circleci&to=argo');
    const mockConvert = vi.fn(async (_req: ConvertRequest) =>
      makeMockResponse({
        source_platform: 'circleci',
        target_platform: 'argo-workflows',
        target_filename: 'workflow.yaml',
      })
    );
    render(<App converterFn={mockConvert} />);

    const sourceSelect = screen.getByTestId('source-platform') as HTMLSelectElement;
    const targetSelect = screen.getByTestId('target-platform') as HTMLSelectElement;
    expect(sourceSelect.value).toBe('circleci');
    expect(targetSelect.value).toBe('argo-workflows');

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    const input = screen.getByTestId('pipeline-input') as HTMLTextAreaElement;
    expect(input.value).toContain('version: 2.1');
    expect(input.value).toContain('type: approval');
    expect(input.value).toContain('$DEPLOY_TOKEN');

    fireEvent.click(screen.getByTestId('advanced-toggle'));
    fireEvent.change(screen.getByTestId('opt-default-runner'), {
      target: { value: 'node:22-alpine' },
    });
    fireEvent.click(screen.getByTestId('convert-btn'));

    await waitFor(() => {
      expect(mockConvert).toHaveBeenCalledTimes(1);
    });
    expect(mockConvert.mock.calls[0][0].options.default_image).toBe('node:22-alpine');
    expect(mockConvert.mock.calls[0][0].options.default_runner).toBeUndefined();

    // Swap to Argo Workflows -> CircleCI and load Argo golden sample
    fireEvent.click(screen.getByTestId('swap-platforms'));
    expect(sourceSelect.value).toBe('argo-workflows');
    expect(targetSelect.value).toBe('circleci');

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    expect(input.value).toContain('apiVersion: argoproj.io/v1alpha1');
    expect(input.value).toContain('kind: Workflow');
    expect(input.value).toContain('suspend: {}');

    // Switch source to Tekton and load Tekton golden sample
    fireEvent.change(sourceSelect, { target: { value: 'tekton' } });
    fireEvent.click(screen.getByTestId('load-sample-btn'));
    expect(input.value).toContain('apiVersion: tekton.dev/v1');
    expect(input.value).toContain('kind: Pipeline');
    expect(input.value).toContain('runAfter:');
  });

  it('loads golden sample, expands advanced settings, runs conversion, and renders all 6 result tabs including Execution DAG', async () => {
    const mockConvert = vi.fn(async (_req: ConvertRequest) => makeMockResponse());
    render(<App converterFn={mockConvert} />);

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    const input = screen.getByTestId('pipeline-input') as HTMLTextAreaElement;
    expect(input.value).toContain('CI Build and Release');

    fireEvent.click(screen.getByTestId('advanced-toggle'));
    expect(screen.getByTestId('opt-strict-pins')).toBeChecked();
    expect(screen.getByTestId('opt-annotate-yaml')).toBeChecked();

    fireEvent.click(screen.getByTestId('convert-btn'));

    await waitFor(() => {
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    expect(mockConvert).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId('readiness-banner')).toHaveAttribute('data-readiness', 'review_required');
    expect(screen.getByTestId('output-yaml')).toHaveTextContent('stages:');

    // Switch to Redacted Side-by-Side Compare tab
    fireEvent.click(screen.getByTestId('tab-compare'));
    const comparePanel = screen.getByTestId('compare-panel');
    expect(comparePanel).toBeInTheDocument();
    expect(screen.getByTestId('compare-source-pane')).toHaveTextContent('actions/checkout@v4');
    expect(screen.getByTestId('compare-target-pane')).toHaveTextContent('stages:');

    // Switch to Execution DAG tab and verify wave cards, dependency chips, and badges
    fireEvent.click(screen.getByTestId('tab-dag'));
    const dagPanel = screen.getByTestId('dag-preview-panel');
    expect(dagPanel).toBeInTheDocument();
    expect(screen.getAllByTestId('dag-job-node')).toHaveLength(2);
    expect(dagPanel).toHaveTextContent('Wave 1');
    expect(dagPanel).toHaveTextContent('Wave 2');
    expect(dagPanel).toHaveTextContent('Unit Tests');
    expect(dagPanel).toHaveTextContent('Deploy Production');
    expect(dagPanel).toHaveTextContent('after: test');
    expect(dagPanel).toHaveTextContent('Approval Gate');
    expect(dagPanel).toHaveTextContent('Matrix');
    expect(dagPanel).toHaveTextContent('production');
    expect(dagPanel).toHaveTextContent('1 services');
    expect(dagPanel).toHaveTextContent('2 secret refs');

    // Switch to Diagnostics & Security tab and test filtering
    fireEvent.click(screen.getByTestId('tab-diagnostics'));
    expect(screen.getByText('SEC_ENV_APPROVAL')).toBeInTheDocument();
    expect(screen.getByText('MAP_CACHE_OK')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('diag-filter-partial'));
    expect(screen.getByText('SEC_ENV_APPROVAL')).toBeInTheDocument();
    expect(screen.queryByText('MAP_CACHE_OK')).not.toBeInTheDocument();

    // Switch to Feature Matrix tab and verify Supply-Chain Pin Audit section
    fireEvent.click(screen.getByTestId('tab-matrix'));
    expect(screen.getByText('jobs_and_steps')).toBeInTheDocument();
    const auditSection = screen.getByTestId('supply-chain-audit');
    expect(auditSection).toBeInTheDocument();
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(2);
    expect(auditSection).toHaveTextContent('actions/checkout@v4');
    expect(auditSection).toHaveTextContent('postgres:16-alpine');

    // Switch to Report (.md) tab
    fireEvent.click(screen.getByTestId('tab-report-md'));
    expect(screen.getByText(/Migration Report/)).toBeInTheDocument();

    // Switch to Report (.json) tab and confirm dag_preview + supply_chain_refs are serialized
    fireEvent.click(screen.getByTestId('tab-report-json'));
    expect(screen.getByTestId('download-bundle-btn')).toBeInTheDocument();
    expect(screen.getByRole('tabpanel')).toHaveTextContent('"dag_preview"');
    expect(screen.getByRole('tabpanel')).toHaveTextContent('"supply_chain_refs"');
    expect(screen.getByRole('tabpanel')).toHaveTextContent('"critical_path_len": 2');
  });

  it('auto-detects pasted Tekton, Argo Workflows, and CircleCI YAML locally and switches source platform without losing input', () => {
    window.history.replaceState({}, '', '/?from=github-actions&to=tekton');
    render(<App />);

    const sourceSelect = screen.getByTestId('source-platform') as HTMLSelectElement;
    const targetSelect = screen.getByTestId('target-platform') as HTMLSelectElement;
    const input = screen.getByTestId('pipeline-input') as HTMLTextAreaElement;

    expect(sourceSelect.value).toBe('github-actions');
    expect(targetSelect.value).toBe('tekton');
    expect(screen.queryByTestId('platform-detect-banner')).not.toBeInTheDocument();

    const tektonYaml = `apiVersion: tekton.dev/v1
kind: Pipeline
metadata:
  name: custom-tekton
spec:
  tasks:
    - name: test
      taskSpec:
        steps:
          - name: run
            image: alpine:3.21
            script: echo ok
`;
    fireEvent.change(input, { target: { value: tektonYaml } });

    const banner = screen.getByTestId('platform-detect-banner');
    expect(banner).toBeInTheDocument();
    expect(banner).toHaveTextContent('Tekton Pipelines');

    fireEvent.click(screen.getByTestId('apply-detected-platform-btn'));

    expect(sourceSelect.value).toBe('tekton');
    // Target automatically swapped away from tekton so source !== target
    expect(targetSelect.value).toBe('github-actions');
    // Pasted YAML preserved intact
    expect(input.value).toBe(tektonYaml);
    // Banner dismissed once source matches detected platform
    expect(screen.queryByTestId('platform-detect-banner')).not.toBeInTheDocument();

    // Now paste CircleCI YAML -> banner suggests CircleCI
    const circleYaml = `version: 2.1
jobs:
  build:
    docker:
      - image: cimg/node:22.0
    steps:
      - checkout
      - run: npm test
workflows:
  ci:
    jobs:
      - build
`;
    fireEvent.change(input, { target: { value: circleYaml } });
    expect(screen.getByTestId('platform-detect-banner')).toHaveTextContent('CircleCI');
    fireEvent.click(screen.getByTestId('apply-detected-platform-btn'));
    expect(sourceSelect.value).toBe('circleci');
    expect(input.value).toBe(circleYaml);

    // Now paste Argo Workflows YAML -> banner suggests Argo Workflows
    const argoYaml = `apiVersion: argoproj.io/v1alpha1
kind: Workflow
metadata:
  generateName: ci-
spec:
  entrypoint: main
  templates:
    - name: main
      container:
        image: alpine:3.21
        command: [sh, -c]
        args: ["echo ok"]
`;
    fireEvent.change(input, { target: { value: argoYaml } });
    expect(screen.getByTestId('platform-detect-banner')).toHaveTextContent('Argo Workflows');
    fireEvent.click(screen.getByTestId('apply-detected-platform-btn'));
    expect(sourceSelect.value).toBe('argo-workflows');
    expect(input.value).toBe(argoYaml);
  });

  it('renders Blocked readiness banner when secret literals are redacted', async () => {
    const blockedResponse = makeMockResponse({
      readiness: 'blocked',
      summary: {
        jobs_total: 1,
        steps_total: 2,
        secrets_referenced: 0,
        secret_literals_redacted: 2,
        exact_count: 1,
        equivalent_count: 0,
        partial_count: 0,
        unsupported_count: 0,
        blocked_count: 1,
      },
    });
    const mockConvert = vi.fn(async () => blockedResponse);
    render(<App converterFn={mockConvert} />);

    fireEvent.click(screen.getByTestId('load-secret-sample-btn'));
    fireEvent.click(screen.getByTestId('convert-btn'));

    await waitFor(() => {
      expect(screen.getByTestId('readiness-banner')).toHaveAttribute('data-readiness', 'blocked');
    });
  });

  it('renders Secret Setup & Rotation Checklist with target CLI commands and export buttons in Matrix tab', async () => {
    const respWithSecrets = makeMockResponse({
      secret_checklist: {
        total_secrets: 2,
        rotation_required_count: 1,
        items: [
          {
            name: 'DEPLOY_TOKEN',
            used_in_jobs: ['deploy'],
            was_redacted_literal: false,
            target_cli_command: 'glab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected',
            setup_hint_en: "Create masked & protected CI/CD variable 'DEPLOY_TOKEN'.",
            setup_hint_de: "Legen Sie die maskierte & geschützte CI/CD-Variable 'DEPLOY_TOKEN' an.",
          },
          {
            name: 'LEAKED_API_KEY',
            used_in_jobs: ['build'],
            was_redacted_literal: true,
            target_cli_command: 'glab variable set LEAKED_API_KEY "${LEAKED_API_KEY}" --masked --protected',
            setup_hint_en: "ROTATE IMMEDIATELY. Create masked variable 'LEAKED_API_KEY'.",
            setup_hint_de: "SOFORT ROTIEREN. Legen Sie die Variable 'LEAKED_API_KEY' an.",
          },
        ],
        env_example: 'DEPLOY_TOKEN=<SET_SECRET_VALUE_LOCALLY>\nLEAKED_API_KEY=<SET_SECRET_VALUE_LOCALLY>\n',
        setup_script: '#!/usr/bin/env bash\nglab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected\n',
      },
    });
    const mockConvert = vi.fn(async () => respWithSecrets);
    render(<App converterFn={mockConvert} />);

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    fireEvent.click(screen.getByTestId('convert-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('tab-matrix'));
    const section = screen.getByTestId('secret-checklist-section');
    expect(section).toBeInTheDocument();
    expect(screen.getAllByTestId('secret-checklist-row')).toHaveLength(2);
    expect(section).toHaveTextContent('DEPLOY_TOKEN');
    expect(section).toHaveTextContent('LEAKED_API_KEY');
    expect(section).toHaveTextContent('Rotate immediately');
    expect(section).toHaveTextContent('glab variable set DEPLOY_TOKEN');
    expect(screen.getByTestId('copy-env-example-btn')).toBeInTheDocument();
    expect(screen.getByTestId('download-env-example-btn')).toBeInTheDocument();
    expect(screen.getByTestId('download-secret-script-btn')).toBeInTheDocument();

    // Switch to DE-CH and ensure Swiss spelling (zero eszett)
    fireEvent.click(screen.getByTestId('lang-toggle'));
    expect(section).toHaveTextContent('Sofort rotieren');
    expect(section.textContent || '').not.toContain('ß');
  });

  it('filters diagnostics interactively via search input and exports zero-secret PR Migration Checklist in EN and DE-CH', async () => {
    const resp = makeMockResponse({
      readiness: 'blocked',
      diagnostics: [
        {
          code: 'PL-SEC-APPROVAL-GATE',
          severity: 'blocker',
          status: 'blocked',
          feature: 'approval_gate',
          message_en: 'Production environment requires manual reviewers.',
          message_de: 'Produktionsumgebung erfordert manuelle Freigabe.',
          manual_step_en: 'Configure protected environment reviewers in GitLab.',
          manual_step_de: 'Geschützte Umgebung mit Prüfern in GitLab einrichten.',
          source_path: 'jobs.deploy.environment',
          source_line: 42,
        },
        {
          code: 'PL-CACHE-KEY-PARTIAL',
          severity: 'warning',
          status: 'partial',
          feature: 'cache',
          message_en: 'Cache restore_keys simplified.',
          message_de: 'Cache restore_keys vereinfacht.',
          manual_step_en: 'Verify fallback cache keys.',
          manual_step_de: 'Fallback-Cache-Schlüssel prüfen.',
          source_path: 'jobs.test.steps[2]',
          source_line: 19,
        },
      ],
      secret_checklist: {
        total_secrets: 1,
        rotation_required_count: 1,
        items: [
          {
            name: 'DEPLOY_TOKEN',
            used_in_jobs: ['deploy'],
            was_redacted_literal: true,
            target_cli_command: 'glab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected',
            setup_hint_en: 'Rotate immediately and configure in GitLab.',
            setup_hint_de: 'Sofort rotieren und in GitLab anlegen.',
          },
        ],
        env_example: 'DEPLOY_TOKEN=<SET_SECRET_VALUE_LOCALLY>\n',
        setup_script: '#!/usr/bin/env bash\nglab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected\n',
      },
    });
    const mockConvert = vi.fn(async () => resp);
    render(<App converterFn={mockConvert} />);

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    fireEvent.click(screen.getByTestId('convert-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    // Diagnostics instant search + aria-pressed check
    fireEvent.click(screen.getByTestId('tab-diagnostics'));
    expect(screen.getByTestId('diag-filter-all')).toHaveAttribute('aria-pressed', 'true');
    const searchInput = screen.getByTestId('diag-search-input');
    fireEvent.change(searchInput, { target: { value: 'APPROVAL-GATE' } });
    expect(screen.getByRole('tabpanel')).toHaveTextContent('PL-SEC-APPROVAL-GATE');
    expect(screen.getByRole('tabpanel')).not.toHaveTextContent('PL-CACHE-KEY-PARTIAL');

    fireEvent.click(screen.getByTestId('diag-search-clear'));
    expect(screen.getByRole('tabpanel')).toHaveTextContent('PL-CACHE-KEY-PARTIAL');

    // Report (.md) tab PR checklist & copy controls
    fireEvent.click(screen.getByTestId('tab-report-md'));
    expect(screen.getByTestId('copy-md-btn')).toBeInTheDocument();
    expect(screen.getByTestId('copy-pr-checklist-btn')).toBeInTheDocument();
    expect(screen.getByTestId('download-pr-checklist-btn')).toBeInTheDocument();
    expect(screen.getByTestId('download-md-btn')).toBeInTheDocument();

    // Direct check of buildPrChecklistMarkdown in EN & DE-CH (zero eszett, zero emojis, rotation flagged)
    const { buildPrChecklistMarkdown } = await import('../utils/download');
    const mdEn = buildPrChecklistMarkdown(resp, 'en');
    expect(mdEn).toContain('## Pipeline Migration Checklist');
    expect(mdEn).toContain('[BLOCKER] `PL-SEC-APPROVAL-GATE`');
    expect(mdEn).toContain('`DEPLOY_TOKEN` **[ROTATE IMMEDIATELY]**');

    const mdDe = buildPrChecklistMarkdown(resp, 'de');
    expect(mdDe).toContain('## Pipeline-Migrations-Checkliste');
    expect(mdDe).toContain('`DEPLOY_TOKEN` **[SOFORT ROTIEREN]**');
    expect(mdDe).not.toContain('ß');
  });

  it('supports Ctrl+Enter conversion, WCAG skip-to-content, URL direction sync, WAI-ARIA tablist roving focus, Supply-Chain pin filter pills, and Copy .json', async () => {
    window.history.replaceState({}, '', '/');
    const mockConvert = vi.fn(async () => makeMockResponse());
    render(<App converterFn={mockConvert} />);

    // Skip-to-content link targets #main-content
    const skipLink = screen.getByTestId('skip-to-content');
    expect(skipLink).toHaveAttribute('href', '#main-content');
    expect(document.getElementById('main-content')).not.toBeNull();

    // Direction change syncs safe ?from/&to URL params without sensitive input
    fireEvent.change(screen.getByTestId('target-platform'), {
      target: { value: 'woodpecker-ci' },
    });
    expect(window.location.search).toContain('from=github-actions');
    expect(window.location.search).toContain('to=woodpecker-ci');

    // Load sample and trigger conversion via Ctrl+Enter inside editor
    fireEvent.click(screen.getByTestId('load-sample-btn'));
    const editor = screen.getByTestId('pipeline-input');
    fireEvent.keyDown(editor, { key: 'Enter', ctrlKey: true });

    await waitFor(() => {
      expect(mockConvert).toHaveBeenCalledTimes(1);
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    // Readiness banner announces politely via aria-live
    const readinessBanner = screen.getByTestId('readiness-banner');
    expect(readinessBanner).toHaveAttribute('aria-live', 'polite');
    expect(readinessBanner).toHaveAttribute('role', 'status');

    // WAI-ARIA APG tablist roving focus: ArrowRight, End, Home, aria-controls
    const tabYaml = screen.getByTestId('tab-yaml');
    const tabCompare = screen.getByTestId('tab-compare');
    const tabJson = screen.getByTestId('tab-report-json');
    expect(tabYaml).toHaveAttribute('tabindex', '0');
    expect(tabYaml).toHaveAttribute('aria-controls', 'panel-yaml');
    expect(tabCompare).toHaveAttribute('tabindex', '-1');

    tabYaml.focus();
    fireEvent.keyDown(tabYaml, { key: 'ArrowRight' });
    expect(tabCompare).toHaveAttribute('aria-selected', 'true');
    expect(tabCompare).toHaveAttribute('tabindex', '0');
    expect(tabYaml).toHaveAttribute('tabindex', '-1');
    expect(document.activeElement).toBe(tabCompare);

    fireEvent.keyDown(tabCompare, { key: 'End' });
    expect(tabJson).toHaveAttribute('aria-selected', 'true');
    expect(document.activeElement).toBe(tabJson);
    expect(screen.getByTestId('copy-json-btn')).toBeInTheDocument();

    fireEvent.keyDown(tabJson, { key: 'Home' });
    expect(tabYaml).toHaveAttribute('aria-selected', 'true');
    expect(document.activeElement).toBe(tabYaml);

    // Interactive Supply-Chain Pin-Status filter pills
    fireEvent.click(screen.getByTestId('tab-matrix'));
    expect(screen.getByTestId('pin-filter-all')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(2);

    fireEvent.click(screen.getByTestId('pin-filter-version_tagged'));
    expect(screen.getByTestId('pin-filter-version_tagged')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(2);

    fireEvent.click(screen.getByTestId('pin-filter-sha_pinned'));
    expect(screen.queryAllByTestId('supply-chain-row')).toHaveLength(0);
    expect(screen.getByTestId('supply-chain-audit')).toHaveTextContent(
      'No external references match the selected pin status, kind, or search filter.'
    );

    fireEvent.click(screen.getByTestId('pin-filter-all'));
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(2);
  });

  it('exports deterministic Mermaid Execution DAG, OWASP-safe Supply-Chain CSV, and Copy Setup Script button in EN and DE-CH', async () => {
    const resp = makeMockResponse({
      dag_preview: {
        total_waves: 2,
        total_edges: 1,
        critical_path_len: 2,
        has_cycle: false,
        waves: [
          {
            wave_index: 0,
            jobs: [
              {
                id: 'unit-test',
                name: 'Unit Tests',
                stage: 'test',
                depends_on: [],
                steps_count: 3,
                has_approval_gate: false,
                has_matrix: true,
                environment: null,
                services_count: 0,
                secrets_count: 1,
              },
            ],
          },
          {
            wave_index: 1,
            jobs: [
              {
                id: 'deploy-prod',
                name: 'Deploy Production',
                stage: 'deploy',
                depends_on: ['unit-test'],
                steps_count: 2,
                has_approval_gate: true,
                has_matrix: false,
                environment: 'production',
                services_count: 0,
                secrets_count: 1,
              },
            ],
          },
        ],
      },
      supply_chain_refs: [
        {
          kind: 'github_action',
          reference: 'actions/checkout@v4',
          pin_status: 'version_tagged',
          risk: 'medium',
          location: 'jobs.unit-test.steps[0]',
          recommendation_en: 'Pin to a full 40-char commit SHA.',
          recommendation_de: 'Auf vollstaendigen 40-Zeichen-Commit-SHA pinnen.',
        },
        {
          kind: 'container_image',
          reference: '=cmd|"/C calc"!A0',
          pin_status: 'unpinned_floating',
          risk: 'high',
          location: 'jobs.deploy-prod.container',
          recommendation_en: 'Pin container image by digest, avoid floating tags.',
          recommendation_de: 'Container-Image per Digest pinnen, keine fliessenden Tags verwenden.',
        },
      ],
      secret_checklist: {
        total_secrets: 1,
        rotation_required_count: 0,
        items: [
          {
            name: 'DEPLOY_TOKEN',
            used_in_jobs: ['deploy-prod'],
            was_redacted_literal: false,
            target_cli_command: 'glab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected',
            setup_hint_en: 'Configure as masked protected variable.',
            setup_hint_de: 'Als maskierte, geschuetzte Variable konfigurieren.',
          },
        ],
        env_example: 'DEPLOY_TOKEN=<SET_SECRET_VALUE_LOCALLY>\n',
        setup_script: '#!/usr/bin/env bash\nglab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected\n',
      },
    });

    const { buildDagMermaid, buildSupplyChainCsv } = await import('../utils/download');

    // Deterministic Mermaid DAG output
    const mermaid = buildDagMermaid(resp);
    expect(mermaid).toContain('flowchart LR');
    expect(mermaid).toContain('subgraph wave_1["Wave 1"]');
    expect(mermaid).toContain('subgraph wave_2["Wave 2"]');
    expect(mermaid).toContain('unit_test["Unit Tests (3 steps, Matrix)"]');
    expect(mermaid).toContain('deploy_prod["Deploy Production (2 steps, Approval Gate, env:production)"]');
    expect(mermaid).toContain('unit_test --> deploy_prod');
    expect(mermaid).not.toContain('DEPLOY_TOKEN');

    // RFC-4180 + OWASP CSV formula-injection neutralization
    const csvEn = buildSupplyChainCsv(resp.supply_chain_refs ?? [], 'en');
    expect(csvEn).toContain('kind,reference,pin_status,risk,location,recommendation');
    expect(csvEn).toContain('actions/checkout@v4');
    expect(csvEn).toContain('"\'=cmd|""/C calc""!A0"');

    const csvDe = buildSupplyChainCsv(resp.supply_chain_refs ?? [], 'de');
    expect(csvDe).toContain('fliessenden Tags');
    expect(csvDe).not.toContain('ß');

    // UI button presence in EN and DE-CH (zero sharp-s)
    const mockConvert = vi.fn(async () => resp);
    render(<App converterFn={mockConvert} />);

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    fireEvent.click(screen.getByTestId('convert-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('tab-dag'));
    expect(screen.getByTestId('copy-dag-mermaid-btn')).toBeInTheDocument();
    expect(screen.getByTestId('download-dag-mermaid-btn')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('tab-matrix'));
    expect(screen.getByTestId('download-supply-chain-csv-btn')).toBeInTheDocument();
    expect(screen.getByTestId('copy-secret-script-btn')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('lang-toggle'));
    expect(screen.getByTestId('download-supply-chain-csv-btn')).toHaveTextContent('CSV exportieren');
    expect(screen.getByTestId('copy-secret-script-btn')).toHaveTextContent('Setup-Skript kopieren');
    expect(screen.getByTestId('result-card').textContent || '').not.toContain('ß');
  });

  it('supports #tab= URL hash deep-linking, Compare pane redacted copy buttons, and per-secret CLI copy buttons in EN and DE-CH', async () => {
    window.history.replaceState({}, '', '/#tab=compare');
    const resp = makeMockResponse({
      sanitized_source_yaml: 'name: CI\nenv:\n  TOKEN: <REDACTED_SECRET_LITERAL>\n',
      secret_checklist: {
        total_secrets: 1,
        rotation_required_count: 1,
        items: [
          {
            name: 'DEPLOY_TOKEN',
            used_in_jobs: ['deploy'],
            was_redacted_literal: true,
            target_cli_command: 'glab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected',
            setup_hint_en: 'Rotate immediately.',
            setup_hint_de: 'Sofort rotieren.',
          },
        ],
        env_example: 'DEPLOY_TOKEN=<SET_SECRET_VALUE_LOCALLY>\n',
        setup_script: '#!/usr/bin/env bash\nglab variable set DEPLOY_TOKEN "${DEPLOY_TOKEN}" --masked --protected\n',
      },
    });
    const mockConvert = vi.fn(async () => resp);
    render(<App converterFn={mockConvert} />);

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    fireEvent.click(screen.getByTestId('convert-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    // Initial #tab=compare activates Compare tab directly
    expect(screen.getByTestId('tab-compare')).toHaveAttribute('aria-selected', 'true');
    expect(screen.getByTestId('compare-panel')).toBeInTheDocument();
    expect(screen.getByTestId('copy-compare-source-btn')).toHaveTextContent('Copy redacted');
    expect(screen.getByTestId('copy-compare-target-btn')).toHaveTextContent('Copy');

    // Switching tabs updates #tab= hash cleanly without sensitive content
    fireEvent.click(screen.getByTestId('tab-matrix'));
    expect(window.location.hash).toBe('#tab=matrix');
    const cliCopyBtns = screen.getAllByTestId('copy-secret-cli-btn');
    expect(cliCopyBtns).toHaveLength(1);
    expect(cliCopyBtns[0]).toHaveTextContent('Copy CLI');
    expect(cliCopyBtns[0]).toHaveAttribute('aria-label', 'Copy CLI: DEPLOY_TOKEN');

    // Switch to DE-CH and verify Swiss spelling (zero sharp-s)
    fireEvent.click(screen.getByTestId('lang-toggle'));
    expect(cliCopyBtns[0]).toHaveTextContent('CLI kopieren');
    fireEvent.click(screen.getByTestId('tab-compare'));
    expect(window.location.hash).toBe('#tab=compare');
    expect(screen.getByTestId('copy-compare-source-btn')).toHaveTextContent('Redigiert kopieren');
    expect(screen.getByTestId('result-card').textContent || '').not.toContain('ß');

    // Reset hash for subsequent tests
    window.history.replaceState({}, '', '/');
  });

  it('v0.13.0: builds zero-secret OASIS SARIF 2.1.0 report and switches JSON/SARIF preview in EN and DE-CH', async () => {
    const { buildSarifReport } = await import('../utils/download');
    const resp = makeMockResponse({
      readiness: 'blocked',
      summary: {
        jobs_total: 2,
        steps_total: 5,
        secrets_referenced: 1,
        secret_literals_redacted: 1,
        exact_count: 1,
        equivalent_count: 1,
        partial_count: 1,
        unsupported_count: 0,
        blocked_count: 1,
      },
      diagnostics: [
        {
          code: 'PL-SEC-SECRET-LITERAL',
          severity: 'blocker',
          status: 'blocked',
          feature: 'secrets',
          source_line: 14,
          source_path: 'jobs.deploy.env.GH_TOKEN',
          message_en: 'Hardcoded secret literal redacted.',
          message_de: 'Hartcodiertes Secret-Literal redigiert.',
          manual_step_en: 'Rotate credential and store as platform secret.',
          manual_step_de: 'Zugangsdaten rotieren und als Plattform-Secret speichern.',
        },
        {
          code: 'PL-ACTION-UNPINNED',
          severity: 'warning',
          status: 'partial',
          feature: 'supply_chain',
          source_line: null,
          source_path: 'jobs.test.steps[0]',
          message_en: 'Mutable tag detected.',
          message_de: 'Mutables Tag erkannt.',
          manual_step_en: 'Pin to full 40-char commit SHA.',
          manual_step_de: 'Auf vollstaendige 40-Zeichen-SHA pinnen.',
        },
      ],
      supply_chain_refs: [
        {
          kind: 'action',
          reference: 'actions/checkout@main',
          pin_status: 'unpinned_floating',
          risk: 'high',
          location: 'jobs.test.steps[0]',
          recommendation_en: 'Pin to immutable 40-character SHA.',
          recommendation_de: 'Auf unveränderliche 40-Zeichen-SHA pinnen.',
        },
        {
          kind: 'image',
          reference: 'node:22-alpine',
          pin_status: 'version_tagged',
          risk: 'medium',
          location: 'jobs.test.container',
          recommendation_en: 'Pin with @sha256 digest.',
          recommendation_de: 'Mit @sha256-Digest pinnen.',
        },
        {
          kind: 'action',
          reference: 'actions/setup-node@39370e3970a6d050c480ffad7ff0ed4d3fdee5af',
          pin_status: 'sha_pinned',
          risk: 'low',
          location: 'jobs.test.steps[1]',
          recommendation_en: 'Already SHA-pinned.',
          recommendation_de: 'Bereits SHA-gepinnt.',
        },
      ],
    });

    const sarifEnRaw = buildSarifReport(resp, 'en');
    const sarifEn = JSON.parse(sarifEnRaw);
    expect(sarifEn.version).toBe('2.1.0');
    expect(sarifEn.$schema).toBe('https://json.schemastore.org/sarif-2.1.0.json');
    expect(sarifEn.runs).toHaveLength(1);
    const runEn = sarifEn.runs[0];
    expect(runEn.tool.driver.name).toBe('ZeroLog Pipeline Converter');
    expect(runEn.properties.local_only).toBe(true);
    expect(runEn.properties.secret_literals_redacted).toBe(1);

    // 2 diagnostics + 2 non-SHA supply-chain refs (sha_pinned excluded) = 4 SARIF results
    expect(runEn.results).toHaveLength(4);
    expect(runEn.tool.driver.rules.map((r: { id: string }) => r.id)).toEqual([
      'PL-SEC-SECRET-LITERAL',
      'PL-ACTION-UNPINNED',
      'PL-SC-UNPINNED-FLOATING',
      'PL-SC-VERSION-TAGGED',
    ]);
    expect(runEn.results[0].level).toBe('error');
    expect(runEn.results[0].locations[0].physicalLocation.artifactLocation.uri).toBe(
      '.github/workflows/pipeline.yml'
    );
    expect(runEn.results[0].locations[0].physicalLocation.region).toEqual({ startLine: 14 });
    expect(runEn.results[1].level).toBe('warning');
    expect(runEn.results[1].locations[0].physicalLocation.region).toBeUndefined();
    expect(runEn.results[2].ruleId).toBe('PL-SC-UNPINNED-FLOATING');
    expect(runEn.results[2].level).toBe('error');
    expect(runEn.results[3].ruleId).toBe('PL-SC-VERSION-TAGGED');
    expect(runEn.results[3].level).toBe('warning');

    // DE-CH SARIF contains zero sharp-s and zero emojis
    const sarifDeRaw = buildSarifReport(resp, 'de');
    expect(sarifDeRaw).not.toContain('ß');
    expect(sarifDeRaw).toContain('Hartcodiertes Secret-Literal redigiert.');
    expect(sarifDeRaw).toContain('unveränderliche SHA-Digests');

    // UI verification in Report (.json) tab
    const mockConvert = vi.fn(async () => resp);
    render(<App converterFn={mockConvert} />);
    fireEvent.click(screen.getByTestId('load-sample-btn'));
    fireEvent.click(screen.getByTestId('convert-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('tab-report-json'));
    expect(screen.getByTestId('view-json-report-btn')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('view-sarif-btn')).toHaveAttribute('aria-pressed', 'false');
    expect(screen.getByTestId('copy-sarif-btn')).toHaveTextContent('Copy SARIF');
    expect(screen.getByTestId('download-sarif-btn')).toHaveTextContent('Download .sarif.json');
    expect(screen.getByTestId('report-json-preview').textContent).toContain('"ir_schema_version"');

    fireEvent.click(screen.getByTestId('view-sarif-btn'));
    expect(screen.getByTestId('view-sarif-btn')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByTestId('report-json-preview').textContent).toContain('"version": "2.1.0"');
    expect(screen.getByTestId('report-json-preview').textContent).toContain('PL-SC-UNPINNED-FLOATING');

    // Switch to DE-CH and verify Swiss spelling (zero sharp-s)
    fireEvent.click(screen.getByTestId('lang-toggle'));
    expect(screen.getByTestId('view-json-report-btn')).toHaveTextContent('Migrationsbericht (.json)');
    expect(screen.getByTestId('copy-sarif-btn')).toHaveTextContent('SARIF kopieren');
    expect(screen.getByTestId('download-sarif-btn')).toHaveTextContent('.sarif.json laden');
    expect(screen.getByTestId('result-card').textContent || '').not.toContain('ß');

    window.history.replaceState({}, '', '/');
  });

  it('v0.14.0: filters Supply-Chain Audit by kind pills and instant search query in EN and DE-CH without sharp-s', async () => {
    const resp = makeMockResponse({
      supply_chain_refs: [
        {
          kind: 'github_action',
          reference: 'actions/checkout@v4',
          pin_status: 'version_tagged',
          risk: 'medium',
          location: 'jobs.test.steps[0]',
          recommendation_en: 'Pin action to a full 40-char commit SHA.',
          recommendation_de: 'Action auf vollstaendige 40-Zeichen-SHA pinnen.',
        },
        {
          kind: 'container_image',
          reference: 'postgres:16-alpine',
          pin_status: 'version_tagged',
          risk: 'medium',
          location: 'jobs.test.services.db',
          recommendation_en: 'Pin container image by @sha256 digest.',
          recommendation_de: 'Container-Image per @sha256-Digest pinnen.',
        },
        {
          kind: 'container_image',
          reference: 'node:latest',
          pin_status: 'unpinned_floating',
          risk: 'high',
          location: 'jobs.build.container',
          recommendation_en: 'Avoid floating :latest tag.',
          recommendation_de: 'Fliessendes :latest-Tag vermeiden.',
        },
      ],
    });

    const mockConvert = vi.fn(async () => resp);
    render(<App converterFn={mockConvert} />);

    fireEvent.click(screen.getByTestId('load-sample-btn'));
    fireEvent.click(screen.getByTestId('convert-btn'));
    await waitFor(() => {
      expect(screen.getByTestId('result-card')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByTestId('tab-matrix'));
    expect(screen.getByTestId('supply-chain-kind-filters')).toBeInTheDocument();
    expect(screen.getByTestId('supply-chain-kind-filter-all')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(3);

    // Filter by kind: container_image -> 2 rows
    fireEvent.click(screen.getByTestId('supply-chain-kind-filter-container_image'));
    expect(screen.getByTestId('supply-chain-kind-filter-container_image')).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(2);
    expect(screen.getByTestId('supply-chain-audit')).not.toHaveTextContent('actions/checkout@v4');

    // Combine with instant search query -> 1 row (postgres:16-alpine)
    const scSearch = screen.getByTestId('supply-chain-search-input');
    fireEvent.change(scSearch, { target: { value: 'postgres' } });
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(1);
    expect(screen.getByTestId('supply-chain-audit')).toHaveTextContent('postgres:16-alpine');
    expect(screen.getByTestId('supply-chain-audit')).not.toHaveTextContent('node:latest');

    // Clear search and reset kind filter -> 3 rows
    fireEvent.click(screen.getByTestId('supply-chain-clear-search'));
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(2);
    fireEvent.click(screen.getByTestId('supply-chain-kind-filter-all'));
    expect(screen.getAllByTestId('supply-chain-row')).toHaveLength(3);

    // Switch to DE-CH and verify Swiss spelling (zero sharp-s)
    fireEvent.click(screen.getByTestId('lang-toggle'));
    expect(screen.getByTestId('supply-chain-kind-filter-all')).toHaveTextContent('Alle Typen: 3');
    expect(screen.getByTestId('supply-chain-search-input')).toHaveAttribute(
      'placeholder',
      'Nach Referenz, Typ oder Ort suchen...'
    );
    expect(screen.getByTestId('supply-chain-audit').textContent || '').not.toContain('ß');
  });
});
