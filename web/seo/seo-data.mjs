export const SITE_ORIGIN = 'https://pipeline-converter.zerolog.ch';
export const SERVICE_NAME = 'zerolog-pipeline-converter';
export const VERSION = '0.14.0';
export const ENGINE_VERSION = '0.9.0';
export const IR_SCHEMA_VERSION = 'pipeline-ir/v1';

export const PLATFORMS = [
  {
    id: 'github-actions',
    slug: 'github-actions',
    name: 'GitHub Actions',
    file: '.github/workflows/ci.yml',
    runnerModelEn: 'VM labels (ubuntu-24.04) or job container',
    runnerModelDe: 'VM-Labels (ubuntu-24.04) oder Job-Container',
    secretsModelEn: '${{ secrets.NAME }} scoped to repo or environment',
    secretsModelDe: '${{ secrets.NAME }} auf Repo- oder Environment-Ebene',
    approvalModelEn: 'Protected environments with required reviewers',
    approvalModelDe: 'Geschützte Environments mit Pflicht-Reviewern',
    linter: 'actionlint',
  },
  {
    id: 'gitlab-ci',
    slug: 'gitlab',
    name: 'GitLab CI/CD',
    file: '.gitlab-ci.yml',
    runnerModelEn: 'Docker container image per job or default',
    runnerModelDe: 'Docker-Container-Image pro Job oder global',
    secretsModelEn: 'Masked CI/CD variables ($VAR_NAME)',
    secretsModelDe: 'Maskierte CI/CD-Variablen ($VAR_NAME)',
    approvalModelEn: 'when: manual with protected environment rules',
    approvalModelDe: 'when: manual mit geschützten Environment-Regeln',
    linter: 'GitLab CI JSON Schema / glab ci lint',
  },
  {
    id: 'forgejo-actions',
    slug: 'forgejo',
    name: 'Forgejo Actions',
    file: '.forgejo/workflows/ci.yml',
    runnerModelEn: 'Self-hosted Forgejo runner labels (docker / lxc)',
    runnerModelDe: 'Self-hosted Forgejo-Runner-Labels (docker / lxc)',
    secretsModelEn: '${{ secrets.NAME }} via Forgejo repo/org secrets',
    secretsModelDe: '${{ secrets.NAME }} über Forgejo-Repo-/Org-Secrets',
    approvalModelEn: 'Manual review via branch protection (no native env gate parity)',
    approvalModelDe: 'Manuelle Freigabe über Branch-Schutz (keine volle Env-Gate-Parität)',
    linter: 'actionlint / forgejo-runner validate',
  },
  {
    id: 'gitea-actions',
    slug: 'gitea',
    name: 'Gitea Actions',
    file: '.gitea/workflows/ci.yml',
    runnerModelEn: 'Self-hosted act_runner labels (ubuntu-latest / docker)',
    runnerModelDe: 'Self-hosted act_runner-Labels (ubuntu-latest / docker)',
    secretsModelEn: '${{ secrets.NAME }} via Gitea repo/org secrets',
    secretsModelDe: '${{ secrets.NAME }} über Gitea-Repo-/Org-Secrets',
    approvalModelEn: 'Manual review via branch protection (no native env gate parity)',
    approvalModelDe: 'Manuelle Freigabe über Branch-Schutz (keine volle Env-Gate-Parität)',
    linter: 'actionlint',
  },
  {
    id: 'woodpecker-ci',
    slug: 'woodpecker',
    name: 'Woodpecker CI',
    file: '.woodpecker.yml',
    runnerModelEn: 'Explicit container image required on every step',
    runnerModelDe: 'Explizites Container-Image pro Step erforderlich',
    secretsModelEn: 'from_secret / step-level secrets allowlist',
    secretsModelDe: 'from_secret / Step-spezifische Secret-Allowlist',
    approvalModelEn: 'Repository manual approval for external PRs (no per-stage gate)',
    approvalModelDe: 'Manuelle Repo-Freigabe für externe PRs (kein Stage-Gate)',
    linter: 'woodpecker-cli lint',
  },
  {
    id: 'drone-ci',
    slug: 'drone',
    name: 'Drone CI',
    file: '.drone.yml',
    runnerModelEn: 'Explicit container image per step in kind: pipeline (type: docker)',
    runnerModelDe: 'Explizites Container-Image pro Step in kind: pipeline (type: docker)',
    secretsModelEn: 'from_secret: NAME in step environment/settings (repo/org secrets)',
    secretsModelDe: 'from_secret: NAME in Step-environment/settings (Repo-/Org-Secrets)',
    approvalModelEn: 'Promotion events (promote / rollback); no native per-stage reviewer gate',
    approvalModelDe: 'Promotion-Events (promote / rollback); kein natives Stage-Reviewer-Gate',
    linter: 'Drone CI 1.x static schema & DAG validator',
  },
  {
    id: 'jenkins-declarative',
    slug: 'jenkins',
    name: 'Jenkins (Declarative)',
    file: 'Jenkinsfile',
    runnerModelEn: 'Agent labels (any / linux), Docker image, or Kubernetes pod template',
    runnerModelDe: 'Agent-Labels (any / linux), Docker-Image oder Kubernetes-Pod-Template',
    secretsModelEn: "credentials('NAME') and withCredentials([string(...)]) via Jenkins Credentials",
    secretsModelDe: "credentials('NAME') und withCredentials([string(...)]) über Jenkins Credentials",
    approvalModelEn: 'Declarative input { message ... } stage approval gate (Scripted pipelines analyzed statically only)',
    approvalModelDe: 'Deklaratives input { message ... }-Freigabe-Gate pro Stage (Scripted Pipelines werden nur statisch analysiert)',
    linter: 'Jenkins Declarative static validator',
  },
  {
    id: 'azure-pipelines',
    slug: 'azure-devops',
    name: 'Azure DevOps Pipelines',
    file: 'azure-pipelines.yml',
    runnerModelEn: 'Microsoft-hosted VM images (pool.vmImage: ubuntu-latest) or self-hosted pools & container jobs',
    runnerModelDe: 'Microsoft-hosted VM-Images (pool.vmImage: ubuntu-latest) oder Self-hosted-Pools & Container-Jobs',
    secretsModelEn: '$(SECRET_NAME) mapped via env: from Azure Library variable groups or pipeline secret variables',
    secretsModelDe: '$(SECRET_NAME) über env: aus Azure-Library-Variablengruppen oder Pipeline-Secret-Variablen',
    approvalModelEn: 'Deployment jobs (deployment: + environment:) with Azure DevOps Environment Approvals & Checks',
    approvalModelDe: 'Deployment-Jobs (deployment: + environment:) mit Azure-DevOps-Environment-Freigaben & Checks',
    linter: 'Azure DevOps Pipelines static schema & DAG validator',
  },
  {
    id: 'bitbucket-pipelines',
    slug: 'bitbucket',
    name: 'Bitbucket Pipelines',
    file: 'bitbucket-pipelines.yml',
    runnerModelEn: 'Docker container image at top-level or per step (plus definitions.services sidecars)',
    runnerModelDe: 'Docker-Container-Image global oder pro Step (plus definitions.services-Sidecars)',
    secretsModelEn: 'Secured repository/deployment variables ($SECRET_NAME) and step-level oidc: true',
    secretsModelDe: 'Gesicherte Repository-/Deployment-Variablen ($SECRET_NAME) sowie Step-Level oidc: true',
    approvalModelEn: 'Deployment environments (deployment: production) combined with trigger: manual and deployment permissions',
    approvalModelDe: 'Deployment-Environments (deployment: production) kombiniert mit trigger: manual und Deployment-Berechtigungen',
    linter: 'Bitbucket Pipelines static schema & DAG validator',
  },
  {
    id: 'circleci',
    slug: 'circleci',
    name: 'CircleCI',
    file: '.circleci/config.yml',
    runnerModelEn: 'Docker images (cimg/*) with sidecar containers, machine VM, or macOS/Windows executors',
    runnerModelDe: 'Docker-Images (cimg/*) mit Sidecar-Containern, Machine-VM- oder macOS-/Windows-Executors',
    secretsModelEn: 'Project environment variables and org context: ($VAR_NAME) with RBAC restrictions',
    secretsModelDe: 'Projekt-Umgebungsvariablen und Org-context: ($VAR_NAME) mit RBAC-Beschränkungen',
    approvalModelEn: 'Workflow hold jobs (type: approval) paired with restricted context: security groups',
    approvalModelDe: 'Workflow-Hold-Jobs (type: approval) kombiniert mit geschützten context:-Sicherheitsgruppen',
    linter: 'CircleCI 2.1 static schema & DAG validator / circleci config validate',
  },
  {
    id: 'tekton',
    slug: 'tekton',
    name: 'Tekton Pipelines',
    file: 'pipeline.yaml',
    runnerModelEn: 'Kubernetes Pod steps with explicit container image per taskSpec step and shared workspaces',
    runnerModelDe: 'Kubernetes-Pod-Steps mit explizitem Container-Image pro taskSpec-Step und gemeinsamen Workspaces',
    secretsModelEn: 'Kubernetes Secrets mounted via env[].valueFrom.secretKeyRef or workspace bindings',
    secretsModelDe: 'Kubernetes-Secrets über env[].valueFrom.secretKeyRef oder Workspace-Bindings',
    approvalModelEn: 'CustomRun / ApprovalTask or external Tekton Triggers gate (no native Pipeline YAML approval)',
    approvalModelDe: 'CustomRun / ApprovalTask oder externes Tekton-Triggers-Gate (kein natives Pipeline-YAML-Approval)',
    linter: 'Tekton Pipelines static schema & DAG validator',
  },
  {
    id: 'argo-workflows',
    slug: 'argo-workflows',
    name: 'Argo Workflows',
    file: 'workflow.yaml',
    runnerModelEn: 'Kubernetes container/script templates with explicit container image per DAG task',
    runnerModelDe: 'Kubernetes-Container-/Script-Templates mit explizitem Container-Image pro DAG-Task',
    secretsModelEn: 'Kubernetes Secrets via env[].valueFrom.secretKeyRef and ServiceAccount RBAC',
    secretsModelDe: 'Kubernetes-Secrets über env[].valueFrom.secretKeyRef und ServiceAccount-RBAC',
    approvalModelEn: 'Native suspend: {} approval template paused until resumed via Argo Server / CLI with RBAC',
    approvalModelDe: 'Natives suspend: {}-Freigabe-Template bis zur Fortsetzung über Argo Server / CLI mit RBAC',
    linter: 'Argo Workflows static schema & DAG validator / argo lint',
  },
];

