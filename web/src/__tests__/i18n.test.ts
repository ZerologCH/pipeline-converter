import { describe, expect, it } from 'vitest';
import { TRANSLATIONS } from '../i18n/translations';
import { PLATFORMS as APP_PLATFORMS } from '../data/platforms';
import { GOLDEN_SAMPLES, SECRET_GUARD_SAMPLE } from '../data/samples';
import {
  buildDirectionFeatures,
  DIRECTIONS,
  PLATFORMS,
  ROADMAP_PLATFORMS,
} from '../../seo/seo-data.mjs';

// Matches Unicode emoji pictographs / symbol emoji ranges
const EMOJI_REGEX = /\p{Extended_Pictographic}/u;

function flattenStrings(value: unknown): string[] {
  if (typeof value === 'string') return [value];
  if (Array.isArray(value)) return value.flatMap(flattenStrings);
  if (value && typeof value === 'object') {
    return Object.values(value as Record<string, unknown>).flatMap(flattenStrings);
  }
  return [];
}

describe('i18n & copy quality gates', () => {
  it('enforces exact key parity between EN and DE translations', () => {
    expect(Object.keys(TRANSLATIONS.de).sort()).toEqual(Object.keys(TRANSLATIONS.en).sort());
    expect(Object.keys(TRANSLATIONS.de.statusLabels).sort()).toEqual(
      Object.keys(TRANSLATIONS.en.statusLabels).sort()
    );
    expect(Object.keys(TRANSLATIONS.de.severityLabels).sort()).toEqual(
      Object.keys(TRANSLATIONS.en.severityLabels).sort()
    );
  });

  it('contains ZERO sharp s (ß) in all German UI translations (Swiss spelling ss)', () => {
    const deStrings = flattenStrings(TRANSLATIONS.de);
    for (const s of deStrings) {
      expect(s, `Found ß in DE string: "${s}"`).not.toContain('ß');
    }
  });

  it('contains ZERO emojis in all EN and DE UI translations', () => {
    for (const s of [...flattenStrings(TRANSLATIONS.en), ...flattenStrings(TRANSLATIONS.de)]) {
      expect(EMOJI_REGEX.test(s), `Found emoji in UI copy: "${s}"`).toBe(false);
    }
  });

  it('contains ZERO sharp s (ß) and ZERO emojis in all SEO metadata and direction pages', () => {
    const allSeoStrings = [
      ...flattenStrings(PLATFORMS),
      ...flattenStrings(ROADMAP_PLATFORMS),
      ...DIRECTIONS.flatMap((d) => flattenStrings(buildDirectionFeatures(d.from, d.to))),
    ];
    for (const s of allSeoStrings) {
      expect(s, `Found ß in SEO copy: "${s}"`).not.toContain('ß');
      expect(EMOJI_REGEX.test(s), `Found emoji in SEO copy: "${s}"`).toBe(false);
    }
  });

  it('contains ZERO sharp s (\\u00df) and ZERO emojis in all platform metadata and golden samples', () => {
    const appStrings = [
      ...flattenStrings(APP_PLATFORMS),
      ...flattenStrings(GOLDEN_SAMPLES),
    ];
    for (const s of appStrings) {
      expect(s, `Found sharp s in app metadata/sample: "${s}"`).not.toContain('\u00df');
      expect(EMOJI_REGEX.test(s), `Found emoji in app metadata/sample: "${s}"`).toBe(false);
    }
  });

  it('confirms all 12/12 Masterplan platforms are live with zero remaining roadmap platforms', () => {
    expect(ROADMAP_PLATFORMS).toHaveLength(0);
  });

  it('covers all 12 active platforms (including circleci, tekton, and argo-workflows) and all 132 directional combinations', () => {
    expect(PLATFORMS).toHaveLength(12);
    expect(APP_PLATFORMS).toHaveLength(12);
    for (const requiredId of [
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
    ]) {
      expect(PLATFORMS.some((p) => p.id === requiredId)).toBe(true);
      expect(APP_PLATFORMS.some((p) => p.id === requiredId)).toBe(true);
    }
    expect(DIRECTIONS).toHaveLength(132);
    const uniquePairs = new Set(DIRECTIONS.map((d) => `${d.from}->${d.to}`));
    expect(uniquePairs.size).toBe(132);
    const uniqueSlugs = new Set(DIRECTIONS.map((d) => d.slug));
    expect(uniqueSlugs.size).toBe(132);
    for (const d of DIRECTIONS) {
      expect(d.from).not.toBe(d.to);
    }
    // Verify all 72 legacy slugs remain 100% intact verbatim
    const legacy72Slugs = [
      'github-actions-to-gitlab',
      'gitlab-to-github-actions',
      'github-actions-to-forgejo',
      'forgejo-to-github-actions',
      'github-actions-to-woodpecker',
      'woodpecker-to-github-actions',
      'gitlab-to-forgejo',
      'forgejo-to-gitlab',
      'gitlab-to-woodpecker',
      'woodpecker-to-gitlab',
      'forgejo-to-woodpecker',
      'woodpecker-to-forgejo',
      'github-actions-to-jenkins',
      'jenkins-to-github-actions',
      'gitlab-to-jenkins',
      'jenkins-to-gitlab',
      'forgejo-to-jenkins',
      'jenkins-to-forgejo',
      'woodpecker-to-jenkins',
      'jenkins-to-woodpecker',
      'github-actions-to-gitea',
      'gitea-to-github-actions',
      'gitlab-to-gitea',
      'gitea-to-gitlab',
      'forgejo-to-gitea',
      'gitea-to-forgejo',
      'woodpecker-to-gitea',
      'gitea-to-woodpecker',
      'jenkins-to-gitea',
      'gitea-to-jenkins',
      'github-actions-to-drone',
      'drone-to-github-actions',
      'gitlab-to-drone',
      'drone-to-gitlab',
      'forgejo-to-drone',
      'drone-to-forgejo',
      'gitea-to-drone',
      'drone-to-gitea',
      'woodpecker-to-drone',
      'drone-to-woodpecker',
      'jenkins-to-drone',
      'drone-to-jenkins',
      'github-actions-to-azure-devops',
      'azure-devops-to-github-actions',
      'gitlab-to-azure-devops',
      'azure-devops-to-gitlab',
      'forgejo-to-azure-devops',
      'azure-devops-to-forgejo',
      'gitea-to-azure-devops',
      'azure-devops-to-gitea',
      'woodpecker-to-azure-devops',
      'azure-devops-to-woodpecker',
      'drone-to-azure-devops',
      'azure-devops-to-drone',
      'jenkins-to-azure-devops',
      'azure-devops-to-jenkins',
      'github-actions-to-bitbucket',
      'bitbucket-to-github-actions',
      'gitlab-to-bitbucket',
      'bitbucket-to-gitlab',
      'forgejo-to-bitbucket',
      'bitbucket-to-forgejo',
      'gitea-to-bitbucket',
      'bitbucket-to-gitea',
      'woodpecker-to-bitbucket',
      'bitbucket-to-woodpecker',
      'drone-to-bitbucket',
      'bitbucket-to-drone',
      'jenkins-to-bitbucket',
      'bitbucket-to-jenkins',
      'azure-devops-to-bitbucket',
      'bitbucket-to-azure-devops',
    ];
    for (const legacySlug of legacy72Slugs) {
      expect(uniqueSlugs.has(legacySlug), `Missing legacy direction slug: ${legacySlug}`).toBe(true);
    }
    // Verify key Phase 3b CircleCI, Tekton, and Argo Workflows slugs
    for (const phase3bSlug of [
      'github-actions-to-circleci',
      'circleci-to-github-actions',
      'github-actions-to-tekton',
      'tekton-to-github-actions',
      'github-actions-to-argo-workflows',
      'argo-workflows-to-github-actions',
      'circleci-to-tekton',
      'tekton-to-circleci',
      'circleci-to-argo-workflows',
      'argo-workflows-to-circleci',
      'tekton-to-argo-workflows',
      'argo-workflows-to-tekton',
    ]) {
      expect(uniqueSlugs.has(phase3bSlug), `Missing Phase 3b direction slug: ${phase3bSlug}`).toBe(true);
    }
  });

  it('provides non-empty golden sample fixtures for all 12 active platforms plus secret guard fixture', () => {
    expect(Object.keys(GOLDEN_SAMPLES)).toHaveLength(12);
    for (const p of PLATFORMS) {
      const fixture = GOLDEN_SAMPLES[p.id as keyof typeof GOLDEN_SAMPLES];
      expect(fixture).toBeDefined();
      expect(fixture.yaml.length).toBeGreaterThan(100);
    }
    expect(GOLDEN_SAMPLES['gitea-actions'].yaml).toContain('runs-on: ubuntu-latest');
    expect(GOLDEN_SAMPLES['drone-ci'].yaml).toContain('kind: pipeline');
    expect(GOLDEN_SAMPLES['drone-ci'].yaml).toContain('from_secret:');
    expect(GOLDEN_SAMPLES['jenkins-declarative'].yaml).toContain('pipeline {');
    expect(GOLDEN_SAMPLES['azure-pipelines'].yaml).toContain('vmImage:');
    expect(GOLDEN_SAMPLES['azure-pipelines'].yaml).toContain('Cache@2');
    expect(GOLDEN_SAMPLES['azure-pipelines'].yaml).toContain('PublishPipelineArtifact@1');
    expect(GOLDEN_SAMPLES['azure-pipelines'].yaml).toContain('$(DEPLOY_TOKEN)');
    expect(GOLDEN_SAMPLES['bitbucket-pipelines'].yaml).toContain('pipelines:');
    expect(GOLDEN_SAMPLES['bitbucket-pipelines'].yaml).toContain('definitions:');
    expect(GOLDEN_SAMPLES['bitbucket-pipelines'].yaml).toContain('deployment: production');
    expect(GOLDEN_SAMPLES['bitbucket-pipelines'].yaml).toContain('$DEPLOY_TOKEN');
    expect(GOLDEN_SAMPLES['circleci'].yaml).toContain('version: 2.1');
    expect(GOLDEN_SAMPLES['circleci'].yaml).toContain('type: approval');
    expect(GOLDEN_SAMPLES['circleci'].yaml).toContain('POSTGRES_HOST_AUTH_METHOD: trust');
    expect(GOLDEN_SAMPLES['circleci'].yaml).toContain('$DEPLOY_TOKEN');
    expect(GOLDEN_SAMPLES['tekton'].yaml).toContain('apiVersion: tekton.dev/v1');
    expect(GOLDEN_SAMPLES['tekton'].yaml).toContain('kind: Pipeline');
    expect(GOLDEN_SAMPLES['tekton'].yaml).toContain('runAfter:');
    expect(GOLDEN_SAMPLES['tekton'].yaml).toContain('secretKeyRef:');
    expect(GOLDEN_SAMPLES['argo-workflows'].yaml).toContain('apiVersion: argoproj.io/v1alpha1');
    expect(GOLDEN_SAMPLES['argo-workflows'].yaml).toContain('kind: Workflow');
    expect(GOLDEN_SAMPLES['argo-workflows'].yaml).toContain('suspend: {}');
    expect(GOLDEN_SAMPLES['argo-workflows'].yaml).toContain('secretKeyRef:');
    expect(SECRET_GUARD_SAMPLE.yaml).toContain('ghp_SYNTHETICDUMMYTOKEN');
  });
});
