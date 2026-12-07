import type { Platform } from '../types';

export interface PlatformInfo {
  id: Platform;
  name: string;
  shortName: string;
  defaultFile: string;
  defaultRunner: string;
  slug: string;
  descriptionEn: string;
  descriptionDe: string;
}

export const PLATFORMS: PlatformInfo[] = [
  {
    id: 'github-actions',
    name: 'GitHub Actions',
    shortName: 'GitHub Actions',
    defaultFile: '.github/workflows/ci.yml',
    defaultRunner: 'ubuntu-latest',
    slug: 'github-actions',
    descriptionEn: 'Workflow YAML under .github/workflows/*.yml',
    descriptionDe: 'Workflow-YAML unter .github/workflows/*.yml',
  },
  {
    id: 'gitlab-ci',
    name: 'GitLab CI/CD',
    shortName: 'GitLab CI',
    defaultFile: '.gitlab-ci.yml',
    defaultRunner: 'alpine:3.21',
    slug: 'gitlab',
    descriptionEn: 'Root pipeline file .gitlab-ci.yml with stages and jobs',
    descriptionDe: 'Root-Pipeline-Datei .gitlab-ci.yml mit Stages und Jobs',
  },
  {
    id: 'forgejo-actions',
    name: 'Forgejo Actions',
    shortName: 'Forgejo Actions',
    defaultFile: '.forgejo/workflows/ci.yml',
    defaultRunner: 'docker',
    slug: 'forgejo',
    descriptionEn: 'Self-hosted workflow YAML under .forgejo/workflows/*.yml',
    descriptionDe: 'Self-hosted Workflow-YAML unter .forgejo/workflows/*.yml',
  },
  {
    id: 'gitea-actions',
    name: 'Gitea Actions',
    shortName: 'Gitea Actions',
    defaultFile: '.gitea/workflows/ci.yml',
    defaultRunner: 'ubuntu-latest',
    slug: 'gitea',
    descriptionEn: 'Self-hosted workflow YAML under .gitea/workflows/*.yml (act_runner)',
    descriptionDe: 'Self-hosted Workflow-YAML unter .gitea/workflows/*.yml (act_runner)',
  },
  {
    id: 'woodpecker-ci',
    name: 'Woodpecker CI',
    shortName: 'Woodpecker CI',
    defaultFile: '.woodpecker.yml',
    defaultRunner: 'alpine:3.21',
    slug: 'woodpecker',
    descriptionEn: 'Container-native pipeline YAML under .woodpecker.yml',
    descriptionDe: 'Container-native Pipeline-YAML unter .woodpecker.yml',
  },
  {
    id: 'drone-ci',
    name: 'Drone CI',
    shortName: 'Drone CI',
    defaultFile: '.drone.yml',
    defaultRunner: 'alpine:3.21',
    slug: 'drone',
    descriptionEn: 'Container-native pipeline YAML under .drone.yml (kind: pipeline)',
    descriptionDe: 'Container-native Pipeline-YAML unter .drone.yml (kind: pipeline)',
  },
  {
    id: 'jenkins-declarative',
    name: 'Jenkins (Declarative)',
    shortName: 'Jenkins',
    defaultFile: 'Jenkinsfile',
    defaultRunner: 'any',
    slug: 'jenkins',
    descriptionEn: 'Declarative Jenkinsfile (pipeline {}); Scripted Jenkinsfiles are statically analyzed only',
    descriptionDe: 'Declarative Jenkinsfile (pipeline {}); Scripted Jenkinsfiles werden nur statisch analysiert',
  },
  {
    id: 'azure-pipelines',
    name: 'Azure DevOps Pipelines',
    shortName: 'Azure DevOps',
    defaultFile: 'azure-pipelines.yml',
    defaultRunner: 'ubuntu-latest',
    slug: 'azure-devops',
    descriptionEn: 'Multi-stage pipeline YAML under azure-pipelines.yml (stages, jobs, tasks)',
    descriptionDe: 'Multi-Stage-Pipeline-YAML unter azure-pipelines.yml (Stages, Jobs, Tasks)',
  },
  {
    id: 'bitbucket-pipelines',
    name: 'Bitbucket Pipelines',
    shortName: 'Bitbucket',
    defaultFile: 'bitbucket-pipelines.yml',
    defaultRunner: 'node:22-alpine',
    slug: 'bitbucket',
    descriptionEn: 'Container-native pipeline YAML under bitbucket-pipelines.yml',
    descriptionDe: 'Container-native Pipeline-YAML unter bitbucket-pipelines.yml',
  },
  {
    id: 'circleci',
    name: 'CircleCI',
    shortName: 'CircleCI',
    defaultFile: '.circleci/config.yml',
    defaultRunner: 'cimg/node:22.0',
    slug: 'circleci',
    descriptionEn: 'Workflows and jobs YAML under .circleci/config.yml (version 2.1)',
    descriptionDe: 'Workflows- und Jobs-YAML unter .circleci/config.yml (Version 2.1)',
  },
  {
    id: 'tekton',
    name: 'Tekton Pipelines',
    shortName: 'Tekton',
    defaultFile: 'pipeline.yaml',
    defaultRunner: 'node:22-alpine',
    slug: 'tekton',
    descriptionEn: 'Kubernetes-native Tekton Pipeline CRD YAML (tekton.dev/v1)',
    descriptionDe: 'Kubernetes-natives Tekton-Pipeline-CRD-YAML (tekton.dev/v1)',
  },
  {
    id: 'argo-workflows',
    name: 'Argo Workflows',
    shortName: 'Argo',
    defaultFile: 'workflow.yaml',
    defaultRunner: 'node:22-alpine',
    slug: 'argo-workflows',
    descriptionEn: 'Kubernetes-native Argo Workflow DAG YAML (argoproj.io/v1alpha1)',
    descriptionDe: 'Kubernetes-natives Argo-Workflow-DAG-YAML (argoproj.io/v1alpha1)',
  },
];