export const PLATFORM_BY_ID = Object.fromEntries(PLATFORMS.map((p) => [p.id, p]));

export const DIRECTIONS = [
  // Existing 20 slugs preserved verbatim
  { slug: 'github-actions-to-gitlab', from: 'github-actions', to: 'gitlab-ci' },
  { slug: 'gitlab-to-github-actions', from: 'gitlab-ci', to: 'github-actions' },
  { slug: 'github-actions-to-forgejo', from: 'github-actions', to: 'forgejo-actions' },
  { slug: 'forgejo-to-github-actions', from: 'forgejo-actions', to: 'github-actions' },
  { slug: 'github-actions-to-woodpecker', from: 'github-actions', to: 'woodpecker-ci' },
  { slug: 'woodpecker-to-github-actions', from: 'woodpecker-ci', to: 'github-actions' },
  { slug: 'gitlab-to-forgejo', from: 'gitlab-ci', to: 'forgejo-actions' },
  { slug: 'forgejo-to-gitlab', from: 'forgejo-actions', to: 'gitlab-ci' },
  { slug: 'gitlab-to-woodpecker', from: 'gitlab-ci', to: 'woodpecker-ci' },
  { slug: 'woodpecker-to-gitlab', from: 'woodpecker-ci', to: 'gitlab-ci' },
  { slug: 'forgejo-to-woodpecker', from: 'forgejo-actions', to: 'woodpecker-ci' },
  { slug: 'woodpecker-to-forgejo', from: 'woodpecker-ci', to: 'forgejo-actions' },
  { slug: 'github-actions-to-jenkins', from: 'github-actions', to: 'jenkins-declarative' },
  { slug: 'jenkins-to-github-actions', from: 'jenkins-declarative', to: 'github-actions' },
  { slug: 'gitlab-to-jenkins', from: 'gitlab-ci', to: 'jenkins-declarative' },
  { slug: 'jenkins-to-gitlab', from: 'jenkins-declarative', to: 'gitlab-ci' },
  { slug: 'forgejo-to-jenkins', from: 'forgejo-actions', to: 'jenkins-declarative' },
  { slug: 'jenkins-to-forgejo', from: 'jenkins-declarative', to: 'forgejo-actions' },
  { slug: 'woodpecker-to-jenkins', from: 'woodpecker-ci', to: 'jenkins-declarative' },
  { slug: 'jenkins-to-woodpecker', from: 'jenkins-declarative', to: 'woodpecker-ci' },
  // 22 v0.3.0 directions preserved verbatim (Gitea Actions + Drone CI)
  { slug: 'github-actions-to-gitea', from: 'github-actions', to: 'gitea-actions' },
  { slug: 'gitea-to-github-actions', from: 'gitea-actions', to: 'github-actions' },
  { slug: 'gitlab-to-gitea', from: 'gitlab-ci', to: 'gitea-actions' },
  { slug: 'gitea-to-gitlab', from: 'gitea-actions', to: 'gitlab-ci' },
  { slug: 'forgejo-to-gitea', from: 'forgejo-actions', to: 'gitea-actions' },
  { slug: 'gitea-to-forgejo', from: 'gitea-actions', to: 'forgejo-actions' },
  { slug: 'woodpecker-to-gitea', from: 'woodpecker-ci', to: 'gitea-actions' },
  { slug: 'gitea-to-woodpecker', from: 'gitea-actions', to: 'woodpecker-ci' },
  { slug: 'jenkins-to-gitea', from: 'jenkins-declarative', to: 'gitea-actions' },
  { slug: 'gitea-to-jenkins', from: 'gitea-actions', to: 'jenkins-declarative' },
  { slug: 'github-actions-to-drone', from: 'github-actions', to: 'drone-ci' },
  { slug: 'drone-to-github-actions', from: 'drone-ci', to: 'github-actions' },
  { slug: 'gitlab-to-drone', from: 'gitlab-ci', to: 'drone-ci' },
  { slug: 'drone-to-gitlab', from: 'drone-ci', to: 'gitlab-ci' },
  { slug: 'forgejo-to-drone', from: 'forgejo-actions', to: 'drone-ci' },
  { slug: 'drone-to-forgejo', from: 'drone-ci', to: 'forgejo-actions' },
  { slug: 'gitea-to-drone', from: 'gitea-actions', to: 'drone-ci' },
  { slug: 'drone-to-gitea', from: 'drone-ci', to: 'gitea-actions' },
  { slug: 'woodpecker-to-drone', from: 'woodpecker-ci', to: 'drone-ci' },
  { slug: 'drone-to-woodpecker', from: 'drone-ci', to: 'woodpecker-ci' },
  { slug: 'jenkins-to-drone', from: 'jenkins-declarative', to: 'drone-ci' },
  { slug: 'drone-to-jenkins', from: 'drone-ci', to: 'jenkins-declarative' },
  // 30 v0.4.0 Phase 3a directions preserved verbatim (Azure DevOps Pipelines + Bitbucket Pipelines)
  { slug: 'github-actions-to-azure-devops', from: 'github-actions', to: 'azure-pipelines' },
  { slug: 'azure-devops-to-github-actions', from: 'azure-pipelines', to: 'github-actions' },
  { slug: 'gitlab-to-azure-devops', from: 'gitlab-ci', to: 'azure-pipelines' },
  { slug: 'azure-devops-to-gitlab', from: 'azure-pipelines', to: 'gitlab-ci' },
  { slug: 'forgejo-to-azure-devops', from: 'forgejo-actions', to: 'azure-pipelines' },
  { slug: 'azure-devops-to-forgejo', from: 'azure-pipelines', to: 'forgejo-actions' },
  { slug: 'gitea-to-azure-devops', from: 'gitea-actions', to: 'azure-pipelines' },
  { slug: 'azure-devops-to-gitea', from: 'azure-pipelines', to: 'gitea-actions' },
  { slug: 'woodpecker-to-azure-devops', from: 'woodpecker-ci', to: 'azure-pipelines' },
  { slug: 'azure-devops-to-woodpecker', from: 'azure-pipelines', to: 'woodpecker-ci' },
  { slug: 'drone-to-azure-devops', from: 'drone-ci', to: 'azure-pipelines' },
  { slug: 'azure-devops-to-drone', from: 'azure-pipelines', to: 'drone-ci' },
  { slug: 'jenkins-to-azure-devops', from: 'jenkins-declarative', to: 'azure-pipelines' },
  { slug: 'azure-devops-to-jenkins', from: 'azure-pipelines', to: 'jenkins-declarative' },
  { slug: 'github-actions-to-bitbucket', from: 'github-actions', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-github-actions', from: 'bitbucket-pipelines', to: 'github-actions' },
  { slug: 'gitlab-to-bitbucket', from: 'gitlab-ci', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-gitlab', from: 'bitbucket-pipelines', to: 'gitlab-ci' },
  { slug: 'forgejo-to-bitbucket', from: 'forgejo-actions', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-forgejo', from: 'bitbucket-pipelines', to: 'forgejo-actions' },
  { slug: 'gitea-to-bitbucket', from: 'gitea-actions', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-gitea', from: 'bitbucket-pipelines', to: 'gitea-actions' },
  { slug: 'woodpecker-to-bitbucket', from: 'woodpecker-ci', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-woodpecker', from: 'bitbucket-pipelines', to: 'woodpecker-ci' },
  { slug: 'drone-to-bitbucket', from: 'drone-ci', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-drone', from: 'bitbucket-pipelines', to: 'drone-ci' },
  { slug: 'jenkins-to-bitbucket', from: 'jenkins-declarative', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-jenkins', from: 'bitbucket-pipelines', to: 'jenkins-declarative' },
  { slug: 'azure-devops-to-bitbucket', from: 'azure-pipelines', to: 'bitbucket-pipelines' },
  { slug: 'bitbucket-to-azure-devops', from: 'bitbucket-pipelines', to: 'azure-pipelines' },
  // 60 new v0.5.0 Phase 3b directions (CircleCI + Tekton Pipelines + Argo Workflows)
  { slug: 'github-actions-to-circleci', from: 'github-actions', to: 'circleci' },
  { slug: 'circleci-to-github-actions', from: 'circleci', to: 'github-actions' },
  { slug: 'gitlab-to-circleci', from: 'gitlab-ci', to: 'circleci' },
  { slug: 'circleci-to-gitlab', from: 'circleci', to: 'gitlab-ci' },
  { slug: 'forgejo-to-circleci', from: 'forgejo-actions', to: 'circleci' },
  { slug: 'circleci-to-forgejo', from: 'circleci', to: 'forgejo-actions' },
  { slug: 'gitea-to-circleci', from: 'gitea-actions', to: 'circleci' },
  { slug: 'circleci-to-gitea', from: 'circleci', to: 'gitea-actions' },
  { slug: 'woodpecker-to-circleci', from: 'woodpecker-ci', to: 'circleci' },
  { slug: 'circleci-to-woodpecker', from: 'circleci', to: 'woodpecker-ci' },
  { slug: 'drone-to-circleci', from: 'drone-ci', to: 'circleci' },
  { slug: 'circleci-to-drone', from: 'circleci', to: 'drone-ci' },
  { slug: 'jenkins-to-circleci', from: 'jenkins-declarative', to: 'circleci' },
  { slug: 'circleci-to-jenkins', from: 'circleci', to: 'jenkins-declarative' },
  { slug: 'azure-devops-to-circleci', from: 'azure-pipelines', to: 'circleci' },
  { slug: 'circleci-to-azure-devops', from: 'circleci', to: 'azure-pipelines' },
  { slug: 'bitbucket-to-circleci', from: 'bitbucket-pipelines', to: 'circleci' },
  { slug: 'circleci-to-bitbucket', from: 'circleci', to: 'bitbucket-pipelines' },
  { slug: 'github-actions-to-tekton', from: 'github-actions', to: 'tekton' },
  { slug: 'tekton-to-github-actions', from: 'tekton', to: 'github-actions' },
  { slug: 'gitlab-to-tekton', from: 'gitlab-ci', to: 'tekton' },
  { slug: 'tekton-to-gitlab', from: 'tekton', to: 'gitlab-ci' },
  { slug: 'forgejo-to-tekton', from: 'forgejo-actions', to: 'tekton' },
  { slug: 'tekton-to-forgejo', from: 'tekton', to: 'forgejo-actions' },
  { slug: 'gitea-to-tekton', from: 'gitea-actions', to: 'tekton' },
  { slug: 'tekton-to-gitea', from: 'tekton', to: 'gitea-actions' },
  { slug: 'woodpecker-to-tekton', from: 'woodpecker-ci', to: 'tekton' },
  { slug: 'tekton-to-woodpecker', from: 'tekton', to: 'woodpecker-ci' },
  { slug: 'drone-to-tekton', from: 'drone-ci', to: 'tekton' },
  { slug: 'tekton-to-drone', from: 'tekton', to: 'drone-ci' },
  { slug: 'jenkins-to-tekton', from: 'jenkins-declarative', to: 'tekton' },
  { slug: 'tekton-to-jenkins', from: 'tekton', to: 'jenkins-declarative' },
  { slug: 'azure-devops-to-tekton', from: 'azure-pipelines', to: 'tekton' },
  { slug: 'tekton-to-azure-devops', from: 'tekton', to: 'azure-pipelines' },
  { slug: 'bitbucket-to-tekton', from: 'bitbucket-pipelines', to: 'tekton' },
  { slug: 'tekton-to-bitbucket', from: 'tekton', to: 'bitbucket-pipelines' },
  { slug: 'github-actions-to-argo-workflows', from: 'github-actions', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-github-actions', from: 'argo-workflows', to: 'github-actions' },
  { slug: 'gitlab-to-argo-workflows', from: 'gitlab-ci', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-gitlab', from: 'argo-workflows', to: 'gitlab-ci' },
  { slug: 'forgejo-to-argo-workflows', from: 'forgejo-actions', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-forgejo', from: 'argo-workflows', to: 'forgejo-actions' },
  { slug: 'gitea-to-argo-workflows', from: 'gitea-actions', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-gitea', from: 'argo-workflows', to: 'gitea-actions' },
  { slug: 'woodpecker-to-argo-workflows', from: 'woodpecker-ci', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-woodpecker', from: 'argo-workflows', to: 'woodpecker-ci' },
  { slug: 'drone-to-argo-workflows', from: 'drone-ci', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-drone', from: 'argo-workflows', to: 'drone-ci' },
  { slug: 'jenkins-to-argo-workflows', from: 'jenkins-declarative', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-jenkins', from: 'argo-workflows', to: 'jenkins-declarative' },
  { slug: 'azure-devops-to-argo-workflows', from: 'azure-pipelines', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-azure-devops', from: 'argo-workflows', to: 'azure-pipelines' },
  { slug: 'bitbucket-to-argo-workflows', from: 'bitbucket-pipelines', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-bitbucket', from: 'argo-workflows', to: 'bitbucket-pipelines' },
  { slug: 'circleci-to-tekton', from: 'circleci', to: 'tekton' },
  { slug: 'tekton-to-circleci', from: 'tekton', to: 'circleci' },
  { slug: 'circleci-to-argo-workflows', from: 'circleci', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-circleci', from: 'argo-workflows', to: 'circleci' },
  { slug: 'tekton-to-argo-workflows', from: 'tekton', to: 'argo-workflows' },
  { slug: 'argo-workflows-to-tekton', from: 'argo-workflows', to: 'tekton' },
];

// All 12/12 Masterplan platforms are live in v0.5.0
export const ROADMAP_PLATFORMS = [];

export function buildDirectionFeatures(fromId, toId) {
  const ghaLike = (id) =>
    id === 'github-actions' || id === 'forgejo-actions' || id === 'gitea-actions';
  const bothGhaLike = ghaLike(fromId) && ghaLike(toId);
  const involvesGitea = fromId === 'gitea-actions' || toId === 'gitea-actions';
  const involvesWoodpecker = fromId === 'woodpecker-ci' || toId === 'woodpecker-ci';
  const fromDrone = fromId === 'drone-ci';
  const toDrone = toId === 'drone-ci';
  const involvesDrone = fromDrone || toDrone;
  const fromJenkins = fromId === 'jenkins-declarative';
  const toJenkins = toId === 'jenkins-declarative';
  const involvesJenkins = fromJenkins || toJenkins;
  const fromAzure = fromId === 'azure-pipelines';
  const toAzure = toId === 'azure-pipelines';
  const involvesAzure = fromAzure || toAzure;
  const fromBitbucket = fromId === 'bitbucket-pipelines';
  const toBitbucket = toId === 'bitbucket-pipelines';
  const involvesBitbucket = fromBitbucket || toBitbucket;
  const fromCircleCi = fromId === 'circleci';
  const toCircleCi = toId === 'circleci';
  const involvesCircleCi = fromCircleCi || toCircleCi;
  const fromTekton = fromId === 'tekton';
  const toTekton = toId === 'tekton';
  const involvesTekton = fromTekton || toTekton;
  const fromArgo = fromId === 'argo-workflows';
  const toArgo = toId === 'argo-workflows';
  const involvesArgo = fromArgo || toArgo;

  const triggerStatus =
    toId === 'gitlab-ci' ||
    toId === 'woodpecker-ci' ||
    involvesDrone ||
    involvesJenkins ||
    involvesAzure ||
    involvesBitbucket ||
    involvesCircleCi ||
    involvesTekton ||
    involvesArgo
      ? 'equivalent'
      : 'exact';

  const matrixStatus =
    toDrone || toBitbucket || toTekton
      ? 'partial'
      : involvesWoodpecker ||
          involvesDrone ||
          involvesJenkins ||
          involvesAzure ||
          involvesBitbucket ||
          involvesCircleCi ||
          involvesTekton ||
          involvesArgo
        ? 'equivalent'
        : 'exact';

  const cacheArtifactStatus = bothGhaLike
    ? 'exact'
    : involvesWoodpecker || involvesDrone || involvesJenkins || involvesTekton
      ? 'partial'
      : 'equivalent';

  return [
    {
      featureEn: 'Triggers (push, pull request, tags, schedule/cron)',
      featureDe: 'Trigger (Push, Pull Request, Tags, Zeitplan/Cron)',
      status: triggerStatus,
      statusEn: triggerStatus === 'exact' ? 'Exact' : 'Equivalent',
      statusDe: triggerStatus === 'exact' ? 'Exakt' : 'Äquivalent',
      notesEn: toCircleCi
        ? 'Branch and tag filters map to CircleCI workflow job filters: (branches/tags); scheduled triggers require CircleCI Triggers API/UI (legacy workflow triggers are deprecated).'
        : fromCircleCi
          ? 'CircleCI workflow filters: (branches/tags) and schedule triggers translate cleanly to target push, tag, and cron triggers.'
          : toTekton
            ? 'Tekton Pipeline CRDs (tekton.dev/v1) decouple execution from event triggers; push/PR/cron triggers are documented for Tekton Triggers (EventListener / TriggerBinding) or CronJob.'
            : fromTekton
              ? 'Tekton Pipeline definitions carry trigger metadata only via external Tekton Triggers; target triggers are scaffolded with manual verification notes.'
              : toArgo
                ? 'Argo Workflow CRDs (argoproj.io/v1alpha1) run on demand; Git push/PR/cron triggers are documented for Argo Events (EventSource / Sensor) or CronWorkflow.'
                : fromArgo
                  ? 'Argo Workflow / CronWorkflow schedule metadata translates to target triggers; external Argo Events sensors require manual mapping.'
                  : toAzure
                    ? 'Mapped to Azure Pipelines trigger:, pr:, and schedules: blocks with branch/tag include filters.'
                    : fromAzure
                      ? 'Azure trigger:, pr:, and schedules: filters translate to target push, pull-request, tag, and cron triggers.'
                      : toBitbucket
                        ? 'Mapped to Bitbucket pipelines: (default, branches, pull-requests, tags, custom); cron schedules must be registered in Bitbucket Pipelines Schedules UI.'
                        : fromBitbucket
                          ? 'Bitbucket pipelines: blocks (default, branches, pull-requests, tags, custom) translate cleanly to target branch, PR, tag, and manual triggers.'
                          : toDrone
                            ? 'Mapped to Drone 1.x trigger: block (branch, event, ref, promote); cron schedules must be registered in Drone UI/CLI.'
                            : fromDrone
                              ? 'Drone trigger: filters (branch, event, promote, cron) translate to target triggers and workflow conditions.'
                              : toJenkins
                                ? 'Cron schedules map to Declarative triggers { cron(...) }; branch and PR filters map to stage when {} conditions (configure webhooks in Jenkins Multibranch).'
                                : fromJenkins
                                  ? 'Declarative triggers { cron/pollSCM } and when { branch/tag } blocks translate to target triggers and workflow rules.'
                                  : toId === 'gitlab-ci'
                                    ? 'Mapped to workflow/job rules; cron schedules must be registered in GitLab UI.'
                                    : toId === 'woodpecker-ci'
                                      ? 'Mapped to top-level when: filters; cron jobs require Woodpecker UI schedule entry.'
                                      : involvesGitea
                                        ? 'Direct Actions-compatible trigger mapping under .gitea/workflows/*.yml with branch filters and cron preserved.'
                                        : 'Direct trigger mapping with branch filters and cron expressions preserved.',
      notesDe: toCircleCi
        ? 'Branch- und Tag-Filter werden auf CircleCI-Workflow-Job-filters: (branches/tags) abgebildet; Zeitpläne müssen über die CircleCI-Triggers-UI/API registriert werden.'
        : fromCircleCi
          ? 'CircleCI-Workflow-filters: (branches/tags) und Zeitplan-Trigger werden sauber in Ziel-Push-, Tag- und Cron-Trigger übersetzt.'
          : toTekton
            ? 'Tekton-Pipeline-CRDs (tekton.dev/v1) trennen Ausführung und Event-Trigger; Push-/PR-/Cron-Trigger werden für Tekton Triggers (EventListener / TriggerBinding) oder CronJob dokumentiert.'
            : fromTekton
              ? 'Tekton-Pipeline-Definitionen enthalten Trigger nur über externe Tekton Triggers; Ziel-Trigger werden mit Prüfhinweisen erzeugt.'
              : toArgo
                ? 'Argo-Workflow-CRDs (argoproj.io/v1alpha1) starten auf Abruf; Git-Push-/PR-/Cron-Trigger werden für Argo Events (EventSource / Sensor) oder CronWorkflow dokumentiert.'
                : fromArgo
                  ? 'Argo-Workflow-/CronWorkflow-Zeitpläne werden in Ziel-Trigger übersetzt; externe Argo-Events-Sensoren erfordern manuelles Mapping.'
                  : toAzure
                    ? 'Auf Azure-Pipelines-Blöcke trigger:, pr: und schedules: inklusive Branch-/Tag-Filtern abgebildet.'
                    : fromAzure
                      ? 'Azure-trigger:-, pr:- und schedules:-Filter werden in Ziel-Push-, Pull-Request-, Tag- und Cron-Trigger übersetzt.'
                      : toBitbucket
                        ? 'Auf Bitbucket-pipelines: (default, branches, pull-requests, tags, custom) abgebildet; Cron-Zeitpläne müssen in der Bitbucket-Pipelines-Schedules-UI hinterlegt werden.'
                        : fromBitbucket
                          ? 'Bitbucket-pipelines:-Blöcke (default, branches, pull-requests, tags, custom) werden sauber in Ziel-Branch-, PR-, Tag- und manuelle Trigger übersetzt.'
                          : toDrone
                            ? 'Auf Drone-1.x-trigger:-Block (branch, event, ref, promote) abgebildet; Cron-Zeitpläne müssen in Drone UI/CLI registriert werden.'
                            : fromDrone
                              ? 'Drone-trigger:-Filter (branch, event, promote, cron) werden in Ziel-Trigger und Workflow-Bedingungen übersetzt.'
                              : toJenkins
                                ? 'Cron-Zeitpläne werden auf Declarative triggers { cron(...) } abgebildet; Branch- und PR-Filter auf when {}-Bedingungen (Webhooks in Jenkins Multibranch konfigurieren).'
                                : fromJenkins
                                  ? 'Declarative triggers { cron/pollSCM } und when { branch/tag }-Blöcke werden in Ziel-Trigger und Workflow-Regeln übersetzt.'
                                  : toId === 'gitlab-ci'
                                    ? 'Auf workflow-/Job-rules abgebildet; Cron-Zeitpläne müssen in der GitLab-UI registriert werden.'
                                    : toId === 'woodpecker-ci'
                                      ? 'Auf when:-Filter abgebildet; Cron-Jobs erfordern einen Zeitplan-Eintrag in Woodpecker.'
                                      : involvesGitea
                                        ? 'Direkte Actions-kompatible Trigger-Abbildung unter .gitea/workflows/*.yml inklusive Branch-Filtern und Cron.'
                                        : 'Direkte Trigger-Abbildung mit Branch-Filtern und Cron-Ausdrücken.',
    },
    {
      featureEn: involvesCircleCi
        ? 'CircleCI version 2.1 jobs, workflows requires: DAG, docker sidecars & orbs:'
        : involvesTekton
          ? 'Tekton tekton.dev/v1 Pipeline tasks, runAfter: DAG, taskSpec steps & workspaces'
          : involvesArgo
            ? 'Argo argoproj.io/v1alpha1 Workflow dag.tasks, dependencies: & script/container templates'
            : involvesAzure
              ? 'Azure stages, jobs, deployment jobs, dependsOn DAG & template: references'
              : involvesBitbucket
                ? 'Bitbucket pipelines, parallel: waves, definitions.services & container steps'
                : involvesJenkins
                  ? 'Declarative pipeline {} stages, DAG waves & shell steps (Scripted static-only)'
                  : involvesDrone
                    ? 'Pipeline kind: pipeline (type: docker), steps, depends_on DAG & services'
                    : 'Jobs, DAG dependencies (needs / depends_on) & shell steps',
      featureDe: involvesCircleCi
        ? 'CircleCI-Version-2.1-Jobs, Workflows requires:-DAG, Docker-Sidecars & orbs:'
        : involvesTekton
          ? 'Tekton-tekton.dev/v1-Pipeline-Tasks, runAfter:-DAG, taskSpec-Steps & Workspaces'
          : involvesArgo
            ? 'Argo-argoproj.io/v1alpha1-Workflow-dag.tasks, dependencies: & Script-/Container-Templates'
            : involvesAzure
              ? 'Azure-Stages, Jobs, Deployment-Jobs, dependsOn-DAG & template:-Referenzen'
              : involvesBitbucket
                ? 'Bitbucket-Pipelines, parallel:-Wellen, definitions.services & Container-Steps'
                : involvesJenkins
                  ? 'Declarative pipeline {}-Stages, DAG-Wellen & Shell-Steps (Scripted nur statisch)'
                  : involvesDrone
                    ? 'Pipeline kind: pipeline (type: docker), Steps, depends_on-DAG & Services'
                    : 'Jobs, DAG-Abhängigkeiten (needs / depends_on) & Shell-Steps',
      status:
        involvesJenkins ||
        involvesAzure ||
        involvesBitbucket ||
        involvesCircleCi ||
        involvesTekton ||
        involvesArgo
          ? 'equivalent'
          : 'exact',
      statusEn:
        involvesJenkins ||
        involvesAzure ||
        involvesBitbucket ||
        involvesCircleCi ||
        involvesTekton ||
        involvesArgo
          ? 'Equivalent'
          : 'Exact',
      statusDe:
        involvesJenkins ||
        involvesAzure ||
        involvesBitbucket ||
        involvesCircleCi ||
        involvesTekton ||
        involvesArgo
          ? 'Äquivalent'
          : 'Exakt',
      notesEn: involvesCircleCi
        ? 'CircleCI version: 2.1 jobs:, docker: primary + sidecar images, workflows: requires: DAG edges, and run: steps convert deterministically; third-party orbs: are analyzed statically only (never fetched) and flagged for replacement.'
        : involvesTekton
          ? 'Tekton tekton.dev/v1 Pipeline spec.tasks, runAfter: DAG ordering, inline taskSpec.steps (image + script), and shared workspaces map cleanly and are validated statically for schema and acyclic DAG.'
          : involvesArgo
            ? 'Argo argoproj.io/v1alpha1 Workflow spec.entrypoint, dag.tasks with dependencies: DAG edges, and script:/container: templates convert deterministically and pass static Kubernetes CRD & DAG checks.'
            : involvesAzure
              ? 'Azure stages:, jobs:, deployment: jobs, dependsOn: DAG edges, script:/bash: steps, and checkout: self with persistCredentials: false are mapped deterministically; external template: references are analyzed statically only and flagged.'
              : involvesBitbucket
                ? 'Bitbucket pipelines: lists, parallel: step waves, per-step Docker image:, script: commands, and definitions.services sidecar containers are translated cleanly and validated statically.'
                : involvesJenkins
                  ? 'Declarative pipeline {} stages, parallel branches, sh steps, and options { timeout(...) } are converted deterministically. Scripted node {} Jenkinsfiles are statically analyzed only (never executed) and flagged with PL-JENKINS-SCRIPTED-STATIC.'
                  : involvesDrone
                    ? 'Drone 1.x kind: pipeline (type: docker) steps, container images, commands, depends_on DAG edges, and services are preserved and validated against Drone 1.x schema rules.'
                    : involvesGitea
                      ? 'Actions-compatible jobs, needs: DAG ordering, shell run steps, and act_runner labels under .gitea/workflows/*.yml are preserved and linted with actionlint.'
                      : 'Job graph ordering, step commands, environment variables, and timeouts preserved.',
      notesDe: involvesCircleCi
        ? 'CircleCI-version: 2.1-jobs:, docker:-Haupt- und Sidecar-Images, workflows: requires:-DAG-Kanten und run:-Steps werden deterministisch konvertiert; fremde orbs: werden nur statisch analysiert (nie geladen) und zur Ersetzung markiert.'
        : involvesTekton
          ? 'Tekton-tekton.dev/v1-Pipeline spec.tasks, runAfter:-DAG-Reihenfolge, Inline-taskSpec.steps (image + script) und gemeinsame Workspaces werden sauber abgebildet und statisch auf Schema und azyklischen DAG geprüft.'
          : involvesArgo
            ? 'Argo-argoproj.io/v1alpha1-Workflow spec.entrypoint, dag.tasks mit dependencies:-DAG-Kanten sowie script:-/container:-Templates werden deterministisch konvertiert und statisch gegen CRD- und DAG-Regeln geprüft.'
            : involvesAzure
              ? 'Azure-stages:, jobs:, deployment:-Jobs, dependsOn:-DAG-Kanten, script:/bash:-Steps sowie checkout: self mit persistCredentials: false werden deterministisch abgebildet; externe template:-Referenzen werden nur statisch analysiert und markiert.'
              : involvesBitbucket
                ? 'Bitbucket-pipelines:-Listen, parallel:-Wellen, Container-image: pro Step, script:-Kommandos und definitions.services-Sidecars werden sauber übersetzt und statisch validiert.'
                : involvesJenkins
                  ? 'Declarative pipeline {}-Stages, parallel-Zweige, sh-Schritte und options { timeout(...) } werden deterministisch konvertiert. Scripted node {}-Jenkinsfiles werden nur statisch analysiert (nie ausgeführt) und mit PL-JENKINS-SCRIPTED-STATIC markiert.'
                  : involvesDrone
                    ? 'Drone-1.x-kind: pipeline (type: docker)-Steps, Container-Images, commands, depends_on-DAG-Kanten und Services bleiben erhalten und werden statisch gegen Drone-1.x-Regeln geprüft.'
                    : involvesGitea
                      ? 'Actions-kompatible Jobs, needs:-DAG-Reihenfolge, Shell-Steps und act_runner-Labels unter .gitea/workflows/*.yml bleiben erhalten und werden mit actionlint geprüft.'
                      : 'Job-Reihenfolge, Shell-Kommandos, Umgebungsvariablen und Timeouts bleiben erhalten.',
    },
    {
      featureEn: 'Build matrix expansion',
      featureDe: 'Build-Matrix-Expansion',
      status: matrixStatus,
      statusEn:
        matrixStatus === 'exact'
          ? 'Exact'
          : matrixStatus === 'partial'
            ? 'Partial'
            : 'Equivalent',
      statusDe:
        matrixStatus === 'exact'
          ? 'Exakt'
          : matrixStatus === 'partial'
            ? 'Teilweise'
            : 'Äquivalent',
      notesEn: involvesCircleCi
        ? 'Mapped between CircleCI workflow matrix: { parameters: { ... } } blocks and target matrix definitions with parameter syntax normalized.'
        : toTekton
          ? 'Tekton Pipeline tasks support matrix: (beta/v1) or fan-out tasks; matrix combinations are mapped or expanded with explicit Tekton Matrix / PipelineRun guidance.'
          : fromTekton
            ? 'Tekton task matrix: parameters or parallel tasks translate cleanly to target matrix or concurrent jobs.'
            : involvesArgo
              ? 'Mapped between Argo withItems / withParam task fan-out loops and target matrix dimensions.'
              : toBitbucket
                ? 'Bitbucket Pipelines has no native YAML matrix: syntax; matrix combinations are expanded into parallel: steps or flagged with explicit remediation guidance.'
                : fromBitbucket
                  ? 'Bitbucket Pipelines does not define a native YAML matrix: block; parallel: step groups map directly to concurrent target jobs.'
                  : involvesAzure
                    ? 'Mapped between Azure strategy.matrix named leg entries and target matrix syntax (strategy.matrix / parallel.matrix).'
                    : toDrone
                      ? 'Drone CI 1.x YAML has no native matrix: block; matrix dimensions are expanded or flagged for Starlark/Jsonnet generation with explicit remediation notes.'
                      : fromDrone
                        ? 'Drone 1.x pipelines do not define a native YAML matrix: block; multi-step or multi-document pipelines map directly to target jobs.'
                        : involvesJenkins
                          ? 'Converted between Declarative matrix { axes { axis { ... } } } blocks and target matrix definitions; verify exclude/agent combinations.'
                          : involvesWoodpecker
                            ? 'Converted between platform matrix syntax and Woodpecker matrix: maps; verify exclude/include rules.'
                            : 'Mapped between strategy.matrix and parallel.matrix with variable interpolation normalized.',
      notesDe: involvesCircleCi
        ? 'Zwischen CircleCI-Workflow-matrix: { parameters: { ... } }-Blöcken und Ziel-Matrix-Definitionen inklusive normalisierter Parametersyntax abgebildet.'
        : toTekton
          ? 'Tekton-Pipeline-Tasks unterstützen matrix: oder Fan-out-Tasks; Matrix-Kombinationen werden abgebildet oder mit expliziten Tekton-Matrix-/PipelineRun-Hinweisen expandiert.'
          : fromTekton
            ? 'Tekton-Task-matrix:-Parameter oder parallele Tasks werden sauber in Ziel-Matrizen oder parallele Jobs übersetzt.'
            : involvesArgo
              ? 'Zwischen Argo-withItems-/withParam-Fan-out-Schleifen und Ziel-Matrix-Dimensionen abgebildet.'
              : toBitbucket
                ? 'Bitbucket Pipelines bietet keine native YAML-matrix:-Syntax; Matrix-Kombinationen werden in parallel:-Steps expandiert oder mit klaren Hinweisen markiert.'
                : fromBitbucket
                  ? 'Bitbucket Pipelines kennt keinen nativen YAML-matrix:-Block; parallel:-Step-Gruppen werden direkt auf parallele Ziel-Jobs abgebildet.'
                  : involvesAzure
                    ? 'Zwischen benannten Azure-strategy.matrix-Einträgen und Ziel-Matrix-Syntax (strategy.matrix / parallel.matrix) übersetzt.'
                    : toDrone
                      ? 'Drone CI 1.x YAML bietet keinen nativen matrix:-Block; Matrix-Dimensionen werden expandiert oder für Starlark/Jsonnet mit klaren Hinweisen markiert.'
                      : fromDrone
                        ? 'Drone-1.x-Pipelines enthalten keinen nativen YAML-matrix:-Block; Multi-Step- oder Multi-Dokument-Pipelines werden direkt auf Ziel-Jobs abgebildet.'
                        : involvesJenkins
                          ? 'Zwischen Declarative matrix { axes { axis { ... } } }-Blöcken und Ziel-Matrizen übersetzt; Exclude-/Agent-Kombinationen prüfen.'
                          : involvesWoodpecker
                            ? 'Zwischen Plattform-Matrix und Woodpecker-matrix: übersetzt; exclude-/include-Regeln prüfen.'
                            : 'Zwischen strategy.matrix und parallel.matrix inklusive Variablen-Interpolation übertragen.',
    },
    {
      featureEn: 'Dependency cache & build artifacts',
      featureDe: 'Dependency-Cache & Build-Artefakte',
      status: cacheArtifactStatus,
      statusEn:
        cacheArtifactStatus === 'exact'
          ? 'Exact'
          : cacheArtifactStatus === 'partial'
            ? 'Partial'
            : 'Equivalent',
      statusDe:
        cacheArtifactStatus === 'exact'
          ? 'Exakt'
          : cacheArtifactStatus === 'partial'
            ? 'Teilweise'
            : 'Äquivalent',
      notesEn: involvesCircleCi
        ? 'Mapped directly to/from CircleCI restore_cache / save_cache steps (key checksum templates) and store_artifacts / persist_to_workspace steps.'
        : involvesTekton
          ? 'Tekton shares files between tasks via Kubernetes workspaces (PVC/emptyDir); external caching and artifact uploads to object storage are flagged with explicit step/workspace guidance.'
          : involvesArgo
            ? 'Argo Workflows handles artifacts via outputs.artifacts / inputs.artifacts (S3/GCS/OSS artifact repository); dependency caches are noted for PVC or artifact-repo configuration.'
            : involvesAzure
              ? 'Mapped cleanly to/from Azure Cache@2 and PublishPipelineArtifact@1 / DownloadPipelineArtifact@2 tasks with key and path guidance.'
              : involvesBitbucket
                ? 'Mapped to/from Bitbucket step caches: (built-in or definitions.caches) and artifacts: path globs (note Bitbucket 14-day artifact retention).'
                : involvesJenkins
                  ? 'Artifacts map to/from archiveArtifacts and stash/unstash; dependency caching in Jenkins relies on agent workspace or plugins and is flagged with explicit guidance.'
                  : bothGhaLike
                    ? 'Action references normalized across GitHub, Forgejo, and Gitea hosts (.gitea/workflows/*.yml); SHA pins checked via actionlint.'
                    : involvesDrone
                      ? 'Drone CI delegates caching and artifact publishing to explicit plugin steps (settings:); flagged with migration guidance.'
                      : involvesWoodpecker
                        ? 'Woodpecker delegates caching and artifact uploads to explicit plugin steps; flagged with remediation.'
                        : 'Mapped between actions/cache, actions/upload-artifact, and GitLab cache:/artifacts: blocks.',
      notesDe: involvesCircleCi
        ? 'Direkt auf bzw. aus CircleCI-restore_cache-/save_cache-Steps (Key-Checksum-Templates) und store_artifacts-/persist_to_workspace-Steps abgebildet.'
        : involvesTekton
          ? 'Tekton teilt Dateien zwischen Tasks über Kubernetes-Workspaces (PVC/emptyDir); externes Caching und Artefakt-Uploads in Object Storage werden mit klaren Workspace-Hinweisen markiert.'
          : involvesArgo
            ? 'Argo Workflows verwaltet Artefakte über outputs.artifacts / inputs.artifacts (S3/GCS/OSS-Artefakt-Repository); Dependency-Caches werden für PVC- oder Artefakt-Repo-Konfiguration vermerkt.'
            : involvesAzure
              ? 'Sauber auf bzw. aus Azure-Tasks Cache@2 und PublishPipelineArtifact@1 / DownloadPipelineArtifact@2 inklusive Key- und Pfadhinweisen abgebildet.'
              : involvesBitbucket
                ? 'Auf bzw. aus Bitbucket-Step-caches: (Standard oder definitions.caches) und artifacts:-Pfadmustern abgebildet (14-Tage-Aufbewahrung in Bitbucket beachten).'
                : involvesJenkins
                  ? 'Artefakte werden auf archiveArtifacts bzw. stash/unstash abgebildet; Dependency-Caching in Jenkins hängt vom Agent-Workspace oder Plugins ab und wird mit klaren Hinweisen markiert.'
                  : bothGhaLike
                    ? 'Action-Referenzen zwischen GitHub-, Forgejo- und Gitea-Hosts (.gitea/workflows/*.yml) normalisiert; SHA-Pins werden mit actionlint geprüft.'
                    : involvesDrone
                      ? 'Drone CI nutzt explizite Plugin-Steps (settings:) für Caching und Artefakte; Migrationshinweise werden ausgegeben.'
                      : involvesWoodpecker
                        ? 'Woodpecker nutzt explizite Plugin-Steps für Cache und Artefakte; Hinweise werden ausgegeben.'
                        : 'Zwischen actions/cache, actions/upload-artifact und GitLab cache:/artifacts: konvertiert.',
    },
    {
      featureEn: 'Secret references & hardcoded secret redaction',
      featureDe: 'Secret-Referenzen & Redaktion hartcodierter Secrets',
      status: 'exact',
      statusEn: 'Security-checked',
      statusDe: 'Sicherheitsgeprüft',
      notesEn: involvesCircleCi
        ? 'CircleCI project/context: $SECRET_NAME references are translated cleanly by name only; hardcoded literals are redacted (PL-SEC-SECRET-LITERAL) and block export.'
        : involvesTekton
          ? 'Tekton Kubernetes secretKeyRef references are mapped cleanly by secret name/key only; hardcoded literals are redacted (PL-SEC-SECRET-LITERAL) and block export.'
          : involvesArgo
            ? 'Argo Kubernetes secretKeyRef references are mapped cleanly by secret name/key only; hardcoded literals are redacted (PL-SEC-SECRET-LITERAL) and block export.'
            : involvesAzure
              ? 'Azure $(SECRET_NAME) references are translated cleanly by name only (keeping explicit env: mappings); hardcoded literals are redacted (PL-SEC-SECRET-LITERAL) and block export.'
              : involvesBitbucket
                ? 'Bitbucket secured $SECRET_NAME references are translated cleanly by name only; hardcoded literals are redacted (PL-SEC-SECRET-LITERAL) and block export.'
                : involvesJenkins
                  ? "Secret names are translated cleanly to/from Jenkins credentials('NAME') and withCredentials([string(...)]); hardcoded literals are redacted and block export."
                  : involvesDrone
                    ? 'Drone from_secret: references are translated cleanly by name only; hardcoded literals are redacted (PL-SEC-SECRET-LITERAL) and block export.'
                    : 'Secret names are rewritten to target syntax; hardcoded literals are redacted and block export.',
      notesDe: involvesCircleCi
        ? 'CircleCI-Projekt-/context:-$SECRET_NAME-Referenzen werden ausschliesslich namentlich übersetzt; hartcodierte Literale werden redigiert (PL-SEC-SECRET-LITERAL) und blockieren den Export.'
        : involvesTekton
          ? 'Tekton-Kubernetes-secretKeyRef-Referenzen werden ausschliesslich namentlich abgebildet; hartcodierte Literale werden redigiert (PL-SEC-SECRET-LITERAL) und blockieren den Export.'
          : involvesArgo
            ? 'Argo-Kubernetes-secretKeyRef-Referenzen werden ausschliesslich namentlich abgebildet; hartcodierte Literale werden redigiert (PL-SEC-SECRET-LITERAL) und blockieren den Export.'
            : involvesAzure
              ? 'Azure-$(SECRET_NAME)-Referenzen werden ausschliesslich namentlich übersetzt (explizite env:-Mappings bleiben erhalten); hartcodierte Literale werden redigiert (PL-SEC-SECRET-LITERAL) und blockieren den Export.'
              : involvesBitbucket
                ? 'Gesicherte Bitbucket-$SECRET_NAME-Referenzen werden ausschliesslich namentlich übersetzt; hartcodierte Literale werden redigiert (PL-SEC-SECRET-LITERAL) und blockieren den Export.'
                : involvesJenkins
                  ? "Secret-Namen werden sauber in bzw. aus Jenkins credentials('NAME') und withCredentials([string(...)]) übersetzt; hartcodierte Literale werden redigiert und blockieren den Export."
                  : involvesDrone
                    ? 'Drone-from_secret:-Referenzen werden ausschliesslich namentlich übersetzt; hartcodierte Literale werden redigiert (PL-SEC-SECRET-LITERAL) und blockieren den Export.'
                    : 'Secret-Namen werden in Zielsyntax übersetzt; hartcodierte Literale werden redigiert und blockieren den Export.',
    },
    {
      featureEn: 'Approval gates, environments & token permissions',
      featureDe: 'Freigabe-Gates, Environments & Token-Berechtigungen',
      status: bothGhaLike && toId === 'github-actions' ? 'equivalent' : 'blocked',
      statusEn: 'Guarded / Manual review',
      statusDe: 'Geschützt / Manuelle Prüfung',
      notesEn: involvesCircleCi
        ? 'CircleCI type: approval hold jobs, restricted context: security groups, and OIDC token permissions are never silently dropped; gaps flag Blocked (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
        : involvesTekton
          ? 'Tekton lacks native Pipeline YAML approval gates (requiring CustomRun / ApprovalTask or external Tekton Triggers) and relies on Kubernetes ServiceAccount RBAC and Pod securityContext; gaps flag Blocked (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
          : involvesArgo
            ? 'Argo suspend: {} approval templates, securityContext.privileged: true escalations, and Kubernetes ServiceAccount RBAC boundaries are never silently dropped; gaps flag Blocked (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
            : involvesAzure
              ? 'Azure deployment: + environment: approval gates, persistCredentials: false checkout boundaries, and service connection / OIDC permissions are never silently dropped; gaps flag Blocked (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
              : involvesBitbucket
                ? 'Bitbucket deployment: + trigger: manual gates and step-level oidc: true identity tokens are never silently dropped; gaps flag Blocked (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
                : involvesJenkins
                  ? 'Declarative input { message ... } approval gates and least-privilege token permissions are never silently dropped; gaps flag Review Required or Blocked (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
                  : involvesDrone
                    ? 'Drone privileged: true steps, promote deployment gates, and token permission regressions are never silently dropped; gaps flag Blocked (PL-SEC-PERMISSIONS-LOSS / PL-SEC-APPROVAL-GATE).'
                    : 'Security gates and least-privilege permissions are never silently dropped; gaps flag Review Required or Blocked.',
      notesDe: involvesCircleCi
        ? 'CircleCI-type: approval-Hold-Jobs, geschützte context:-Sicherheitsgruppen und OIDC-Token-Berechtigungen werden nie still entfernt; Lücken markieren Blockierung (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
        : involvesTekton
          ? 'Tekton bietet kein natives Pipeline-YAML-Approval-Gate (erfordert CustomRun / ApprovalTask oder externe Tekton Triggers) und stützt sich auf Kubernetes-ServiceAccount-RBAC sowie Pod-securityContext; Lücken markieren Blockierung (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
          : involvesArgo
            ? 'Argo-suspend: {}-Freigabe-Templates, securityContext.privileged: true-Eskalationen und Kubernetes-ServiceAccount-RBAC-Grenzen werden nie still entfernt; Lücken markieren Blockierung (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
            : involvesAzure
              ? 'Azure-deployment: + environment:-Freigabe-Gates, persistCredentials: false beim Checkout sowie Service-Connection-/OIDC-Berechtigungen werden nie still entfernt; Lücken markieren Blockierung (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
              : involvesBitbucket
                ? 'Bitbucket-deployment: + trigger: manual-Gates sowie Step-Level oidc: true-Identitätstokens werden nie still entfernt; Lücken markieren Blockierung (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
                : involvesJenkins
                  ? 'Declarative input { message ... }-Freigabe-Gates und Least-Privilege-Berechtigungen werden nie still entfernt; Lücken markieren Prüfung oder Blockierung (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS).'
                  : involvesDrone
                    ? 'Drone-privileged: true-Steps, promote-Deployment-Gates und Token-Berechtigungsverluste werden nie still entfernt; Lücken markieren Blockierung (PL-SEC-PERMISSIONS-LOSS / PL-SEC-APPROVAL-GATE).'
                    : 'Sicherheits-Gates und Least-Privilege-Berechtigungen werden nie still entfernt; Lücken markieren Prüfung oder Blockierung.',
    },
  ];
}
