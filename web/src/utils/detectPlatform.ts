import type { DetectPlatformResult, Platform } from '../types';

const NONE_RESULT: DetectPlatformResult = {
  detected: false,
  platform: null,
  confidence: 'none',
  reason_en: '',
  reason_de: '',
};

function makeResult(
  platform: Platform,
  confidence: 'high' | 'medium',
  reason_en: string,
  reason_de: string
): DetectPlatformResult {
  return {
    detected: true,
    platform,
    confidence,
    reason_en,
    reason_de,
  };
}

/**
 * Pure, synchronous, 100% client-side deterministic CI/CD source platform detector
 * across all 12 supported platforms. Zero network calls and zero script execution.
 *
 * Content signatures always take precedence over filename hints so pasting a different
 * pipeline format while a default filename is active still detects accurately.
 */
export function detectSourcePlatform(input: string, filename?: string): DetectPlatformResult {
  const trimmed = input.trim();
  if (trimmed.length === 0) {
    return NONE_RESULT;
  }

  const normalizedName = (filename ?? '').trim().toLowerCase().replaceAll('\\', '/');
  const leafName = normalizedName.split('/').pop() ?? '';

  // Strip YAML/Groovy single-line comment lines for structural key checks
  const codeLines = trimmed
    .split(/\r?\n/)
    .filter((line) => {
      const t = line.trim();
      return t.length > 0 && !t.startsWith('#') && !t.startsWith('//');
    })
    .join('\n');

  if (codeLines.length === 0) {
    return NONE_RESULT;
  }

  // 1. Jenkins (Declarative or Scripted Jenkinsfile)
  const hasDeclarativeJenkins = /(?:^|\n)\s*pipeline\s*\{/.test(codeLines);
  const hasScriptedJenkins =
    /(?:^|\n)\s*node\s*(?:\([^)]*\))?\s*\{/.test(codeLines) &&
    /\bstage\s*\(/.test(codeLines);
  const hasJenkinsStagesBlock =
    /\bstages\s*\{/.test(codeLines) &&
    /\bstage\s*\(/.test(codeLines) &&
    /\bsteps\s*\{/.test(codeLines);

  if (hasDeclarativeJenkins) {
    return makeResult(
      'jenkins-declarative',
      'high',
      'Matched Declarative Jenkinsfile pipeline { ... } syntax',
      'Declarative-Jenkinsfile-Syntax pipeline { ... } erkannt'
    );
  }
  if (hasScriptedJenkins || hasJenkinsStagesBlock) {
    return makeResult(
      'jenkins-declarative',
      'high',
      'Matched Jenkinsfile Groovy stage/node syntax (static analysis)',
      'Jenkinsfile-Groovy-Syntax (stage/node) erkannt (statische Analyse)'
    );
  }

  // 2. Tekton Pipelines (Kubernetes CRD: tekton.dev/*)
  if (/^\s*apiVersion:\s*['"]?tekton\.dev\//m.test(codeLines)) {
    return makeResult(
      'tekton',
      'high',
      'Matched Kubernetes apiVersion: tekton.dev/*',
      'Kubernetes apiVersion: tekton.dev/* erkannt'
    );
  }
  if (
    /^\s*kind:\s*['"]?(?:Pipeline|PipelineRun|Task)['"]?\s*$/m.test(codeLines) &&
    (/^\s*spec:\s*$/m.test(codeLines) ||
      /\btaskSpec:/.test(codeLines) ||
      /\brunAfter:/.test(codeLines) ||
      /\btaskRef:/.test(codeLines))
  ) {
    return makeResult(
      'tekton',
      'high',
      'Matched Tekton Pipeline CRD structure (kind: Pipeline + taskSpec/runAfter)',
      'Tekton-Pipeline-CRD-Struktur (kind: Pipeline + taskSpec/runAfter) erkannt'
    );
  }

  // 3. Argo Workflows (Kubernetes CRD: argoproj.io/*)
  if (/^\s*apiVersion:\s*['"]?argoproj\.io\//m.test(codeLines)) {
    return makeResult(
      'argo-workflows',
      'high',
      'Matched Kubernetes apiVersion: argoproj.io/*',
      'Kubernetes apiVersion: argoproj.io/* erkannt'
    );
  }
  if (
    /^\s*kind:\s*['"]?(?:Workflow|WorkflowTemplate|CronWorkflow)['"]?\s*$/m.test(codeLines) &&
    (/\bentrypoint:/.test(codeLines) || /\btemplates:/.test(codeLines))
  ) {
    return makeResult(
      'argo-workflows',
      'high',
      'Matched Argo Workflows CRD structure (kind: Workflow + templates)',
      'Argo-Workflows-CRD-Struktur (kind: Workflow + templates) erkannt'
    );
  }

  // 4. CircleCI (version: 2 / 2.1 + jobs/workflows/orbs)
  const hasCircleVersion = /^version:\s*['"]?2(?:\.[01])?['"]?\s*$/m.test(codeLines);
  const hasCircleRootBlocks = /^(?:jobs|workflows|orbs|executors):/m.test(codeLines);
  const hasCircleStepCues =
    /^\s*-\s*(?:restore_cache|save_cache|store_artifacts|persist_to_workspace|attach_workspace):/m.test(
      codeLines
    ) ||
    /^\s*docker:\s*$/m.test(codeLines) ||
    /^\s*type:\s*approval\s*$/m.test(codeLines);

  if (hasCircleVersion && hasCircleRootBlocks) {
    return makeResult(
      'circleci',
      'high',
      'Matched CircleCI version: 2.x with jobs/workflows',
      'CircleCI version: 2.x mit jobs/workflows erkannt'
    );
  }
  if (/^workflows:\s*$/m.test(codeLines) && /^jobs:\s*$/m.test(codeLines) && hasCircleStepCues) {
    return makeResult(
      'circleci',
      'high',
      'Matched CircleCI workflows and docker/cache directives',
      'CircleCI-Workflows sowie docker-/Cache-Direktiven erkannt'
    );
  }

  // 5. Bitbucket Pipelines (pipelines: root with default/branches/pull-requests/tags/custom)
  if (
    /^pipelines:\s*$/m.test(codeLines) &&
    (/^\s+(?:default|branches|pull-requests|tags|custom):\s*/m.test(codeLines) ||
      /^\s*-\s*step:\s*$/m.test(codeLines) ||
      /^definitions:\s*$/m.test(codeLines))
  ) {
    return makeResult(
      'bitbucket-pipelines',
      'high',
      'Matched Bitbucket Pipelines root pipelines: block',
      'Bitbucket-Pipelines-Block pipelines: erkannt'
    );
  }

  // 6. Azure DevOps Pipelines (vmImage, pool, task: X@N, deployment/runOnce, stages: - stage:)
  const hasAzureVmImage = /^\s*vmImage:\s*/m.test(codeLines);
  const hasAzureTask = /^\s*-\s*task:\s*[A-Za-z0-9_.-]+@\d+/m.test(codeLines);
  const hasAzurePool = /^pool:\s*/m.test(codeLines);
  const hasAzureStageItems =
    /^stages:\s*$/m.test(codeLines) && /^\s*-\s*stage:\s*\S+/m.test(codeLines);
  const hasAzureDeployment =
    /^\s*-\s*deployment:\s*\S+/m.test(codeLines) && /\brunOnce:/.test(codeLines);
  const hasAzureTriggerPr =
    /^trigger:\s*/m.test(codeLines) &&
    /^pr:\s*/m.test(codeLines) &&
    /^(?:stages|jobs|steps|pool):/m.test(codeLines);

  if (
    hasAzureVmImage ||
    hasAzureTask ||
    hasAzureStageItems ||
    hasAzureDeployment ||
    hasAzureTriggerPr ||
    (hasAzurePool && /^(?:stages|jobs|steps|trigger):/m.test(codeLines))
  ) {
    return makeResult(
      'azure-pipelines',
      'high',
      'Matched Azure DevOps Pipelines syntax (pool/vmImage/stages/task@N)',
      'Azure-DevOps-Pipelines-Syntax (pool/vmImage/stages/task@N) erkannt'
    );
  }

  // 7. Drone CI (kind: pipeline + type: docker/kubernetes/exec/ssh or steps + commands)
  const hasDroneKind = /^kind:\s*['"]?pipeline['"]?\s*$/m.test(codeLines);
  const hasDroneType = /^type:\s*['"]?(?:docker|kubernetes|exec|ssh|digitalocean)['"]?\s*$/m.test(
    codeLines
  );
  if (hasDroneKind && (hasDroneType || /^steps:\s*$/m.test(codeLines))) {
    return makeResult(
      'drone-ci',
      'high',
      'Matched Drone CI 1.x kind: pipeline definition',
      'Drone-CI-1.x-Definition kind: pipeline erkannt'
    );
  }
  if (
    /^trigger:\s*$/m.test(codeLines) &&
    /^steps:\s*$/m.test(codeLines) &&
    /^\s+commands:\s*$/m.test(codeLines)
  ) {
    return makeResult(
      'drone-ci',
      'high',
      'Matched Drone CI trigger: and steps/commands syntax',
      'Drone-CI-Syntax mit trigger: und steps/commands erkannt'
    );
  }

  // 8. Woodpecker CI (steps/pipeline + commands without kind: pipeline)
  const hasWoodpeckerSteps =
    /^(?:steps|pipeline):\s*$/m.test(codeLines) && /^\s+commands:\s*/m.test(codeLines);
  if (hasWoodpeckerSteps && !hasDroneKind) {
    return makeResult(
      'woodpecker-ci',
      'high',
      'Matched Woodpecker CI steps/commands pipeline syntax',
      'Woodpecker-CI-Syntax mit steps/commands erkannt'
    );
  }

  // 9. Actions family: Forgejo Actions vs Gitea Actions vs GitHub Actions
  const hasActionsOn = /^(?:on|['"]on['"]):\s*/m.test(codeLines);
  const hasActionsJobs = /^jobs:\s*$/m.test(codeLines);
  const hasRunsOn = /^\s+runs-on:\s*/m.test(codeLines);
  const hasActionsSteps =
    /^\s+steps:\s*$/m.test(codeLines) && /^\s+-\s+(?:uses|run|name):/m.test(codeLines);

  if ((hasActionsOn && hasActionsJobs) || (hasActionsJobs && hasRunsOn && hasActionsSteps)) {
    // Explicit content cues take precedence over filename hints
    const hasForgejoContent =
      /code\.forgejo\.org/i.test(codeLines) ||
      /\bforgejo\.[a-z_]+/i.test(codeLines) ||
      /^name:\s*[^\n]*\bforgejo\b/im.test(codeLines);
    if (hasForgejoContent) {
      return makeResult(
        'forgejo-actions',
        'high',
        'Matched Forgejo Actions workflow syntax (Forgejo host/context)',
        'Forgejo-Actions-Workflow-Syntax (Forgejo-Host/-Kontext) erkannt'
      );
    }

    const hasGiteaContent =
      /\bgitea\.[a-z_]+/i.test(codeLines) ||
      /gitea\.com\//i.test(codeLines) ||
      /\bact_runner\b/i.test(codeLines) ||
      /^name:\s*[^\n]*\bgitea\b/im.test(codeLines);
    if (hasGiteaContent) {
      return makeResult(
        'gitea-actions',
        'high',
        'Matched Gitea Actions workflow syntax (gitea context/runner)',
        'Gitea-Actions-Workflow-Syntax (gitea-Kontext/-Runner) erkannt'
      );
    }

    const hasGithubContent =
      /\bgithub\.[a-z_]+/i.test(codeLines) ||
      /^name:\s*[^\n]*\bgithub\b/im.test(codeLines);
    if (hasGithubContent) {
      return makeResult(
        'github-actions',
        'high',
        'Matched GitHub Actions workflow syntax (on/jobs/github context)',
        'GitHub-Actions-Workflow-Syntax (on/jobs/github-Kontext) erkannt'
      );
    }

    // Filename tie-breaker for generic Actions YAML without host/context cues
    if (normalizedName.includes('.forgejo/')) {
      return makeResult(
        'forgejo-actions',
        'high',
        'Matched Actions workflow under .forgejo/workflows/',
        'Actions-Workflow unter .forgejo/workflows/ erkannt'
      );
    }
    if (normalizedName.includes('.gitea/')) {
      return makeResult(
        'gitea-actions',
        'high',
        'Matched Actions workflow under .gitea/workflows/',
        'Actions-Workflow unter .gitea/workflows/ erkannt'
      );
    }

    return makeResult(
      'github-actions',
      hasRunsOn ? 'high' : 'medium',
      'Matched GitHub Actions workflow syntax (on/jobs/runs-on)',
      'GitHub-Actions-Workflow-Syntax (on/jobs/runs-on) erkannt'
    );
  }

  // 10. GitLab CI/CD (stages + script/before_script/rules/CI_ vars)
  const hasGitLabStages =
    /^stages:\s*$/m.test(codeLines) && /^\s+-\s+[A-Za-z0-9_.-]+\s*$/m.test(codeLines);
  const hasGitLabScript = /^\s+(?:script|before_script|after_script):\s*/m.test(codeLines);
  const hasGitLabCues =
    /^\s+stage:\s*\S+/m.test(codeLines) ||
    /\bCI_(?:COMMIT|PIPELINE|PROJECT|JOB|MERGE_REQUEST)_/.test(codeLines) ||
    /^\s+rules:\s*$/m.test(codeLines) ||
    /^\s+when:\s*(?:manual|on_success|always|never)\s*$/m.test(codeLines);

  if (hasGitLabStages && (hasGitLabScript || hasGitLabCues)) {
    return makeResult(
      'gitlab-ci',
      'high',
      'Matched GitLab CI/CD stages and job script syntax',
      'GitLab-CI/CD-Syntax mit stages und script erkannt'
    );
  }
  if (hasGitLabScript && hasGitLabCues && !hasActionsJobs) {
    return makeResult(
      'gitlab-ci',
      'high',
      'Matched GitLab CI/CD job script and rules/CI variables',
      'GitLab-CI/CD-Job-Script und rules-/CI-Variablen erkannt'
    );
  }
  if (hasGitLabScript && !hasActionsJobs && !/^pipelines:\s*$/m.test(codeLines)) {
    return makeResult(
      'gitlab-ci',
      'medium',
      'Matched GitLab CI/CD job script: structure',
      'GitLab-CI/CD-Job-Struktur (script:) erkannt'
    );
  }

  // 11. Filename-only fallback for minimal files when YAML/text has at least a key-value pair
  const looksLikeConfig = /[:{}]/.test(codeLines);
  if (looksLikeConfig && normalizedName.length > 0) {
    if (leafName === 'jenkinsfile' || leafName.endsWith('.jenkinsfile') || leafName.endsWith('.groovy')) {
      return makeResult(
        'jenkins-declarative',
        'medium',
        'Matched Jenkinsfile filename',
        'Dateiname Jenkinsfile erkannt'
      );
    }
    if (leafName === '.gitlab-ci.yml' || leafName === '.gitlab-ci.yaml') {
      return makeResult(
        'gitlab-ci',
        'medium',
        'Matched .gitlab-ci.yml filename',
        'Dateiname .gitlab-ci.yml erkannt'
      );
    }
    if (leafName === 'bitbucket-pipelines.yml' || leafName === 'bitbucket-pipelines.yaml') {
      return makeResult(
        'bitbucket-pipelines',
        'medium',
        'Matched bitbucket-pipelines.yml filename',
        'Dateiname bitbucket-pipelines.yml erkannt'
      );
    }
    if (leafName === 'azure-pipelines.yml' || leafName === 'azure-pipelines.yaml') {
      return makeResult(
        'azure-pipelines',
        'medium',
        'Matched azure-pipelines.yml filename',
        'Dateiname azure-pipelines.yml erkannt'
      );
    }
    if (normalizedName.includes('.circleci/')) {
      return makeResult(
        'circleci',
        'medium',
        'Matched .circleci/config.yml path',
        'Pfad .circleci/config.yml erkannt'
      );
    }
    if (leafName === '.drone.yml' || leafName === '.drone.yaml') {
      return makeResult(
        'drone-ci',
        'medium',
        'Matched .drone.yml filename',
        'Dateiname .drone.yml erkannt'
      );
    }
    if (leafName === '.woodpecker.yml' || leafName === '.woodpecker.yaml' || normalizedName.includes('.woodpecker/')) {
      return makeResult(
        'woodpecker-ci',
        'medium',
        'Matched .woodpecker.yml filename',
        'Dateiname .woodpecker.yml erkannt'
      );
    }
    if (normalizedName.includes('.forgejo/workflows/')) {
      return makeResult(
        'forgejo-actions',
        'medium',
        'Matched .forgejo/workflows/ path',
        'Pfad .forgejo/workflows/ erkannt'
      );
    }
    if (normalizedName.includes('.gitea/workflows/')) {
      return makeResult(
        'gitea-actions',
        'medium',
        'Matched .gitea/workflows/ path',
        'Pfad .gitea/workflows/ erkannt'
      );
    }
    if (normalizedName.includes('.github/workflows/')) {
      return makeResult(
        'github-actions',
        'medium',
        'Matched .github/workflows/ path',
        'Pfad .github/workflows/ erkannt'
      );
    }
  }

  return NONE_RESULT;
}