export const PLATFORM_MAP: Record<Platform, PlatformInfo> = {
  'github-actions': PLATFORMS[0],
  'gitlab-ci': PLATFORMS[1],
  'forgejo-actions': PLATFORMS[2],
  'gitea-actions': PLATFORMS[3],
  'woodpecker-ci': PLATFORMS[4],
  'drone-ci': PLATFORMS[5],
  'jenkins-declarative': PLATFORMS[6],
  'azure-pipelines': PLATFORMS[7],
  'bitbucket-pipelines': PLATFORMS[8],
  circleci: PLATFORMS[9],
  tekton: PLATFORMS[10],
  'argo-workflows': PLATFORMS[11],
};

export function isPlatform(value: string | null | undefined): value is Platform {
  if (!value) return false;
  return (
    value === 'github-actions' ||
    value === 'gitlab-ci' ||
    value === 'forgejo-actions' ||
    value === 'gitea-actions' ||
    value === 'woodpecker-ci' ||
    value === 'drone-ci' ||
    value === 'jenkins-declarative' ||
    value === 'azure-pipelines' ||
    value === 'bitbucket-pipelines' ||
    value === 'circleci' ||
    value === 'tekton' ||
    value === 'argo-workflows'
  );
}

export function normalizePlatformParam(value: string | null | undefined): Platform | null {
  if (!value) return null;
  const v = value.trim().toLowerCase();
  if (v === 'github-actions' || v === 'github' || v === 'gha') return 'github-actions';
  if (v === 'gitlab-ci' || v === 'gitlab') return 'gitlab-ci';
  if (v === 'forgejo-actions' || v === 'forgejo') return 'forgejo-actions';
  if (v === 'gitea-actions' || v === 'gitea') return 'gitea-actions';
  if (v === 'woodpecker-ci' || v === 'woodpecker') return 'woodpecker-ci';
  if (v === 'drone-ci' || v === 'drone') return 'drone-ci';
  if (v === 'jenkins-declarative' || v === 'jenkins' || v === 'jenkinsfile') {
    return 'jenkins-declarative';
  }
  if (v === 'azure-pipelines' || v === 'azure-devops' || v === 'azure' || v === 'ado') {
    return 'azure-pipelines';
  }
  if (v === 'bitbucket-pipelines' || v === 'bitbucket' || v === 'bb') {
    return 'bitbucket-pipelines';
  }
  if (v === 'circleci' || v === 'circle' || v === 'circle-ci') {
    return 'circleci';
  }
  if (v === 'tekton' || v === 'tekton-pipelines' || v === 'tkn') {
    return 'tekton';
  }
  if (v === 'argo-workflows' || v === 'argo' || v === 'argoworkflows') {
    return 'argo-workflows';
  }
  return null;
}

export function getDefaultTarget(source: Platform): Platform {
  if (source === 'github-actions') return 'gitlab-ci';
  return 'github-actions';
}
