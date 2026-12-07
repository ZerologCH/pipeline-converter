import { describe, expect, it } from 'vitest';
import type { Platform } from '../types';
import { GOLDEN_SAMPLES } from '../data/samples';
import { detectSourcePlatform } from '../utils/detectPlatform';

const EMOJI_REGEX = /\p{Extended_Pictographic}/u;

const ALL_12_PLATFORMS: Platform[] = [
  'jenkins-declarative',
  'tekton',
  'argo-workflows',
  'circleci',
  'bitbucket-pipelines',
  'azure-pipelines',
  'drone-ci',
  'woodpecker-ci',
  'gitlab-ci',
  'forgejo-actions',
  'gitea-actions',
  'github-actions',
];

describe('detectSourcePlatform (100% client-side 12-platform detector)', () => {
  it('accurately detects all 12 golden samples without filename hints', () => {
    for (const platform of ALL_12_PLATFORMS) {
      const sample = GOLDEN_SAMPLES[platform];
      const result = detectSourcePlatform(sample.yaml);
      expect(result.detected, `Expected detection for ${platform}`).toBe(true);
      expect(result.platform, `Mismatch for ${platform}`).toBe(platform);
      expect(result.confidence).toBe('high');
      expect(result.reason_en.length).toBeGreaterThan(5);
      expect(result.reason_de.length).toBeGreaterThan(5);
    }
  });

  it('detects all 12 golden samples even when a mismatched default filename is present', () => {
    for (const platform of ALL_12_PLATFORMS) {
      const sample = GOLDEN_SAMPLES[platform];
      const mismatchedFilename =
        platform === 'github-actions' ? '.gitlab-ci.yml' : '.github/workflows/ci.yml';
      const result = detectSourcePlatform(sample.yaml, mismatchedFilename);
      expect(result.detected, `Expected detection for ${platform} with mismatched filename`).toBe(
        true
      );
      expect(result.platform, `Filename overrode content detection for ${platform}`).toBe(platform);
    }
  });

  it('uses filename tie-breaker cleanly for generic Actions YAML under .forgejo/ and .gitea/', () => {
    const genericActionsYaml = `name: Generic CI
on:
  push:
    branches: [main]
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - run: echo "hello"
`;
    expect(detectSourcePlatform(genericActionsYaml, '.forgejo/workflows/ci.yml').platform).toBe(
      'forgejo-actions'
    );
    expect(detectSourcePlatform(genericActionsYaml, '.gitea/workflows/ci.yml').platform).toBe(
      'gitea-actions'
    );
    expect(detectSourcePlatform(genericActionsYaml, '.github/workflows/ci.yml').platform).toBe(
      'github-actions'
    );
  });

  it('detects Scripted Jenkinsfile node {} syntax as jenkins-declarative for static analysis', () => {
    const scripted = `node('linux') {
  stage('Build') {
    sh 'make test'
  }
}`;
    const res = detectSourcePlatform(scripted);
    expect(res.detected).toBe(true);
    expect(res.platform).toBe('jenkins-declarative');
    expect(res.confidence).toBe('high');
  });

  it('returns detected=false with confidence=none for empty or plain non-pipeline text', () => {
    for (const input of ['', '   \n\t  ', '# only comments\n// another comment', 'hello world']) {
      const res = detectSourcePlatform(input, '.github/workflows/ci.yml');
      expect(res.detected).toBe(false);
      expect(res.platform).toBeNull();
      expect(res.confidence).toBe('none');
      expect(res.reason_en).toBe('');
      expect(res.reason_de).toBe('');
    }
  });

  it('contains ZERO sharp s (\\u00df) and ZERO emojis across all detection reason strings', () => {
    for (const platform of ALL_12_PLATFORMS) {
      const sample = GOLDEN_SAMPLES[platform];
      const res = detectSourcePlatform(sample.yaml, sample.filename);
      expect(res.reason_de, `Found sharp s in DE reason: "${res.reason_de}"`).not.toContain(
        '\u00df'
      );
      expect(EMOJI_REGEX.test(res.reason_en), `Found emoji in EN reason: "${res.reason_en}"`).toBe(
        false
      );
      expect(EMOJI_REGEX.test(res.reason_de), `Found emoji in DE reason: "${res.reason_de}"`).toBe(
        false
      );
    }
  });
});
