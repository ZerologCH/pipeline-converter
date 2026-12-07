#!/usr/bin/env node
/**
 * ZeroLog Pipeline Converter — Native Linter, Security Negative & Synthetic DAG Dry-Run Verifier
 *
 * Verifies:
 *  1. All 132 conversion directions (12 platforms) across all Golden Fixtures in fixtures/
 *  2. Native target validation:
 *     - GitHub Actions, Forgejo Actions & Gitea Actions -> actionlint
 *     - Woodpecker CI                                   -> woodpecker-cli lint
 *     - GitLab CI                                       -> schemas/gitlab-ci.schema.json via Ajv
 *     - Drone CI                                        -> built-in Drone CI 1.x static schema & DAG validator
 *     - Jenkins (Declarative)                           -> built-in Declarative static validator
 *     - Azure DevOps Pipelines                          -> built-in Azure Pipelines static schema & DAG validator
 *     - Bitbucket Pipelines                             -> built-in Bitbucket Pipelines static schema & DAG validator
 *     - CircleCI                                        -> built-in CircleCI 2.1 static schema & DAG validator
 *     - Tekton Pipelines                                -> built-in Tekton Pipelines static schema & DAG validator
 *     - Argo Workflows                                  -> built-in Argo Workflows static schema & DAG validator
 *  3. Synthetic DAG / Runner dry-run on every generated pipeline
 *  4. Security negative checks:
 *     - Literal secret non-leak + PL-SEC-SECRET-LITERAL + blocked readiness
 *     - YAML alias bomb ("billion laughs") rejection
 *     - Approval gate & token permission loss blockers (PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS)
 *     - Scripted Jenkinsfile static-only analysis (PL-JENKINS-SCRIPTED-STATIC + blocked readiness)
 *     - Drone CI privileged + literal secret check (fixtures/security/drone-privileged-secret.yml)
 *     - Bitbucket Pipelines OIDC + literal secret check (fixtures/security/bitbucket-oidc-secret.yml)
 *     - Argo Workflows privileged + literal secret check (fixtures/security/argo-privileged-secret.yaml)
 */

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

const require = createRequire(import.meta.url);

function loadDep(name) {
  const candidates = [
    path.join(ROOT_DIR, 'tests', 'e2e', 'node_modules', name),
    path.join(ROOT_DIR, 'node_modules', name),
    name,
  ];
  for (const candidate of candidates) {
    try {
      return require(candidate);
    } catch {
      // try next
    }
  }
  throw new Error(
    `Missing required dependency '${name}'. Run 'npm install' in tests/e2e/ first.`
  );
}

const Ajv = loadDep('ajv');
const addFormats = loadDep('ajv-formats');
const yaml = loadDep('js-yaml');

const CLI_BIN =
  process.env.CLI_BIN ||
  path.join(ROOT_DIR, 'target', 'release', 'zl-pipeline-convert');
const ACTIONLINT_BIN =
  process.env.ACTIONLINT_BIN || 'actionlint';
const WOODPECKER_BIN =
  process.env.WOODPECKER_BIN || 'woodpecker-cli';
const GITLAB_SCHEMA_PATH = path.join(ROOT_DIR, 'schemas', 'gitlab-ci.schema.json');
const FIXTURES_DIR = path.join(ROOT_DIR, 'fixtures');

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
    if (src !== dst) {
      DIRECTIONS.push([src, dst]);
    }
  }
}

const SYNTHETIC_SECRET_TOKEN = 'gh' + 'p_TESTLITERALSECRETVALUE1234567890abcdef';
const SYNTHETIC_GITLAB_TOKEN = 'glp' + 'at-TESTSECRETTOKEN1234567890';

// ---------------------------------------------------------------------------
// CLI Invocation Discovery & Wrapper
// ---------------------------------------------------------------------------

function detectCliMode(cliBin) {
  const help = spawnSync(cliBin, ['--help'], { encoding: 'utf8', timeout: 10_000 });
  const text = `${help.stdout || ''}\n${help.stderr || ''}`;
  const hasConvertSubcommand = /\bconvert\b/.test(text) && /Commands:|SUBCOMMANDS:/i.test(text);

  let convertHelpText = text;
  if (hasConvertSubcommand) {
    const subHelp = spawnSync(cliBin, ['convert', '--help'], {
      encoding: 'utf8',
      timeout: 10_000,
    });
    convertHelpText = `${subHelp.stdout || ''}\n${subHelp.stderr || ''}`;
  }

  return {
    hasConvertSubcommand,
    hasFormatFlag: /--format\b/.test(convertHelpText),
    hasJsonFlag: /--json\b/.test(convertHelpText),
    hasInputFlag: /--input\b|-i\b/.test(convertHelpText),
    hasFromFlag: /--from\b/.test(convertHelpText),
    hasToFlag: /--to\b/.test(convertHelpText),
  };
}

function runCliConvert(cliBin, cliMode, { from, to, inputFile, inputContent, tmpDir }) {
  let actualInputFile = inputFile;
  if (!actualInputFile) {
    const ext = from === 'jenkins-declarative' ? '.Jenkinsfile' : '.yml';
    actualInputFile = path.join(tmpDir, `inline-${Date.now()}-${Math.random().toString(16).slice(2)}${ext}`);
    fs.writeFileSync(actualInputFile, inputContent, 'utf8');
  }

  const args = [];
  if (cliMode.hasConvertSubcommand) {
    args.push('convert');
  }
  args.push(cliMode.hasFromFlag ? '--from' : '--source', from);
  args.push(cliMode.hasToFlag ? '--to' : '--target', to);
  if (cliMode.hasInputFlag) {
    args.push('--input', actualInputFile);
  } else {
    args.push(actualInputFile);
  }
  if (cliMode.hasFormatFlag) {
    args.push('--format', 'json');
  } else if (cliMode.hasJsonFlag) {
    args.push('--json');
  }

  const startedAt = Date.now();
  const proc = spawnSync(cliBin, args, {
    encoding: 'utf8',
    timeout: 15_000,
    maxBuffer: 16 * 1024 * 1024,
  });
  const durationMs = Date.now() - startedAt;

  const stdout = proc.stdout || '';
  const stderr = proc.stderr || '';
  let parsed = null;
  try {
    const trimmed = stdout.trim();
    if (trimmed.startsWith('{')) {
      parsed = JSON.parse(trimmed);
    }
  } catch {
    parsed = null;
  }

  // Fallback if CLI outputs raw YAML instead of JSON envelope
  const outputYaml = parsed
    ? (parsed.output_yaml ?? parsed.yaml ?? '')
    : stdout;
  const diagnostics = parsed && Array.isArray(parsed.diagnostics)
    ? parsed.diagnostics
    : [];
  const readiness = parsed?.readiness ?? null;

  return {
    status: proc.status,
    signal: proc.signal,
    durationMs,
    stdout,
    stderr,
    parsed,
    outputYaml,
    diagnostics,
    readiness,
  };
}

// ---------------------------------------------------------------------------
// Fixture Discovery
// ---------------------------------------------------------------------------

function normalizePlatformDirName(name) {
  const lower = name.toLowerCase();
  if (lower.includes('github') || lower === 'gha') return 'github-actions';
  if (lower.includes('gitlab')) return 'gitlab-ci';
  if (lower.includes('forgejo')) return 'forgejo-actions';
  if (lower.includes('gitea')) return 'gitea-actions';
  if (lower.includes('woodpecker')) return 'woodpecker-ci';
  if (lower.includes('drone')) return 'drone-ci';
  if (lower.includes('jenkins')) return 'jenkins-declarative';
  if (lower.includes('azure') || lower === 'ado') return 'azure-pipelines';
  if (lower.includes('bitbucket') || lower === 'bb') return 'bitbucket-pipelines';
  if (lower.includes('circle') || lower === 'cci') return 'circleci';
  if (lower.includes('tekton') || lower === 'tkn') return 'tekton';
  if (lower.includes('argo')) return 'argo-workflows';
  return null;
}

function walkFiles(dir) {
  const results = [];
  if (!fs.existsSync(dir)) return results;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...walkFiles(full));
    } else if (
      entry.isFile() &&
      (/\.(ya?ml)$/i.test(entry.name) ||
        /\.jenkinsfile$/i.test(entry.name) ||
        entry.name.toLowerCase() === 'jenkinsfile')
    ) {
      results.push(full);
    }
  }
  return results.sort();
}

function isNegativeFixture(filePath) {
  const rel = path.relative(FIXTURES_DIR, filePath).toLowerCase();
  return (
    rel.includes('negative') ||
    rel.includes('secret-literal') ||
    rel.includes('literal-secret') ||
    rel.includes('privileged-secret') ||
    rel.includes('drone-privileged') ||
    rel.includes('argo-privileged') ||
    rel.includes('oidc-secret') ||
    rel.includes('bitbucket-oidc') ||
    rel.includes('alias-bomb') ||
    rel.includes('billion-laughs') ||
    rel.includes('scripted-jenkins') ||
    rel.includes('scripted') ||
    rel.includes('invalid') ||
    rel.includes('cycle') ||
    rel.includes('cyclic') ||
    rel.includes('malformed') ||
    rel.includes('oversize')
  );
}

function inferPlatformFromFixture(filePath) {
  const rel = path.relative(FIXTURES_DIR, filePath);
  const segments = rel.split(path.sep);
  for (const seg of segments) {
    const plat = normalizePlatformDirName(seg);
    if (plat) return plat;
  }
  // Inspect content fallback
  const content = fs.readFileSync(filePath, 'utf8');
  if (/^\s*pipeline\s*\{/m.test(content) || /^\s*node\s*(?:\([^)]*\))?\s*\{/m.test(content)) {
    return 'jenkins-declarative';
  }
  if (/^\s*apiVersion:\s*['"]?tekton\.dev\//m.test(content)) {
    return 'tekton';
  }
  if (/^\s*apiVersion:\s*['"]?argoproj\.io\//m.test(content)) {
    return 'argo-workflows';
  }
  if (
    /^\s*version:\s*['"]?2(?:\.\d+)?['"]?\s*$/m.test(content) &&
    (/^\s*workflows:\s*$/m.test(content) || /^\s*jobs:\s*$/m.test(content))
  ) {
    return 'circleci';
  }
  if (/^\s*kind:\s*['"]?pipeline['"]?\s*$/m.test(content)) {
    return 'drone-ci';
  }
  if (/^\s*pipelines:\s*$/m.test(content)) {
    return 'bitbucket-pipelines';
  }
  if (
    /^\s*vmImage:\s*/m.test(content) ||
    /^\s*pool:\s*/m.test(content) ||
    /^\s*-\s*task:\s*\S+@\d+/m.test(content) ||
    (/^\s*trigger:\s*/m.test(content) &&
      (/^\s*stages:\s*$/m.test(content) ||
        /^\s*jobs:\s*$/m.test(content) ||
        /^\s*steps:\s*$/m.test(content)))
  ) {
    return 'azure-pipelines';
  }
  if (/^\s*steps:\s*$/m.test(content) && /^\s*when:\s*$/m.test(content)) {
    return 'woodpecker-ci';
  }
  if (/^\s*stages:\s*$/m.test(content) || /^\s*script:\s*$/m.test(content)) {
    return 'gitlab-ci';
  }
  if (/\.gitea\/workflows|gitea\./i.test(content) && /^\s*jobs:\s*$/m.test(content)) {
    return 'gitea-actions';
  }
  if (/^\s*jobs:\s*$/m.test(content) && /^\s*on:\s*/m.test(content)) {
    return 'github-actions';
  }
  return null;
}

function discoverFixtures() {
  const goldenByPlatform = {
    'github-actions': [],
    'gitlab-ci': [],
    'forgejo-actions': [],
    'gitea-actions': [],
    'woodpecker-ci': [],
    'drone-ci': [],
    'jenkins-declarative': [],
    'azure-pipelines': [],
    'bitbucket-pipelines': [],
    circleci: [],
    tekton: [],
    'argo-workflows': [],
  };
  const negativeFiles = [];

  for (const file of walkFiles(FIXTURES_DIR)) {
    if (isNegativeFixture(file)) {
      negativeFiles.push(file);
      continue;
    }
    const plat = inferPlatformFromFixture(file);
    if (plat && goldenByPlatform[plat]) {
      goldenByPlatform[plat].push(file);
    }
  }

  return { goldenByPlatform, negativeFiles };
}

// ---------------------------------------------------------------------------
// Native Linters
// ---------------------------------------------------------------------------

function createGitLabValidator() {
  if (!fs.existsSync(GITLAB_SCHEMA_PATH)) {
    throw new Error(`Missing GitLab CI JSON Schema at ${GITLAB_SCHEMA_PATH}`);
  }
  const ajv = new Ajv({ allErrors: true, strict: false, allowUnionTypes: true });
  addFormats(ajv);
  const schema = JSON.parse(fs.readFileSync(GITLAB_SCHEMA_PATH, 'utf8'));
  return ajv.compile(schema);
}

function validateWithActionlint(yamlText, targetPlatform, tmpDir, tag) {
  const wfDir = path.join(tmpDir, `al-${tag}`, '.github', 'workflows');
  fs.mkdirSync(wfDir, { recursive: true });
  const wfFile = path.join(wfDir, 'converted.yml');
  fs.writeFileSync(wfFile, yamlText, 'utf8');

  const proc = spawnSync(ACTIONLINT_BIN, ['-format', '{{json .}}', wfFile], {
    encoding: 'utf8',
    timeout: 15_000,
  });

  let findings = [];
  try {
    const out = (proc.stdout || '').trim();
    if (out) findings = JSON.parse(out);
  } catch {
    return {
      ok: false,
      errors: [`actionlint produced non-JSON output (rc=${proc.status}): ${proc.stdout} ${proc.stderr}`],
      notes: [],
    };
  }

  const errors = [];
  const notes = [];
  for (const f of findings) {
    // Forgejo Actions and Gitea Actions (act_runner) frequently use self-hosted runner labels
    // (e.g., `docker`, `ubuntu-24.04`) that may not match GitHub's built-in runner label list.
    if (
      (targetPlatform === 'forgejo-actions' || targetPlatform === 'gitea-actions') &&
      f.kind === 'runner-label'
    ) {
      notes.push(`${targetPlatform} runner-label note (line ${f.line}): ${f.message}`);
      continue;
    }
    errors.push(`[${f.kind}] line ${f.line}:${f.column} — ${f.message}`);
  }

  return { ok: errors.length === 0, errors, notes };
}

function validateWithWoodpeckerLint(yamlText, tmpDir, tag) {
  const wpFile = path.join(tmpDir, `wp-${tag}.woodpecker.yml`);
  fs.writeFileSync(wpFile, yamlText, 'utf8');

  const proc = spawnSync(WOODPECKER_BIN, ['lint', wpFile], {
    encoding: 'utf8',
    timeout: 15_000,
  });

  if (proc.status === 0) {
    return { ok: true, errors: [], notes: [] };
  }
  const combined = `${proc.stdout || ''}\n${proc.stderr || ''}`.trim();
  return {
    ok: false,
    errors: [combined || `woodpecker-cli lint exited with code ${proc.status}`],
    notes: [],
  };
}

function validateWithGitLabSchema(yamlText, validateGitLab) {
  let doc;
  try {
    doc = yaml.load(yamlText);
  } catch (err) {
    return { ok: false, errors: [`YAML parse error: ${err.message}`], notes: [] };
  }

  if (!doc || typeof doc !== 'object' || Array.isArray(doc)) {
    return { ok: false, errors: ['GitLab CI YAML root must be a mapping object'], notes: [] };
  }

  const valid = validateGitLab(doc);
  if (valid) {
    return { ok: true, errors: [], notes: [] };
  }

  const errors = (validateGitLab.errors || []).slice(0, 10).map(
    (e) => `${e.instancePath || '/'} ${e.message} (${JSON.stringify(e.params)})`
  );
  return { ok: false, errors, notes: [] };
}

function scanJenkinsGroovy(text) {
  const errors = [];
  const stack = [];
  const pairs = { '{': '}', '(': ')', '[': ']' };
  const closers = new Set(['}', ')', ']']);

  let codeOnly = '';
  let noComments = '';
  let line = 1;
  let i = 0;
  const n = text.length;

  while (i < n) {
    const ch = text[i];
    const next = i + 1 < n ? text[i + 1] : '';
    const next2 = i + 2 < n ? text[i + 2] : '';

    // Single-line comment // ...
    if (ch === '/' && next === '/') {
      i += 2;
      while (i < n && text[i] !== '\n') {
        i += 1;
      }
      continue;
    }

    // Block comment /* ... */
    if (ch === '/' && next === '*') {
      const startLine = line;
      i += 2;
      let closed = false;
      while (i < n) {
        if (text[i] === '\n') {
          line += 1;
          codeOnly += '\n';
          noComments += '\n';
        }
        if (text[i] === '*' && i + 1 < n && text[i + 1] === '/') {
          i += 2;
          closed = true;
          break;
        }
        i += 1;
      }
      if (!closed) {
        errors.push(`Unclosed block comment starting at line ${startLine}`);
      }
      continue;
    }

    // Triple-quoted strings '''...''' or """..."""
    if ((ch === "'" && next === "'" && next2 === "'") || (ch === '"' && next === '"' && next2 === '"')) {
      const quote = ch;
      const startLine = line;
      noComments += quote + quote + quote;
      codeOnly += quote + quote;
      i += 3;
      let closed = false;
      while (i < n) {
        if (text[i] === '\\' && i + 1 < n) {
          noComments += text[i] + text[i + 1];
          if (text[i + 1] === '\n') {
            line += 1;
            codeOnly += '\n';
          }
          i += 2;
          continue;
        }
        if (text[i] === quote && i + 2 < n && text[i + 1] === quote && text[i + 2] === quote) {
          noComments += quote + quote + quote;
          i += 3;
          closed = true;
          break;
        }
        if (text[i] === '\n') {
          line += 1;
          codeOnly += '\n';
        }
        noComments += text[i];
        i += 1;
      }
      if (!closed) {
        errors.push(`Unclosed triple-quoted string (${quote}${quote}${quote}) starting at line ${startLine}`);
      }
      continue;
    }

    // Single-line string '...' or "..."
    if (ch === "'" || ch === '"') {
      const quote = ch;
      const startLine = line;
      noComments += quote;
      codeOnly += quote + quote;
      i += 1;
      let closed = false;
      while (i < n) {
        if (text[i] === '\\' && i + 1 < n) {
          noComments += text[i] + text[i + 1];
          if (text[i + 1] === '\n') {
            line += 1;
            codeOnly += '\n';
          }
          i += 2;
          continue;
        }
        if (text[i] === '\n') {
          errors.push(`Unclosed string literal (${quote}) at line ${startLine}`);
          line += 1;
          codeOnly += '\n';
          noComments += '\n';
          i += 1;
          closed = true;
          break;
        }
        if (text[i] === quote) {
          noComments += quote;
          i += 1;
          closed = true;
          break;
        }
        noComments += text[i];
        i += 1;
      }
      if (!closed) {
        errors.push(`Unclosed string literal (${quote}) starting at line ${startLine}`);
      }
      continue;
    }

    if (ch === '\n') {
      line += 1;
    }

    if (pairs[ch]) {
      stack.push({ ch, expected: pairs[ch], line });
    } else if (closers.has(ch)) {
      if (stack.length === 0) {
        errors.push(`Unexpected closing '${ch}' at line ${line}`);
      } else {
        const top = stack.pop();
        if (top.expected !== ch) {
          errors.push(
            `Mismatched delimiter at line ${line}: expected '${top.expected}' (for '${top.ch}' at line ${top.line}), found '${ch}'`
          );
        }
      }
    }

    codeOnly += ch;
    noComments += ch;
    i += 1;
  }

  for (const unclosed of stack) {
    errors.push(`Unclosed '${unclosed.ch}' opened at line ${unclosed.line}`);
  }

  return { errors, codeOnly, noComments };
}

function validateJenkinsDeclarative(text) {
  if (!text || !text.trim()) {
    return { ok: false, errors: ['Empty Jenkinsfile output'], notes: [] };
  }

  const { errors, codeOnly } = scanJenkinsGroovy(text);

  if (!/(?:^|\n)\s*pipeline\s*\{/.test(codeOnly)) {
    errors.push("Missing top-level 'pipeline {' block in Declarative Jenkinsfile");
  }
  if (!/\bagent\b/.test(codeOnly)) {
    errors.push("Missing required 'agent' directive in Declarative Jenkinsfile");
  }
  if (!/\bstages\s*\{/.test(codeOnly)) {
    errors.push("Missing required 'stages {' block in Declarative Jenkinsfile");
  }
  if (!/\bstage\s*\(/.test(codeOnly)) {
    errors.push("Declarative Jenkinsfile 'stages' block must declare at least one stage(...)");
  }

  return { ok: errors.length === 0, errors, notes: [] };
}

// ---------------------------------------------------------------------------
// Drone CI 1.x Static Schema & DAG Validator
// ---------------------------------------------------------------------------

const VALID_DRONE_TYPES = new Set([
  'docker',
  'exec',
  'kubernetes',
  'ssh',
  'digitalocean',
  'aws',
  'vm',
]);

const VALID_DRONE_TRIGGER_KEYS = new Set([
  'branch',
  'cron',
  'event',
  'instance',
  'ref',
  'repo',
  'status',
  'target',
  'paths',
  'action',
  'author',
]);

const VALID_DRONE_WHEN_KEYS = new Set([
  'branch',
  'cron',
  'event',
  'instance',
  'ref',
  'repo',
  'status',
  'target',
  'paths',
  'evaluate',
  'action',
]);

const VALID_DRONE_FAILURE = new Set(['ignore', 'always']);
const VALID_DRONE_PULL = new Set(['default', 'always', 'never', 'if-not-exists']);

function isPlainObject(v) {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}

function validateDroneFromSecret(obj, loc, errors) {
  if (typeof obj.from_secret !== 'string' || !obj.from_secret.trim()) {
    errors.push(`${loc}: from_secret must be a non-empty string`);
  }
  const extraKeys = Object.keys(obj).filter((k) => k !== 'from_secret');
  if (extraKeys.length > 0) {
    errors.push(`${loc}: from_secret object has unexpected extra keys: ${extraKeys.join(', ')}`);
  }
}

function validateDroneCondition(val, loc, errors) {
  if (typeof val === 'string') {
    if (!val.trim()) errors.push(`${loc}: condition string must be non-empty`);
    return;
  }
  if (Array.isArray(val)) {
    for (let i = 0; i < val.length; i += 1) {
      if (typeof val[i] !== 'string' || !val[i].trim()) {
        errors.push(`${loc}[${i}]: condition list entry must be a non-empty string`);
      }
    }
    return;
  }
  if (isPlainObject(val)) {
    for (const [k, v] of Object.entries(val)) {
      if (k !== 'include' && k !== 'exclude') {
        errors.push(`${loc}.${k}: invalid condition sub-key (expected 'include' or 'exclude')`);
        continue;
      }
      if (typeof v === 'string') {
        if (!v.trim()) errors.push(`${loc}.${k}: must be non-empty`);
      } else if (Array.isArray(v)) {
        for (let i = 0; i < v.length; i += 1) {
          if (typeof v[i] !== 'string' || !v[i].trim()) {
            errors.push(`${loc}.${k}[${i}]: must be a non-empty string`);
          }
        }
      } else {
        errors.push(`${loc}.${k}: expected string or string array`);
      }
    }
    return;
  }
  errors.push(`${loc}: invalid condition value type`);
}

function validateDroneEnvironment(envObj, loc, errors) {
  if (!isPlainObject(envObj)) {
    errors.push(`${loc}: environment must be a key-value mapping`);
    return;
  }
  for (const [k, v] of Object.entries(envObj)) {
    if (!k.trim()) {
      errors.push(`${loc}: environment key must be non-empty`);
      continue;
    }
    if (isPlainObject(v)) {
      if (!('from_secret' in v)) {
        errors.push(`${loc}.${k}: object value must specify 'from_secret'`);
      } else {
        validateDroneFromSecret(v, `${loc}.${k}`, errors);
      }
    } else if (v !== null && !['string', 'number', 'boolean'].includes(typeof v)) {
      errors.push(`${loc}.${k}: environment value must be scalar or { from_secret: ... }`);
    }
  }
}

function validateDroneSettingsRecursive(val, loc, errors) {
  if (isPlainObject(val)) {
    if ('from_secret' in val) {
      validateDroneFromSecret(val, loc, errors);
      return;
    }
    for (const [k, v] of Object.entries(val)) {
      validateDroneSettingsRecursive(v, `${loc}.${k}`, errors);
    }
  } else if (Array.isArray(val)) {
    for (let i = 0; i < val.length; i += 1) {
      validateDroneSettingsRecursive(val[i], `${loc}[${i}]`, errors);
    }
  }
}

function validateDroneCi(yamlStr) {
  if (!yamlStr || !yamlStr.trim()) {
    return { ok: false, errors: ['Empty Drone CI YAML output'], notes: [] };
  }

  let docs;
  try {
    docs = yaml.loadAll(yamlStr).filter((d) => d !== null && d !== undefined);
  } catch (err) {
    return { ok: false, errors: [`Drone CI YAML parse error: ${err.message}`], notes: [] };
  }

  if (docs.length === 0) {
    return { ok: false, errors: ['Drone CI YAML contains no documents'], notes: [] };
  }

  const errors = [];
  const notes = [];
  let pipelineDocs = 0;

  for (let dIdx = 0; dIdx < docs.length; dIdx += 1) {
    const doc = docs[dIdx];
    const docPrefix = docs.length > 1 ? `doc[${dIdx}]` : 'root';

    if (!isPlainObject(doc)) {
      errors.push(`${docPrefix}: Drone CI document root must be a YAML mapping`);
      continue;
    }

    if (doc.kind === 'secret' || doc.kind === 'signature') {
      continue;
    }

    if (doc.kind !== 'pipeline') {
      errors.push(`${docPrefix}: expected kind === 'pipeline', got '${String(doc.kind)}'`);
      continue;
    }

    pipelineDocs += 1;

    if (typeof doc.type !== 'string' || !VALID_DRONE_TYPES.has(doc.type)) {
      errors.push(
        `${docPrefix}: invalid pipeline type '${String(doc.type)}' (expected one of: ${[...VALID_DRONE_TYPES].join(', ')})`
      );
    }

    if (typeof doc.name !== 'string' || !doc.name.trim()) {
      errors.push(`${docPrefix}: pipeline missing required non-empty 'name'`);
    }

    if (doc.trigger !== undefined) {
      if (!isPlainObject(doc.trigger)) {
        errors.push(`${docPrefix}.trigger: must be a mapping`);
      } else {
        for (const [tk, tv] of Object.entries(doc.trigger)) {
          if (!VALID_DRONE_TRIGGER_KEYS.has(tk)) {
            errors.push(`${docPrefix}.trigger.${tk}: unknown Drone CI trigger key`);
          } else {
            validateDroneCondition(tv, `${docPrefix}.trigger.${tk}`, errors);
          }
        }
      }
    }

    if (doc.services !== undefined) {
      if (!Array.isArray(doc.services)) {
        errors.push(`${docPrefix}.services: must be an array`);
      } else {
        const svcNames = new Set();
        for (let sIdx = 0; sIdx < doc.services.length; sIdx += 1) {
          const svc = doc.services[sIdx];
          const svcLoc = `${docPrefix}.services[${sIdx}]`;
          if (!isPlainObject(svc)) {
            errors.push(`${svcLoc}: service entry must be an object`);
            continue;
          }
          if (typeof svc.name !== 'string' || !svc.name.trim()) {
            errors.push(`${svcLoc}: service missing non-empty 'name'`);
          } else if (svcNames.has(svc.name)) {
            errors.push(`${svcLoc}: duplicate service name '${svc.name}'`);
          } else {
            svcNames.add(svc.name);
          }
          if (typeof svc.image !== 'string' || !svc.image.trim()) {
            errors.push(`${svcLoc}: service missing non-empty 'image'`);
          }
          if (svc.environment !== undefined) {
            validateDroneEnvironment(svc.environment, `${svcLoc}.environment`, errors);
          }
          if (svc.commands !== undefined) {
            if (!Array.isArray(svc.commands) || svc.commands.some((c) => typeof c !== 'string' || !c.trim())) {
              errors.push(`${svcLoc}.commands: must be an array of non-empty strings`);
            }
          }
          if (svc.privileged !== undefined && typeof svc.privileged !== 'boolean') {
            errors.push(`${svcLoc}.privileged: must be a boolean`);
          }
        }
      }
    }

    if (!Array.isArray(doc.steps) || doc.steps.length === 0) {
      errors.push(`${docPrefix}: pipeline must define a non-empty 'steps' array`);
      continue;
    }

    const stepNames = new Set();
    const nodes = [];
    const edges = new Map();

    for (let i = 0; i < doc.steps.length; i += 1) {
      const step = doc.steps[i];
      const stepLoc = `${docPrefix}.steps[${i}]`;
      if (!isPlainObject(step)) {
        errors.push(`${stepLoc}: step entry must be an object`);
        continue;
      }

      if (typeof step.name !== 'string' || !step.name.trim()) {
        errors.push(`${stepLoc}: step missing non-empty 'name'`);
        continue;
      }
      if (stepNames.has(step.name)) {
        errors.push(`${stepLoc}: duplicate step name '${step.name}'`);
      } else {
        stepNames.add(step.name);
        nodes.push(step.name);
      }

      if (
        (doc.type === 'docker' || doc.type === 'kubernetes') &&
        (typeof step.image !== 'string' || !step.image.trim())
      ) {
        errors.push(`${stepLoc} ('${step.name}'): missing required non-empty 'image' for ${doc.type} pipeline`);
      }

      if (step.commands !== undefined) {
        if (!Array.isArray(step.commands) || step.commands.some((c) => typeof c !== 'string' || !c.trim())) {
          errors.push(`${stepLoc} ('${step.name}').commands: must be an array of non-empty strings`);
        }
      }

      if (step.settings !== undefined) {
        if (!isPlainObject(step.settings)) {
          errors.push(`${stepLoc} ('${step.name}').settings: must be a mapping`);
        } else {
          validateDroneSettingsRecursive(step.settings, `${stepLoc} ('${step.name}').settings`, errors);
        }
      }

      if (step.environment !== undefined) {
        validateDroneEnvironment(step.environment, `${stepLoc} ('${step.name}').environment`, errors);
      }

      const deps = [];
      if (step.depends_on !== undefined) {
        if (!Array.isArray(step.depends_on)) {
          errors.push(`${stepLoc} ('${step.name}').depends_on: must be an array of step names`);
        } else {
          for (let j = 0; j < step.depends_on.length; j += 1) {
            if (typeof step.depends_on[j] !== 'string' || !step.depends_on[j].trim()) {
              errors.push(`${stepLoc} ('${step.name}').depends_on[${j}]: must be a non-empty string`);
            } else {
              deps.push(step.depends_on[j]);
            }
          }
        }
      }
      edges.set(step.name, deps);

      if (step.when !== undefined) {
        if (!isPlainObject(step.when)) {
          errors.push(`${stepLoc} ('${step.name}').when: must be a mapping`);
        } else {
          for (const [wk, wv] of Object.entries(step.when)) {
            if (!VALID_DRONE_WHEN_KEYS.has(wk)) {
              errors.push(`${stepLoc} ('${step.name}').when.${wk}: unknown Drone CI when key`);
            } else if (wk === 'evaluate') {
              if (typeof wv !== 'string' || !wv.trim()) {
                errors.push(`${stepLoc} ('${step.name}').when.evaluate: must be a non-empty string`);
              }
            } else {
              validateDroneCondition(wv, `${stepLoc} ('${step.name}').when.${wk}`, errors);
            }
          }
        }
      }

      if (step.failure !== undefined && (typeof step.failure !== 'string' || !VALID_DRONE_FAILURE.has(step.failure))) {
        errors.push(`${stepLoc} ('${step.name}').failure: invalid value '${String(step.failure)}' (expected 'ignore' or 'always')`);
      }

      if (step.privileged !== undefined && typeof step.privileged !== 'boolean') {
        errors.push(`${stepLoc} ('${step.name}').privileged: must be a boolean`);
      }

      if (step.detach !== undefined && typeof step.detach !== 'boolean') {
        errors.push(`${stepLoc} ('${step.name}').detach: must be a boolean`);
      }

      if (step.pull !== undefined && (typeof step.pull !== 'string' || !VALID_DRONE_PULL.has(step.pull))) {
        errors.push(`${stepLoc} ('${step.name}').pull: invalid pull policy '${String(step.pull)}'`);
      }
    }

    if (nodes.length > 0) {
      const topo = topoSortCheck(nodes, edges);
      if (!topo.ok) {
        errors.push(`${docPrefix}: ${topo.error}`);
      }
    }
  }

  if (pipelineDocs === 0) {
    errors.push("Drone CI YAML must contain at least one document with kind: 'pipeline'");
  }

  return { ok: errors.length === 0, errors, notes };
}

// ---------------------------------------------------------------------------
// Azure DevOps Pipelines Static Schema & DAG Validator
// ---------------------------------------------------------------------------

const VALID_AZURE_STEP_KEYS = [
  'script',
  'bash',
  'pwsh',
  'powershell',
  'task',
  'checkout',
  'template',
  'download',
  'downloadBuild',
  'publish',
  'getPackage',
  'reviewApp',
];

function parseAzureDependsOn(raw, loc, errors) {
  if (raw === undefined || raw === null) {
    return { explicit: false, deps: [] };
  }
  if (typeof raw === 'string') {
    const trimmed = raw.trim();
    return { explicit: true, deps: trimmed ? [trimmed] : [] };
  }
  if (Array.isArray(raw)) {
    const deps = [];
    for (let i = 0; i < raw.length; i += 1) {
      if (typeof raw[i] !== 'string' || !raw[i].trim()) {
        errors.push(`${loc}.dependsOn[${i}]: must be a non-empty string`);
      } else {
        deps.push(raw[i].trim());
      }
    }
    return { explicit: true, deps };
  }
  errors.push(`${loc}.dependsOn: must be a string or array of strings`);
  return { explicit: true, deps: [] };
}

function validateAzureSteps(steps, loc, errors) {
  if (!Array.isArray(steps) || steps.length === 0) {
    errors.push(`${loc}: steps must be a non-empty array`);
    return;
  }
  for (let i = 0; i < steps.length; i += 1) {
    const step = steps[i];
    const stepLoc = `${loc}[${i}]`;
    if (!isPlainObject(step)) {
      errors.push(`${stepLoc}: step must be a YAML mapping`);
      continue;
    }
    const matchedKey = VALID_AZURE_STEP_KEYS.find((k) => step[k] !== undefined);
    if (!matchedKey) {
      errors.push(
        `${stepLoc}: step must define one of ${VALID_AZURE_STEP_KEYS.join(', ')}`
      );
      continue;
    }
    if (
      ['script', 'bash', 'pwsh', 'powershell', 'task', 'checkout', 'template'].includes(matchedKey) &&
      (typeof step[matchedKey] !== 'string' || !step[matchedKey].trim())
    ) {
      errors.push(`${stepLoc}.${matchedKey}: must be a non-empty string`);
    }
  }
}

function extractAzureDeploymentSteps(strategy) {
  if (!isPlainObject(strategy)) return [];
  const collected = [];
  for (const mode of ['runOnce', 'rolling', 'canary']) {
    const block = strategy[mode];
    if (!isPlainObject(block)) continue;
    for (const hook of ['preDeploy', 'deploy', 'routeTraffic', 'postRouteTraffic']) {
      if (isPlainObject(block[hook]) && Array.isArray(block[hook].steps)) {
        collected.push({ loc: `strategy.${mode}.${hook}.steps`, steps: block[hook].steps });
      }
    }
  }
  return collected;
}

function validateAzureJobs(jobs, loc, errors) {
  if (!Array.isArray(jobs) || jobs.length === 0) {
    errors.push(`${loc}: jobs must be a non-empty array`);
    return;
  }

  const jobNames = new Set();
  const jobNodes = [];
  const jobEdges = new Map();

  for (let i = 0; i < jobs.length; i += 1) {
    const entry = jobs[i];
    const jobLoc = `${loc}[${i}]`;
    if (!isPlainObject(entry)) {
      errors.push(`${jobLoc}: job entry must be a YAML mapping`);
      continue;
    }

    if (typeof entry.template === 'string' && entry.template.trim()) {
      continue;
    }

    const isDeployment = entry.deployment !== undefined;
    const rawId = isDeployment ? entry.deployment : entry.job;
    if (typeof rawId !== 'string' || !rawId.trim()) {
      errors.push(`${jobLoc}: job must define non-empty 'job', 'deployment', or 'template'`);
      continue;
    }

    const jobId = rawId.trim();
    if (jobNames.has(jobId)) {
      errors.push(`${jobLoc}: duplicate job identifier '${jobId}'`);
    } else {
      jobNames.add(jobId);
      jobNodes.push(jobId);
    }

    const { deps } = parseAzureDependsOn(entry.dependsOn, `${jobLoc} ('${jobId}')`, errors);
    jobEdges.set(jobId, deps);

    if (isDeployment) {
      const envValid =
        (typeof entry.environment === 'string' && entry.environment.trim().length > 0) ||
        (isPlainObject(entry.environment) &&
          typeof entry.environment.name === 'string' &&
          entry.environment.name.trim().length > 0);
      if (!envValid) {
        errors.push(`${jobLoc} ('${jobId}'): deployment job must define a non-empty 'environment'`);
      }
      const deployStepSets = extractAzureDeploymentSteps(entry.strategy);
      if (deployStepSets.length === 0) {
        errors.push(
          `${jobLoc} ('${jobId}'): deployment job missing strategy.(runOnce|rolling|canary).deploy.steps`
        );
      } else {
        for (const s of deployStepSets) {
          validateAzureSteps(s.steps, `${jobLoc} ('${jobId}').${s.loc}`, errors);
        }
      }
    } else {
      validateAzureSteps(entry.steps, `${jobLoc} ('${jobId}').steps`, errors);
    }
  }

  if (jobNodes.length > 0) {
    const topo = topoSortCheck(jobNodes, jobEdges);
    if (!topo.ok) {
      errors.push(`${loc}: ${topo.error}`);
    }
  }
}

function validateAzurePipelines(yamlStr) {
  if (!yamlStr || !yamlStr.trim()) {
    return { ok: false, errors: ['Empty Azure DevOps Pipelines YAML output'], notes: [] };
  }

  let doc;
  try {
    doc = yaml.load(yamlStr);
  } catch (err) {
    return { ok: false, errors: [`Azure Pipelines YAML parse error: ${err.message}`], notes: [] };
  }

  if (!isPlainObject(doc)) {
    return { ok: false, errors: ['Azure Pipelines YAML root must be a mapping object'], notes: [] };
  }

  const errors = [];
  const notes = [];

  const literals = extractSyntheticLiterals(yamlStr);
  if (literals.length > 0) {
    errors.push(`Azure Pipelines output contains ${literals.length} unredacted literal secret(s)`);
  }

  const hasStages = doc.stages !== undefined;
  const hasJobs = doc.jobs !== undefined;
  const hasSteps = doc.steps !== undefined;

  if (!hasStages && !hasJobs && !hasSteps) {
    errors.push("Azure Pipelines YAML must define top-level 'stages', 'jobs', or 'steps'");
    return { ok: false, errors, notes };
  }

  if (hasStages) {
    if (!Array.isArray(doc.stages) || doc.stages.length === 0) {
      errors.push("Azure Pipelines 'stages' must be a non-empty array");
    } else {
      const stageNames = new Set();
      const stageNodes = [];
      const stageEdges = new Map();

      for (let i = 0; i < doc.stages.length; i += 1) {
        const st = doc.stages[i];
        const stLoc = `stages[${i}]`;
        if (!isPlainObject(st)) {
          errors.push(`${stLoc}: stage entry must be a YAML mapping`);
          continue;
        }
        if (typeof st.template === 'string' && st.template.trim()) {
          continue;
        }
        if (typeof st.stage !== 'string' || !st.stage.trim()) {
          errors.push(`${stLoc}: stage missing non-empty 'stage' identifier`);
          continue;
        }
        const stageId = st.stage.trim();
        if (stageNames.has(stageId)) {
          errors.push(`${stLoc}: duplicate stage name '${stageId}'`);
        } else {
          stageNames.add(stageId);
          stageNodes.push(stageId);
        }

        const { deps } = parseAzureDependsOn(st.dependsOn, `${stLoc} ('${stageId}')`, errors);
        stageEdges.set(stageId, deps);
        validateAzureJobs(st.jobs, `${stLoc} ('${stageId}').jobs`, errors);
      }

      if (stageNodes.length > 0) {
        const topo = topoSortCheck(stageNodes, stageEdges);
        if (!topo.ok) {
          errors.push(`stages DAG: ${topo.error}`);
        }
      }
    }
  } else if (hasJobs) {
    validateAzureJobs(doc.jobs, 'jobs', errors);
  } else if (hasSteps) {
    validateAzureSteps(doc.steps, 'steps', errors);
  }

  return { ok: errors.length === 0, errors, notes };
}

// ---------------------------------------------------------------------------
// Bitbucket Pipelines Static Schema & DAG Validator
// ---------------------------------------------------------------------------

const BITBUCKET_BUILTIN_CACHES = new Set([
  'composer',
  'dotnetcore',
  'gradle',
  'ivy2',
  'maven',
  'node',
  'pip',
  'sbt',
  'docker',
]);

const BITBUCKET_VALID_TRIGGERS = new Set(['automatic', 'manual']);

function validateBitbucketStep(step, loc, definedServices, definedCaches, errors) {
  if (!isPlainObject(step)) {
    errors.push(`${loc}: step must be a YAML mapping`);
    return;
  }

  if (!Array.isArray(step.script) || step.script.length === 0) {
    errors.push(`${loc}: step must define a non-empty 'script' array`);
  } else {
    for (let i = 0; i < step.script.length; i += 1) {
      const cmd = step.script[i];
      const validStr = typeof cmd === 'string' && cmd.trim().length > 0;
      const validPipe = isPlainObject(cmd) && typeof cmd.pipe === 'string' && cmd.pipe.trim().length > 0;
      if (!validStr && !validPipe) {
        errors.push(`${loc}.script[${i}]: must be a non-empty string or { pipe: '...' } object`);
      }
    }
  }

  if (step.services !== undefined) {
    if (!Array.isArray(step.services)) {
      errors.push(`${loc}.services: must be an array of service names`);
    } else {
      for (let i = 0; i < step.services.length; i += 1) {
        const svc = step.services[i];
        if (typeof svc !== 'string' || !svc.trim()) {
          errors.push(`${loc}.services[${i}]: must be a non-empty string`);
        } else if (!definedServices.has(svc.trim())) {
          errors.push(
            `${loc}.services[${i}]: references undefined service '${svc.trim()}' (must be 'docker' or declared under definitions.services)`
          );
        }
      }
    }
  }

  if (step.caches !== undefined) {
    if (!Array.isArray(step.caches)) {
      errors.push(`${loc}.caches: must be an array of cache names`);
    } else {
      for (let i = 0; i < step.caches.length; i += 1) {
        const cache = step.caches[i];
        if (typeof cache !== 'string' || !cache.trim()) {
          errors.push(`${loc}.caches[${i}]: must be a non-empty string`);
        } else if (!definedCaches.has(cache.trim())) {
          errors.push(
            `${loc}.caches[${i}]: references undefined cache '${cache.trim()}' (must be built-in or declared under definitions.caches)`
          );
        }
      }
    }
  }

  if (step.artifacts !== undefined) {
    const validArr =
      Array.isArray(step.artifacts) &&
      step.artifacts.every((a) => typeof a === 'string' && a.trim().length > 0);
    const validObj =
      isPlainObject(step.artifacts) &&
      Array.isArray(step.artifacts.paths) &&
      step.artifacts.paths.every((a) => typeof a === 'string' && a.trim().length > 0);
    if (!validArr && !validObj) {
      errors.push(`${loc}.artifacts: must be an array of path strings or { paths: [...] }`);
    }
  }

  if (step.trigger !== undefined && (typeof step.trigger !== 'string' || !BITBUCKET_VALID_TRIGGERS.has(step.trigger))) {
    errors.push(`${loc}.trigger: invalid value '${String(step.trigger)}' (expected 'automatic' or 'manual')`);
  }

  if (step.oidc !== undefined && typeof step.oidc !== 'boolean') {
    errors.push(`${loc}.oidc: must be a boolean`);
  }
}

function validateBitbucketPipelineList(items, loc, definedServices, definedCaches, errors) {
  if (!Array.isArray(items) || items.length === 0) {
    errors.push(`${loc}: pipeline step list must be a non-empty array`);
    return;
  }

  for (let i = 0; i < items.length; i += 1) {
    const item = items[i];
    const itemLoc = `${loc}[${i}]`;
    if (!isPlainObject(item)) {
      errors.push(`${itemLoc}: pipeline entry must be a YAML mapping`);
      continue;
    }

    if (item.step !== undefined) {
      validateBitbucketStep(item.step, `${itemLoc}.step`, definedServices, definedCaches, errors);
    } else if (item.parallel !== undefined) {
      const parallelList = Array.isArray(item.parallel)
        ? item.parallel
        : isPlainObject(item.parallel) && Array.isArray(item.parallel.steps)
          ? item.parallel.steps
          : null;
      if (!parallelList || parallelList.length === 0) {
        errors.push(`${itemLoc}.parallel: must be a non-empty array of steps or { steps: [...] }`);
      } else {
        for (let j = 0; j < parallelList.length; j += 1) {
          const pItem = parallelList[j];
          const pLoc = `${itemLoc}.parallel[${j}]`;
          if (isPlainObject(pItem) && pItem.step !== undefined) {
            validateBitbucketStep(pItem.step, `${pLoc}.step`, definedServices, definedCaches, errors);
          } else if (isPlainObject(pItem) && isPlainObject(pItem.stage) && Array.isArray(pItem.stage.steps)) {
            validateBitbucketPipelineList(
              pItem.stage.steps,
              `${pLoc}.stage.steps`,
              definedServices,
              definedCaches,
              errors
            );
          } else {
            errors.push(`${pLoc}: parallel entry must define 'step' or 'stage'`);
          }
        }
      }
    } else if (item.stage !== undefined) {
      if (!isPlainObject(item.stage) || !Array.isArray(item.stage.steps) || item.stage.steps.length === 0) {
        errors.push(`${itemLoc}.stage: must define a non-empty 'steps' array`);
      } else {
        validateBitbucketPipelineList(
          item.stage.steps,
          `${itemLoc}.stage.steps`,
          definedServices,
          definedCaches,
          errors
        );
      }
    } else {
      errors.push(`${itemLoc}: pipeline item must define 'step', 'parallel', or 'stage'`);
    }
  }
}

function validateBitbucketPipelines(yamlStr) {
  if (!yamlStr || !yamlStr.trim()) {
    return { ok: false, errors: ['Empty Bitbucket Pipelines YAML output'], notes: [] };
  }

  let doc;
  try {
    doc = yaml.load(yamlStr);
  } catch (err) {
    return { ok: false, errors: [`Bitbucket Pipelines YAML parse error: ${err.message}`], notes: [] };
  }

  if (!isPlainObject(doc)) {
    return { ok: false, errors: ['Bitbucket Pipelines YAML root must be a mapping object'], notes: [] };
  }

  const errors = [];
  const notes = [];

  const literals = extractSyntheticLiterals(yamlStr);
  if (literals.length > 0) {
    errors.push(`Bitbucket Pipelines output contains ${literals.length} unredacted literal secret(s)`);
  }

  const definedServices = new Set(['docker']);
  const definedCaches = new Set(BITBUCKET_BUILTIN_CACHES);

  if (doc.definitions !== undefined) {
    if (!isPlainObject(doc.definitions)) {
      errors.push('definitions: must be a YAML mapping');
    } else {
      if (doc.definitions.services !== undefined) {
        if (!isPlainObject(doc.definitions.services)) {
          errors.push('definitions.services: must be a YAML mapping');
        } else {
          for (const [svcName, svcDef] of Object.entries(doc.definitions.services)) {
            definedServices.add(svcName);
            if (!isPlainObject(svcDef)) {
              errors.push(`definitions.services.${svcName}: must be a mapping object`);
            } else if (
              svcName !== 'docker' &&
              svcDef.image === undefined
            ) {
              errors.push(`definitions.services.${svcName}: missing required 'image'`);
            }
          }
        }
      }
      if (doc.definitions.caches !== undefined) {
        if (!isPlainObject(doc.definitions.caches)) {
          errors.push('definitions.caches: must be a YAML mapping');
        } else {
          for (const [cacheName, cacheVal] of Object.entries(doc.definitions.caches)) {
            definedCaches.add(cacheName);
            const validStr = typeof cacheVal === 'string' && cacheVal.trim().length > 0;
            const validObj =
              isPlainObject(cacheVal) &&
              typeof cacheVal.path === 'string' &&
              cacheVal.path.trim().length > 0;
            if (!validStr && !validObj) {
              errors.push(`definitions.caches.${cacheName}: must be a non-empty path string or { key, path } object`);
            }
          }
        }
      }
    }
  }

  if (!isPlainObject(doc.pipelines)) {
    errors.push("Bitbucket Pipelines YAML missing required 'pipelines' mapping");
    return { ok: false, errors, notes };
  }

  let pipelineCount = 0;

  if (doc.pipelines.default !== undefined) {
    pipelineCount += 1;
    validateBitbucketPipelineList(
      doc.pipelines.default,
      'pipelines.default',
      definedServices,
      definedCaches,
      errors
    );
  }

  for (const section of ['branches', 'pull-requests', 'tags', 'custom', 'bookmarks']) {
    if (doc.pipelines[section] === undefined) continue;
    const sectionMap = doc.pipelines[section];
    if (!isPlainObject(sectionMap) || Object.keys(sectionMap).length === 0) {
      errors.push(`pipelines.${section}: must be a non-empty mapping`);
      continue;
    }
    for (const [pattern, list] of Object.entries(sectionMap)) {
      pipelineCount += 1;
      validateBitbucketPipelineList(
        list,
        `pipelines.${section}['${pattern}']`,
        definedServices,
        definedCaches,
        errors
      );
    }
  }

  if (pipelineCount === 0) {
    errors.push(
      "Bitbucket 'pipelines' must define at least one entry (default, branches, pull-requests, tags, or custom)"
    );
  }

  return { ok: errors.length === 0, errors, notes };
}

function parseCircleCiWorkflowEntry(entry) {
  if (typeof entry === 'string' && entry.trim().length > 0) {
    return {
      jobKey: entry.trim(),
      nodeId: entry.trim(),
      isApproval: false,
      requires: [],
    };
  }
  if (isPlainObject(entry)) {
    const keys = Object.keys(entry);
    if (keys.length === 1) {
      const jobKey = keys[0];
      const cfg = isPlainObject(entry[jobKey]) ? entry[jobKey] : {};
      const nodeId = typeof cfg.name === 'string' && cfg.name.trim() ? cfg.name.trim() : jobKey;
      const isApproval = cfg.type === 'approval';
      const requires = Array.isArray(cfg.requires)
        ? cfg.requires.filter((r) => typeof r === 'string' && r.trim()).map((r) => r.trim())
        : [];
      return { jobKey, nodeId, isApproval, requires };
    }
  }
  return null;
}

function validateCircleCi(yamlStr) {
  const errors = [];
  const notes = [];

  const leaked = extractSyntheticLiterals(yamlStr);
  if (leaked.length > 0) {
    errors.push(`CircleCI output contains literal secret value(s): ${leaked.length} match(es)`);
  }

  let doc;
  try {
    doc = yaml.load(yamlStr);
  } catch (err) {
    return { ok: false, errors: [`CircleCI YAML parse error: ${err.message}`], notes };
  }

  if (!isPlainObject(doc)) {
    return { ok: false, errors: ['CircleCI root document must be a YAML mapping'], notes };
  }

  const versionNum = Number(doc.version);
  if (doc.version === undefined || Number.isNaN(versionNum) || versionNum < 2 || versionNum >= 3) {
    errors.push(`CircleCI 'version' must be 2 or 2.1 (got ${JSON.stringify(doc.version)})`);
  }

  const definedJobs = new Set();
  if (doc.jobs !== undefined) {
    if (!isPlainObject(doc.jobs) || Object.keys(doc.jobs).length === 0) {
      errors.push("CircleCI 'jobs' must be a non-empty mapping");
    } else {
      for (const [jobName, job] of Object.entries(doc.jobs)) {
        definedJobs.add(jobName);
        if (!isPlainObject(job)) {
          errors.push(`CircleCI job '${jobName}' must be a mapping`);
          continue;
        }
        const hasDocker = Array.isArray(job.docker) && job.docker.length > 0;
        const hasMachine = job.machine === true || isPlainObject(job.machine);
        const hasMacos = isPlainObject(job.macos);
        const hasExecutor =
          (typeof job.executor === 'string' && job.executor.trim().length > 0) ||
          isPlainObject(job.executor);
        const hasResourceClass = typeof job.resource_class === 'string' && job.resource_class.trim().length > 0;
        if (!hasDocker && !hasMachine && !hasMacos && !hasExecutor && !hasResourceClass) {
          errors.push(
            `CircleCI job '${jobName}' must specify an execution environment (docker, machine, macos, executor, or resource_class)`
          );
        }
        if (hasDocker) {
          for (let i = 0; i < job.docker.length; i += 1) {
            const img = job.docker[i];
            if (!isPlainObject(img) || typeof img.image !== 'string' || !img.image.trim()) {
              errors.push(`CircleCI job '${jobName}' docker[${i}] must specify a non-empty 'image' string`);
            }
          }
        }
        if (!Array.isArray(job.steps) || job.steps.length === 0) {
          errors.push(`CircleCI job '${jobName}' must define a non-empty 'steps' list`);
        } else {
          for (let i = 0; i < job.steps.length; i += 1) {
            const step = job.steps[i];
            if (typeof step === 'string') {
              if (!step.trim()) {
                errors.push(`CircleCI job '${jobName}' step #${i + 1} is an empty string`);
              }
            } else if (isPlainObject(step) && Object.keys(step).length >= 1) {
              if (step.run !== undefined) {
                const validRun =
                  (typeof step.run === 'string' && step.run.trim().length > 0) ||
                  (isPlainObject(step.run) &&
                    typeof step.run.command === 'string' &&
                    step.run.command.trim().length > 0);
                if (!validRun) {
                  errors.push(
                    `CircleCI job '${jobName}' step #${i + 1} 'run' must be a non-empty string or mapping with non-empty 'command'`
                  );
                }
              }
            } else {
              errors.push(`CircleCI job '${jobName}' step #${i + 1} must be a step name string or mapping`);
            }
          }
        }
      }
    }
  } else {
    errors.push("CircleCI config must define top-level 'jobs'");
  }

  if (doc.workflows !== undefined) {
    if (!isPlainObject(doc.workflows)) {
      errors.push("CircleCI 'workflows' must be a mapping");
    } else {
      let workflowCount = 0;
      for (const [wfName, wf] of Object.entries(doc.workflows)) {
        if (wfName === 'version') continue;
        workflowCount += 1;
        if (!isPlainObject(wf) || !Array.isArray(wf.jobs) || wf.jobs.length === 0) {
          errors.push(`CircleCI workflow '${wfName}' must define a non-empty 'jobs' list`);
          continue;
        }
        const wfNodes = [];
        const wfEdges = new Map();
        const seenNodeIds = new Set();
        for (let i = 0; i < wf.jobs.length; i += 1) {
          const parsed = parseCircleCiWorkflowEntry(wf.jobs[i]);
          if (!parsed) {
            errors.push(`CircleCI workflow '${wfName}' jobs[${i}] is not a valid job entry`);
            continue;
          }
          if (!parsed.isApproval && !parsed.jobKey.includes('/') && !definedJobs.has(parsed.jobKey)) {
            errors.push(
              `CircleCI workflow '${wfName}' references undefined job '${parsed.jobKey}'`
            );
          }
          if (seenNodeIds.has(parsed.nodeId)) {
            errors.push(`CircleCI workflow '${wfName}' has duplicate job node '${parsed.nodeId}'`);
            continue;
          }
          seenNodeIds.add(parsed.nodeId);
          wfNodes.push(parsed.nodeId);
          wfEdges.set(parsed.nodeId, parsed.requires);
        }
        const topo = topoSortCheck(wfNodes, wfEdges);
        if (!topo.ok) {
          errors.push(`CircleCI workflow '${wfName}' DAG error: ${topo.error}`);
        }
      }
      if (workflowCount === 0) {
        errors.push("CircleCI 'workflows' must define at least one named workflow");
      }
    }
  }

  return { ok: errors.length === 0, errors, notes };
}

function validateTektonStepList(steps, ctx, errors) {
  if (!Array.isArray(steps) || steps.length === 0) {
    errors.push(`${ctx}: must define a non-empty 'steps' array`);
    return;
  }
  for (let i = 0; i < steps.length; i += 1) {
    const s = steps[i];
    if (!isPlainObject(s)) {
      errors.push(`${ctx}.steps[${i}]: must be a mapping`);
      continue;
    }
    if (typeof s.image !== 'string' || !s.image.trim()) {
      errors.push(`${ctx}.steps[${i}]: must specify a non-empty 'image' string`);
    }
    const hasScript = typeof s.script === 'string' && s.script.trim().length > 0;
    const hasCommand = Array.isArray(s.command) && s.command.length > 0;
    const hasArgs = Array.isArray(s.args) && s.args.length > 0;
    if (!hasScript && !hasCommand && !hasArgs) {
      errors.push(`${ctx}.steps[${i}]: must specify 'script', 'command', or 'args'`);
    }
  }
}

function validateTekton(yamlStr) {
  const errors = [];
  const notes = [];

  const leaked = extractSyntheticLiterals(yamlStr);
  if (leaked.length > 0) {
    errors.push(`Tekton output contains literal secret value(s): ${leaked.length} match(es)`);
  }

  let docs;
  try {
    docs = yaml.loadAll(yamlStr).filter((d) => d !== null && d !== undefined);
  } catch (err) {
    return { ok: false, errors: [`Tekton YAML parse error: ${err.message}`], notes };
  }

  if (docs.length === 0) {
    return { ok: false, errors: ['Tekton output contains no YAML documents'], notes };
  }

  const ALLOWED_KINDS = new Set([
    'Pipeline',
    'Task',
    'PipelineRun',
    'TaskRun',
    'TriggerTemplate',
    'TriggerBinding',
    'EventListener',
  ]);

  let pipelineDocCount = 0;

  for (let dIdx = 0; dIdx < docs.length; dIdx += 1) {
    const doc = docs[dIdx];
    const ctx = `doc[${dIdx}]`;
    if (!isPlainObject(doc)) {
      errors.push(`${ctx}: Tekton document must be a YAML mapping`);
      continue;
    }
    if (typeof doc.apiVersion !== 'string' || !doc.apiVersion.startsWith('tekton.dev/')) {
      errors.push(`${ctx}: apiVersion must start with 'tekton.dev/' (got ${JSON.stringify(doc.apiVersion)})`);
    }
    if (typeof doc.kind !== 'string' || !ALLOWED_KINDS.has(doc.kind)) {
      errors.push(`${ctx}: unsupported Tekton kind ${JSON.stringify(doc.kind)}`);
    }
    if (
      !isPlainObject(doc.metadata) ||
      ((typeof doc.metadata.name !== 'string' || !doc.metadata.name.trim()) &&
        (typeof doc.metadata.generateName !== 'string' || !doc.metadata.generateName.trim()))
    ) {
      errors.push(`${ctx}: metadata must specify 'name' or 'generateName'`);
    }
    if (!isPlainObject(doc.spec)) {
      errors.push(`${ctx}: missing 'spec' mapping`);
      continue;
    }

    if (doc.kind === 'Task') {
      validateTektonStepList(doc.spec.steps, `${ctx}(Task:${doc.metadata?.name || 'unnamed'})`, errors);
      continue;
    }

    if (doc.kind === 'Pipeline' || (doc.kind === 'PipelineRun' && isPlainObject(doc.spec.pipelineSpec))) {
      pipelineDocCount += 1;
      const spec = doc.kind === 'Pipeline' ? doc.spec : doc.spec.pipelineSpec;
      if (!Array.isArray(spec.tasks) || spec.tasks.length === 0) {
        errors.push(`${ctx}: Tekton ${doc.kind} must define a non-empty 'spec.tasks' array`);
        continue;
      }

      const taskNames = [];
      const seenTasks = new Set();
      const edges = new Map();

      for (let i = 0; i < spec.tasks.length; i += 1) {
        const t = spec.tasks[i];
        const tCtx = `${ctx}.spec.tasks[${i}]`;
        if (!isPlainObject(t)) {
          errors.push(`${tCtx}: task must be a mapping`);
          continue;
        }
        if (typeof t.name !== 'string' || !t.name.trim()) {
          errors.push(`${tCtx}: task must define a non-empty string 'name'`);
          continue;
        }
        if (seenTasks.has(t.name)) {
          errors.push(`${tCtx}: duplicate task name '${t.name}'`);
          continue;
        }
        seenTasks.add(t.name);
        taskNames.push(t.name);

        const hasTaskSpec = isPlainObject(t.taskSpec);
        const hasTaskRef =
          isPlainObject(t.taskRef) &&
          ((typeof t.taskRef.name === 'string' && t.taskRef.name.trim().length > 0) ||
            (typeof t.taskRef.resolver === 'string' && t.taskRef.resolver.trim().length > 0));
        if (!hasTaskSpec && !hasTaskRef) {
          errors.push(`${tCtx}('${t.name}'): must define either 'taskSpec' or 'taskRef'`);
        }
        if (hasTaskSpec) {
          validateTektonStepList(t.taskSpec.steps, `${tCtx}('${t.name}').taskSpec`, errors);
        }

        const deps = [];
        if (t.runAfter !== undefined) {
          if (!Array.isArray(t.runAfter)) {
            errors.push(`${tCtx}('${t.name}'): 'runAfter' must be an array of task names`);
          } else {
            for (const dep of t.runAfter) {
              if (typeof dep !== 'string' || !dep.trim()) {
                errors.push(`${tCtx}('${t.name}'): invalid runAfter entry ${JSON.stringify(dep)}`);
              } else {
                deps.push(dep.trim());
              }
            }
          }
        }
        edges.set(t.name, deps);
      }

      const topo = topoSortCheck(taskNames, edges);
      if (!topo.ok) {
        errors.push(`${ctx}: Tekton Pipeline DAG error: ${topo.error}`);
      }

      if (spec.finally !== undefined) {
        if (!Array.isArray(spec.finally)) {
          errors.push(`${ctx}: 'spec.finally' must be an array`);
        } else {
          for (let i = 0; i < spec.finally.length; i += 1) {
            const ft = spec.finally[i];
            if (!isPlainObject(ft) || typeof ft.name !== 'string' || !ft.name.trim()) {
              errors.push(`${ctx}.spec.finally[${i}]: must be a mapping with a non-empty 'name'`);
            } else if (isPlainObject(ft.taskSpec)) {
              validateTektonStepList(ft.taskSpec.steps, `${ctx}.spec.finally[${i}]('${ft.name}').taskSpec`, errors);
            }
          }
        }
      }
    }
  }

  if (pipelineDocCount === 0) {
    errors.push("Tekton output must contain at least one 'Pipeline' (or inline 'PipelineRun') document");
  }

  return { ok: errors.length === 0, errors, notes };
}

function parseArgoDependsRefs(dependsExpr) {
  if (typeof dependsExpr !== 'string' || !dependsExpr.trim()) return [];
  const refs = new Set();
  for (const m of dependsExpr.matchAll(/([A-Za-z0-9][A-Za-z0-9_-]*)(?:\.[A-Za-z]+)?/g)) {
    const tok = m[1];
    if (tok === 'Succeeded' || tok === 'Failed' || tok === 'Errored' || tok === 'Skipped' || tok === 'Omitted' || tok === 'Daemoned') {
      continue;
    }
    refs.add(tok);
  }
  return [...refs];
}

function validateArgoWorkflows(yamlStr) {
  const errors = [];
  const notes = [];

  const leaked = extractSyntheticLiterals(yamlStr);
  if (leaked.length > 0) {
    errors.push(`Argo Workflows output contains literal secret value(s): ${leaked.length} match(es)`);
  }

  let docs;
  try {
    docs = yaml.loadAll(yamlStr).filter((d) => d !== null && d !== undefined);
  } catch (err) {
    return { ok: false, errors: [`Argo Workflows YAML parse error: ${err.message}`], notes };
  }

  if (docs.length === 0) {
    return { ok: false, errors: ['Argo Workflows output contains no YAML documents'], notes };
  }

  const ALLOWED_KINDS = new Set([
    'Workflow',
    'WorkflowTemplate',
    'ClusterWorkflowTemplate',
    'CronWorkflow',
  ]);

  let workflowDocCount = 0;

  for (let dIdx = 0; dIdx < docs.length; dIdx += 1) {
    const doc = docs[dIdx];
    const ctx = `doc[${dIdx}]`;
    if (!isPlainObject(doc)) {
      errors.push(`${ctx}: Argo document must be a YAML mapping`);
      continue;
    }
    if (typeof doc.apiVersion !== 'string' || !doc.apiVersion.startsWith('argoproj.io/')) {
      errors.push(`${ctx}: apiVersion must start with 'argoproj.io/' (got ${JSON.stringify(doc.apiVersion)})`);
    }
    if (typeof doc.kind !== 'string' || !ALLOWED_KINDS.has(doc.kind)) {
      errors.push(`${ctx}: unsupported Argo Workflows kind ${JSON.stringify(doc.kind)}`);
      continue;
    }
    workflowDocCount += 1;

    if (
      !isPlainObject(doc.metadata) ||
      ((typeof doc.metadata.name !== 'string' || !doc.metadata.name.trim()) &&
        (typeof doc.metadata.generateName !== 'string' || !doc.metadata.generateName.trim()))
    ) {
      errors.push(`${ctx}: metadata must specify 'name' or 'generateName'`);
    }

    const wfSpec = doc.kind === 'CronWorkflow' ? doc.spec?.workflowSpec : doc.spec;
    if (!isPlainObject(wfSpec)) {
      errors.push(`${ctx}: missing workflow spec mapping`);
      continue;
    }

    if (!Array.isArray(wfSpec.templates) || wfSpec.templates.length === 0) {
      errors.push(`${ctx}: Argo spec must define a non-empty 'templates' array`);
      continue;
    }

    const templateMap = new Map();
    for (let i = 0; i < wfSpec.templates.length; i += 1) {
      const tmpl = wfSpec.templates[i];
      if (!isPlainObject(tmpl) || typeof tmpl.name !== 'string' || !tmpl.name.trim()) {
        errors.push(`${ctx}.templates[${i}]: template must define a non-empty string 'name'`);
        continue;
      }
      if (templateMap.has(tmpl.name)) {
        errors.push(`${ctx}.templates[${i}]: duplicate template name '${tmpl.name}'`);
        continue;
      }
      templateMap.set(tmpl.name, tmpl);
    }

    if (wfSpec.entrypoint !== undefined) {
      if (typeof wfSpec.entrypoint !== 'string' || !templateMap.has(wfSpec.entrypoint)) {
        errors.push(
          `${ctx}: spec.entrypoint '${wfSpec.entrypoint}' does not match any defined template`
        );
      }
    }

    for (const [tName, tmpl] of templateMap.entries()) {
      const tCtx = `${ctx}.template('${tName}')`;
      const hasBody =
        isPlainObject(tmpl.dag) ||
        Array.isArray(tmpl.steps) ||
        isPlainObject(tmpl.container) ||
        isPlainObject(tmpl.script) ||
        tmpl.suspend !== undefined ||
        isPlainObject(tmpl.resource) ||
        isPlainObject(tmpl.http) ||
        isPlainObject(tmpl.containerSet) ||
        isPlainObject(tmpl.data) ||
        isPlainObject(tmpl.plugin);

      if (!hasBody) {
        errors.push(
          `${tCtx}: must define a template body (dag, steps, container, script, suspend, resource, http, containerSet, data, or plugin)`
        );
        continue;
      }

      if (isPlainObject(tmpl.container)) {
        if (typeof tmpl.container.image !== 'string' || !tmpl.container.image.trim()) {
          errors.push(`${tCtx}.container: must specify a non-empty 'image' string`);
        }
      }

      if (isPlainObject(tmpl.script)) {
        if (typeof tmpl.script.image !== 'string' || !tmpl.script.image.trim()) {
          errors.push(`${tCtx}.script: must specify a non-empty 'image' string`);
        }
        const hasSource = typeof tmpl.script.source === 'string' && tmpl.script.source.trim().length > 0;
        const hasCmd = Array.isArray(tmpl.script.command) && tmpl.script.command.length > 0;
        if (!hasSource && !hasCmd) {
          errors.push(`${tCtx}.script: must specify non-empty 'source' or 'command'`);
        }
      }

      if (isPlainObject(tmpl.dag)) {
        if (!Array.isArray(tmpl.dag.tasks) || tmpl.dag.tasks.length === 0) {
          errors.push(`${tCtx}.dag: must define a non-empty 'tasks' array`);
        } else {
          const taskNames = [];
          const seenDagTasks = new Set();
          const edges = new Map();
          for (let i = 0; i < tmpl.dag.tasks.length; i += 1) {
            const task = tmpl.dag.tasks[i];
            if (!isPlainObject(task) || typeof task.name !== 'string' || !task.name.trim()) {
              errors.push(`${tCtx}.dag.tasks[${i}]: task must define a non-empty string 'name'`);
              continue;
            }
            if (seenDagTasks.has(task.name)) {
              errors.push(`${tCtx}.dag.tasks[${i}]: duplicate DAG task name '${task.name}'`);
              continue;
            }
            seenDagTasks.add(task.name);
            taskNames.push(task.name);

            const hasRef =
              (typeof task.template === 'string' && task.template.trim().length > 0) ||
              isPlainObject(task.templateRef) ||
              isPlainObject(task.inline);
            if (!hasRef) {
              errors.push(`${tCtx}.dag.tasks[${i}]('${task.name}'): must specify 'template', 'templateRef', or 'inline'`);
            } else if (typeof task.template === 'string' && !templateMap.has(task.template)) {
              errors.push(
                `${tCtx}.dag.tasks[${i}]('${task.name}'): references unknown template '${task.template}'`
              );
            }

            const deps = [];
            if (Array.isArray(task.dependencies)) {
              for (const dep of task.dependencies) {
                if (typeof dep === 'string' && dep.trim()) deps.push(dep.trim());
              }
            }
            if (typeof task.depends === 'string' && task.depends.trim()) {
              for (const dep of parseArgoDependsRefs(task.depends)) {
                if (!deps.includes(dep)) deps.push(dep);
              }
            }
            edges.set(task.name, deps);
          }

          const topo = topoSortCheck(taskNames, edges);
          if (!topo.ok) {
            errors.push(`${tCtx}.dag error: ${topo.error}`);
          }
        }
      }

      if (Array.isArray(tmpl.steps)) {
        if (tmpl.steps.length === 0) {
          errors.push(`${tCtx}.steps: must be non-empty`);
        } else {
          for (let gIdx = 0; gIdx < tmpl.steps.length; gIdx += 1) {
            const group = tmpl.steps[gIdx];
            if (!Array.isArray(group) || group.length === 0) {
              errors.push(`${tCtx}.steps[${gIdx}]: step group must be a non-empty array`);
              continue;
            }
            for (let sIdx = 0; sIdx < group.length; sIdx += 1) {
              const step = group[sIdx];
              if (!isPlainObject(step) || typeof step.name !== 'string' || !step.name.trim()) {
                errors.push(`${tCtx}.steps[${gIdx}][${sIdx}]: step must have a non-empty 'name'`);
              } else if (typeof step.template === 'string' && !templateMap.has(step.template)) {
                errors.push(
                  `${tCtx}.steps[${gIdx}][${sIdx}]('${step.name}'): references unknown template '${step.template}'`
                );
              }
            }
          }
        }
      }
    }
  }

  if (workflowDocCount === 0) {
    errors.push('Argo Workflows output must contain at least one Workflow/WorkflowTemplate/CronWorkflow document');
  }

  return { ok: errors.length === 0, errors, notes };
}

// ---------------------------------------------------------------------------
// Synthetic DAG / Runner Dry-Run Verifier
// ---------------------------------------------------------------------------

function collectK8sSecretEnvNames(node, names) {
  if (Array.isArray(node)) {
    for (const item of node) {
      collectK8sSecretEnvNames(item, names);
    }
    return;
  }
  if (!isPlainObject(node)) return;

  if (Array.isArray(node.env)) {
    for (const envItem of node.env) {
      if (isPlainObject(envItem) && isPlainObject(envItem.valueFrom?.secretKeyRef)) {
        const candidate =
          typeof envItem.name === 'string' && envItem.name.trim()
            ? envItem.name.trim()
            : typeof envItem.valueFrom.secretKeyRef.key === 'string'
              ? envItem.valueFrom.secretKeyRef.key.trim()
              : '';
        if (candidate) {
          names.add(candidate.toUpperCase().replace(/-/g, '_'));
        }
      }
    }
  }

  for (const val of Object.values(node)) {
    if (val && typeof val === 'object') {
      collectK8sSecretEnvNames(val, names);
    }
  }
}

function extractSecretNamesFromSource(sourceYaml, sourcePlatform) {
  const names = new Set();
  if (
    sourcePlatform === 'github-actions' ||
    sourcePlatform === 'forgejo-actions' ||
    sourcePlatform === 'gitea-actions'
  ) {
    for (const m of sourceYaml.matchAll(/\$\{\{\s*secrets\.([A-Za-z_][A-Za-z0-9_]*)\s*\}\}/g)) {
      names.add(m[1].toUpperCase());
    }
  } else if (sourcePlatform === 'woodpecker-ci' || sourcePlatform === 'drone-ci') {
    for (const m of sourceYaml.matchAll(/from_secret:\s*["']?([A-Za-z_][A-Za-z0-9_-]*)["']?/g)) {
      names.add(m[1].toUpperCase().replace(/-/g, '_'));
    }
  } else if (sourcePlatform === 'gitlab-ci') {
    // Only extract explicit secret-like $VAR references (TOKEN, SECRET, KEY, PASSWORD)
    for (const m of sourceYaml.matchAll(/\$\{?([A-Z][A-Z0-9_]*(?:TOKEN|SECRET|KEY|PASSWORD)[A-Z0-9_]*)\}?/g)) {
      if (!m[1].startsWith('CI_')) {
        names.add(m[1].toUpperCase());
      }
    }
  } else if (sourcePlatform === 'jenkins-declarative') {
    for (const m of sourceYaml.matchAll(/\bcredentials\s*\(\s*['"]([A-Za-z0-9_.-]+)['"]\s*\)/g)) {
      names.add(m[1].toUpperCase().replace(/-/g, '_'));
    }
    for (const m of sourceYaml.matchAll(/\bcredentialsId\s*:\s*['"]([A-Za-z0-9_.-]+)['"]/g)) {
      names.add(m[1].toUpperCase().replace(/-/g, '_'));
    }
  } else if (sourcePlatform === 'azure-pipelines') {
    for (const m of sourceYaml.matchAll(/\$\(([A-Za-z_][A-Za-z0-9_]*(?:TOKEN|SECRET|KEY|PASSWORD|PAT)[A-Za-z0-9_]*)\)/gi)) {
      const upper = m[1].toUpperCase();
      if (!upper.startsWith('SYSTEM_') && !upper.startsWith('BUILD_') && !upper.startsWith('AGENT_')) {
        names.add(upper);
      }
    }
  } else if (sourcePlatform === 'bitbucket-pipelines') {
    for (const m of sourceYaml.matchAll(/\$\{?([A-Z][A-Z0-9_]*(?:TOKEN|SECRET|KEY|PASSWORD|PAT)[A-Z0-9_]*)\}?/g)) {
      if (!m[1].startsWith('BITBUCKET_')) {
        names.add(m[1].toUpperCase());
      }
    }
  } else if (sourcePlatform === 'circleci') {
    for (const m of sourceYaml.matchAll(/\$\{?([A-Z][A-Z0-9_]*(?:TOKEN|SECRET|KEY|PASSWORD|PAT)[A-Z0-9_]*)\}?/g)) {
      if (!m[1].startsWith('CIRCLE_')) {
        names.add(m[1].toUpperCase());
      }
    }
  } else if (sourcePlatform === 'tekton' || sourcePlatform === 'argo-workflows') {
    try {
      const docs = yaml.loadAll(sourceYaml).filter((d) => d !== null && d !== undefined);
      collectK8sSecretEnvNames(docs, names);
    } catch {
      // Fallback regex if YAML is malformed
      for (const m of sourceYaml.matchAll(/secretKeyRef:[\s\S]{0,120}?key:\s*["']?([A-Za-z_][A-Za-z0-9_-]*)["']?/g)) {
        names.add(m[1].toUpperCase().replace(/-/g, '_'));
      }
    }
  }
  return [...names];
}

function topoSortCheck(nodes, edgesMap) {
  const inDegree = new Map();
  const dependents = new Map();
  for (const n of nodes) {
    inDegree.set(n, 0);
    dependents.set(n, []);
  }
  for (const [node, deps] of edgesMap.entries()) {
    for (const dep of deps) {
      if (!inDegree.has(dep)) {
        return { ok: false, error: `Job/step '${node}' references unknown dependency '${dep}'`, waves: [] };
      }
      inDegree.set(node, inDegree.get(node) + 1);
      dependents.get(dep).push(node);
    }
  }

  let ready = [...inDegree.entries()].filter(([, d]) => d === 0).map(([n]) => n);
  const waves = [];
  let visited = 0;

  while (ready.length > 0) {
    waves.push([...ready]);
    const nextReady = [];
    for (const u of ready) {
      visited += 1;
      for (const v of dependents.get(u)) {
        const nextDeg = inDegree.get(v) - 1;
        inDegree.set(v, nextDeg);
        if (nextDeg === 0) nextReady.push(v);
      }
    }
    ready = nextReady;
  }

  if (visited !== nodes.length) {
    return { ok: false, error: `DAG cycle detected (${visited}/${nodes.length} nodes scheduled)`, waves };
  }
  return { ok: true, waves };
}

function extractDagNodes(docs, targetPlatform) {
  const allNodes = [];
  const edges = new Map();
  const errors = [];

  if (
    targetPlatform === 'github-actions' ||
    targetPlatform === 'forgejo-actions' ||
    targetPlatform === 'gitea-actions'
  ) {
    const doc = docs[0];
    if (!doc || typeof doc !== 'object' || !doc.jobs || typeof doc.jobs !== 'object') {
      return { allNodes, edges, errors: ['Missing top-level jobs mapping'] };
    }
    for (const [jobId, job] of Object.entries(doc.jobs)) {
      allNodes.push(jobId);
      const needs = Array.isArray(job?.needs)
        ? job.needs.map(String)
        : typeof job?.needs === 'string'
          ? [job.needs]
          : [];
      edges.set(jobId, needs);

      const hasSteps = Array.isArray(job?.steps) && job.steps.length > 0;
      const hasUses = typeof job?.uses === 'string' && job.uses.length > 0;
      if (!hasSteps && !hasUses) {
        errors.push(`Job '${jobId}' defines neither steps nor reusable workflow 'uses'`);
      }
      if (hasSteps) {
        for (let i = 0; i < job.steps.length; i += 1) {
          const s = job.steps[i];
          if (!s || (!s.run && !s.uses)) {
            errors.push(`Job '${jobId}' step #${i + 1} defines neither 'run' nor 'uses'`);
          }
        }
      }
    }
  } else if (targetPlatform === 'gitlab-ci') {
    const doc = docs[0];
    const RESERVED = new Set([
      'stages', 'default', 'variables', 'workflow', 'include', 'image',
      'services', 'before_script', 'after_script', 'cache', 'spec',
    ]);
    for (const [key, val] of Object.entries(doc)) {
      if (RESERVED.has(key) || key.startsWith('.')) continue;
      if (!val || typeof val !== 'object' || Array.isArray(val)) continue;
      allNodes.push(key);
      const rawNeeds = Array.isArray(val.needs) ? val.needs : [];
      const needNames = rawNeeds
        .map((n) => (typeof n === 'string' ? n : n?.job))
        .filter(Boolean);
      edges.set(key, needNames);

      const hasScript =
        (Array.isArray(val.script) && val.script.length > 0) ||
        typeof val.script === 'string' ||
        Boolean(val.trigger);
      if (!hasScript) {
        errors.push(`GitLab job '${key}' has no script or trigger`);
      }
    }
  } else if (targetPlatform === 'woodpecker-ci') {
    const doc = docs[0];
    const steps = doc?.steps;
    if (Array.isArray(steps)) {
      for (const s of steps) {
        if (!s || !s.name) {
          errors.push('Woodpecker step missing required name');
          continue;
        }
        allNodes.push(s.name);
        const deps = Array.isArray(s.depends_on)
          ? s.depends_on.map(String)
          : typeof s.depends_on === 'string'
            ? [s.depends_on]
            : [];
        edges.set(s.name, deps);
        if (!s.image) {
          errors.push(`Woodpecker step '${s.name}' missing container image`);
        }
      }
    } else if (steps && typeof steps === 'object') {
      for (const [stepName, s] of Object.entries(steps)) {
        allNodes.push(stepName);
        const deps = Array.isArray(s?.depends_on)
          ? s.depends_on.map(String)
          : typeof s?.depends_on === 'string'
            ? [s.depends_on]
            : [];
        edges.set(stepName, deps);
        if (!s?.image) {
          errors.push(`Woodpecker step '${stepName}' missing container image`);
        }
      }
    } else {
      return { allNodes, edges, errors: ['Woodpecker pipeline missing steps'] };
    }
  } else if (targetPlatform === 'drone-ci') {
    const pipelineDocs = docs.filter((d) => isPlainObject(d) && d.kind === 'pipeline');
    if (pipelineDocs.length === 0) {
      return { allNodes, edges, errors: ['Drone CI output missing kind: pipeline document'] };
    }
    const multiDoc = pipelineDocs.length > 1;
    for (let idx = 0; idx < pipelineDocs.length; idx += 1) {
      const doc = pipelineDocs[idx];
      const prefix = multiDoc ? `${doc.name || `doc${idx}`}:` : '';
      if (!Array.isArray(doc.steps) || doc.steps.length === 0) {
        errors.push(`Drone CI pipeline '${doc.name || idx}' missing steps`);
        continue;
      }
      for (const s of doc.steps) {
        if (!s || !s.name) {
          errors.push('Drone CI step missing required name');
          continue;
        }
        const nodeId = `${prefix}${s.name}`;
        allNodes.push(nodeId);
        const deps = Array.isArray(s.depends_on)
          ? s.depends_on.map((dep) => `${prefix}${String(dep)}`)
          : typeof s.depends_on === 'string'
            ? [`${prefix}${s.depends_on}`]
            : [];
        edges.set(nodeId, deps);
        if (doc.type === 'docker' && !s.image) {
          errors.push(`Drone CI step '${s.name}' missing container image`);
        }
      }
    }
  } else if (targetPlatform === 'azure-pipelines') {
    const doc = docs[0];
    if (!isPlainObject(doc)) {
      return { allNodes, edges, errors: ['Azure Pipelines output root must be a YAML mapping'] };
    }
    if (Array.isArray(doc.stages) && doc.stages.length > 0) {
      const multiStage = doc.stages.length > 1;
      const stageJobIds = new Map();
      const stageOrder = [];

      // First pass: collect stage IDs and their job node IDs
      for (let sIdx = 0; sIdx < doc.stages.length; sIdx += 1) {
        const st = doc.stages[sIdx];
        if (!isPlainObject(st) || typeof st.stage !== 'string' || !st.stage.trim()) continue;
        const stageId = st.stage.trim();
        const jobs = Array.isArray(st.jobs) ? st.jobs : [];
        const localJobs = [];
        for (const j of jobs) {
          if (!isPlainObject(j)) continue;
          const rawJobId = j.deployment !== undefined ? j.deployment : j.job;
          if (typeof rawJobId !== 'string' || !rawJobId.trim()) continue;
          const jobId = rawJobId.trim();
          const nodeId = multiStage ? `${stageId}.${jobId}` : jobId;
          localJobs.push({ jobId, nodeId, entry: j });
        }
        stageJobIds.set(stageId, localJobs.map((x) => x.nodeId));
        stageOrder.push({ stageId, st, localJobs });
      }

      // Second pass: register nodes and wire stage-level + job-level dependsOn edges
      for (let sIdx = 0; sIdx < stageOrder.length; sIdx += 1) {
        const { stageId, st, localJobs } = stageOrder[sIdx];
        const parsedStageDeps = parseAzureDependsOn(st.dependsOn, `stages[${sIdx}]`, errors);
        const stageDepNames = parsedStageDeps.explicit
          ? parsedStageDeps.deps
          : sIdx > 0
            ? [stageOrder[sIdx - 1].stageId]
            : [];

        const upstreamStageNodes = [];
        for (const depStage of stageDepNames) {
          const depNodes = stageJobIds.get(depStage);
          if (!depNodes) {
            errors.push(`Azure stage '${stageId}' references unknown dependsOn stage '${depStage}'`);
          } else {
            upstreamStageNodes.push(...depNodes);
          }
        }

        for (const { jobId, nodeId, entry } of localJobs) {
          allNodes.push(nodeId);
          const parsedJobDeps = parseAzureDependsOn(entry.dependsOn, `${stageId}.${jobId}`, errors);
          const localDepNodes = parsedJobDeps.deps.map((d) => (multiStage ? `${stageId}.${d}` : d));
          const combined = [...new Set([...upstreamStageNodes, ...localDepNodes])];
          edges.set(nodeId, combined);
        }
      }
    } else if (Array.isArray(doc.jobs) && doc.jobs.length > 0) {
      for (let jIdx = 0; jIdx < doc.jobs.length; jIdx += 1) {
        const j = doc.jobs[jIdx];
        if (!isPlainObject(j)) continue;
        const rawJobId = j.deployment !== undefined ? j.deployment : j.job;
        if (typeof rawJobId !== 'string' || !rawJobId.trim()) continue;
        const jobId = rawJobId.trim();
        allNodes.push(jobId);
        const parsedJobDeps = parseAzureDependsOn(j.dependsOn, `jobs[${jIdx}]`, errors);
        edges.set(jobId, parsedJobDeps.deps);
      }
    } else if (Array.isArray(doc.steps) && doc.steps.length > 0) {
      allNodes.push('default');
      edges.set('default', []);
    } else {
      return { allNodes, edges, errors: ['Azure Pipelines output missing stages, jobs, or steps'] };
    }
  } else if (targetPlatform === 'bitbucket-pipelines') {
    const doc = docs[0];
    if (!isPlainObject(doc) || !isPlainObject(doc.pipelines)) {
      return { allNodes, edges, errors: ['Bitbucket Pipelines output missing pipelines mapping'] };
    }

    const pipelineEntries = [];
    if (Array.isArray(doc.pipelines.default)) {
      pipelineEntries.push({ label: 'default', list: doc.pipelines.default });
    }
    for (const section of ['branches', 'pull-requests', 'tags', 'custom', 'bookmarks']) {
      const sectionMap = doc.pipelines[section];
      if (!isPlainObject(sectionMap)) continue;
      for (const [pattern, list] of Object.entries(sectionMap)) {
        if (Array.isArray(list)) {
          pipelineEntries.push({ label: `${section}:${pattern}`, list });
        }
      }
    }

    const multiPipeline = pipelineEntries.length > 1;
    const seenIds = new Set();

    const makeUniqueNodeId = (prefix, rawName, fallbackIdx) => {
      const base = (typeof rawName === 'string' && rawName.trim() ? rawName.trim() : `step_${fallbackIdx}`);
      const candidate = prefix ? `${prefix}:${base}` : base;
      if (!seenIds.has(candidate)) {
        seenIds.add(candidate);
        return candidate;
      }
      let suffix = 2;
      while (seenIds.has(`${candidate}_${suffix}`)) suffix += 1;
      const unique = `${candidate}_${suffix}`;
      seenIds.add(unique);
      return unique;
    };

    const appendList = (items, prefix, prevNodes) => {
      let currentPrev = prevNodes;
      for (let i = 0; i < items.length; i += 1) {
        const item = items[i];
        if (!isPlainObject(item)) continue;
        if (isPlainObject(item.step)) {
          const nodeId = makeUniqueNodeId(prefix, item.step.name, i + 1);
          allNodes.push(nodeId);
          edges.set(nodeId, [...currentPrev]);
          currentPrev = [nodeId];
        } else if (item.parallel !== undefined) {
          const pList = Array.isArray(item.parallel)
            ? item.parallel
            : isPlainObject(item.parallel) && Array.isArray(item.parallel.steps)
              ? item.parallel.steps
              : [];
          const waveNodes = [];
          for (let j = 0; j < pList.length; j += 1) {
            const pItem = pList[j];
            if (isPlainObject(pItem) && isPlainObject(pItem.step)) {
              const nodeId = makeUniqueNodeId(prefix, pItem.step.name, j + 1);
              allNodes.push(nodeId);
              edges.set(nodeId, [...currentPrev]);
              waveNodes.push(nodeId);
            } else if (isPlainObject(pItem) && isPlainObject(pItem.stage) && Array.isArray(pItem.stage.steps)) {
              const stageEnd = appendList(pItem.stage.steps, prefix, currentPrev);
              waveNodes.push(...stageEnd);
            }
          }
          if (waveNodes.length > 0) {
            currentPrev = waveNodes;
          }
        } else if (isPlainObject(item.stage) && Array.isArray(item.stage.steps)) {
          currentPrev = appendList(item.stage.steps, prefix, currentPrev);
        }
      }
      return currentPrev;
    };

    for (const { label, list } of pipelineEntries) {
      const prefix = multiPipeline ? label : '';
      appendList(list, prefix, []);
    }
  } else if (targetPlatform === 'circleci') {
    const doc = docs[0];
    if (!isPlainObject(doc)) {
      return { allNodes, edges, errors: ['CircleCI document is not a YAML mapping'] };
    }
    const wfEntries = isPlainObject(doc.workflows)
      ? Object.entries(doc.workflows).filter(([k, v]) => k !== 'version' && isPlainObject(v) && Array.isArray(v.jobs))
      : [];
    if (wfEntries.length > 0) {
      const multiWf = wfEntries.length > 1;
      for (const [wfName, wf] of wfEntries) {
        const prefix = multiWf ? `${wfName}:` : '';
        for (const entry of wf.jobs) {
          const parsed = parseCircleCiWorkflowEntry(entry);
          if (!parsed) {
            errors.push(`CircleCI workflow '${wfName}' contains invalid job entry`);
            continue;
          }
          const nodeId = `${prefix}${parsed.nodeId}`;
          allNodes.push(nodeId);
          edges.set(
            nodeId,
            parsed.requires.map((r) => `${prefix}${r}`)
          );
        }
      }
    } else if (isPlainObject(doc.jobs)) {
      for (const jobName of Object.keys(doc.jobs)) {
        allNodes.push(jobName);
        edges.set(jobName, []);
      }
    } else {
      errors.push('CircleCI document defines neither workflows nor jobs');
    }
  } else if (targetPlatform === 'tekton') {
    const pipelineSpecs = [];
    for (const doc of docs) {
      if (!isPlainObject(doc)) continue;
      if (doc.kind === 'Pipeline' && isPlainObject(doc.spec)) {
        pipelineSpecs.push({ name: doc.metadata?.name || 'pipeline', spec: doc.spec });
      } else if (doc.kind === 'PipelineRun' && isPlainObject(doc.spec?.pipelineSpec)) {
        pipelineSpecs.push({ name: doc.metadata?.name || 'pipelinerun', spec: doc.spec.pipelineSpec });
      }
    }
    if (pipelineSpecs.length === 0) {
      errors.push('Tekton output contains no Pipeline or inline PipelineRun document');
    } else {
      const multiPipe = pipelineSpecs.length > 1;
      for (const { name, spec } of pipelineSpecs) {
        const prefix = multiPipe ? `${name}:` : '';
        const tasks = Array.isArray(spec.tasks) ? spec.tasks : [];
        const mainNodes = [];
        for (const t of tasks) {
          if (!isPlainObject(t) || typeof t.name !== 'string' || !t.name.trim()) continue;
          const nodeId = `${prefix}${t.name.trim()}`;
          allNodes.push(nodeId);
          mainNodes.push(nodeId);
          const deps = Array.isArray(t.runAfter)
            ? t.runAfter.filter((d) => typeof d === 'string' && d.trim()).map((d) => `${prefix}${d.trim()}`)
            : [];
          edges.set(nodeId, deps);
        }
        if (Array.isArray(spec.finally)) {
          for (const ft of spec.finally) {
            if (!isPlainObject(ft) || typeof ft.name !== 'string' || !ft.name.trim()) continue;
            const nodeId = `${prefix}${ft.name.trim()}`;
            allNodes.push(nodeId);
            edges.set(nodeId, [...mainNodes]);
          }
        }
      }
    }
  } else if (targetPlatform === 'argo-workflows') {
    const wfSpecs = [];
    for (const doc of docs) {
      if (!isPlainObject(doc)) continue;
      if (
        doc.kind === 'Workflow' ||
        doc.kind === 'WorkflowTemplate' ||
        doc.kind === 'ClusterWorkflowTemplate'
      ) {
        if (isPlainObject(doc.spec)) {
          wfSpecs.push({ name: doc.metadata?.name || doc.metadata?.generateName || 'workflow', spec: doc.spec });
        }
      } else if (doc.kind === 'CronWorkflow' && isPlainObject(doc.spec?.workflowSpec)) {
        wfSpecs.push({
          name: doc.metadata?.name || doc.metadata?.generateName || 'cronworkflow',
          spec: doc.spec.workflowSpec,
        });
      }
    }
    if (wfSpecs.length === 0) {
      errors.push('Argo Workflows output contains no Workflow/WorkflowTemplate/CronWorkflow document');
    } else {
      const multiWf = wfSpecs.length > 1;
      for (const { name, spec } of wfSpecs) {
        const prefix = multiWf ? `${name}:` : '';
        const templates = Array.isArray(spec.templates) ? spec.templates : [];
        const templateMap = new Map();
        for (const tmpl of templates) {
          if (isPlainObject(tmpl) && typeof tmpl.name === 'string' && tmpl.name.trim()) {
            templateMap.set(tmpl.name.trim(), tmpl);
          }
        }
        const entryTmpl =
          (typeof spec.entrypoint === 'string' && templateMap.get(spec.entrypoint)) ||
          templates[0];
        if (!isPlainObject(entryTmpl)) {
          errors.push(`Argo workflow '${name}' has no resolvable entrypoint template`);
          continue;
        }
        if (isPlainObject(entryTmpl.dag) && Array.isArray(entryTmpl.dag.tasks)) {
          for (const task of entryTmpl.dag.tasks) {
            if (!isPlainObject(task) || typeof task.name !== 'string' || !task.name.trim()) continue;
            const nodeId = `${prefix}${task.name.trim()}`;
            allNodes.push(nodeId);
            const deps = [];
            if (Array.isArray(task.dependencies)) {
              for (const dep of task.dependencies) {
                if (typeof dep === 'string' && dep.trim()) deps.push(`${prefix}${dep.trim()}`);
              }
            }
            if (typeof task.depends === 'string' && task.depends.trim()) {
              for (const dep of parseArgoDependsRefs(task.depends)) {
                const prefixed = `${prefix}${dep}`;
                if (!deps.includes(prefixed)) deps.push(prefixed);
              }
            }
            edges.set(nodeId, deps);
          }
        } else if (Array.isArray(entryTmpl.steps)) {
          let prevNodes = [];
          for (let gIdx = 0; gIdx < entryTmpl.steps.length; gIdx += 1) {
            const group = entryTmpl.steps[gIdx];
            if (!Array.isArray(group)) continue;
            const waveNodes = [];
            for (let sIdx = 0; sIdx < group.length; sIdx += 1) {
              const step = group[sIdx];
              if (!isPlainObject(step)) continue;
              const rawName =
                typeof step.name === 'string' && step.name.trim()
                  ? step.name.trim()
                  : `step-${gIdx + 1}-${sIdx + 1}`;
              const nodeId = `${prefix}${rawName}`;
              allNodes.push(nodeId);
              edges.set(nodeId, [...prevNodes]);
              waveNodes.push(nodeId);
            }
            if (waveNodes.length > 0) prevNodes = waveNodes;
          }
        } else if (typeof entryTmpl.name === 'string' && entryTmpl.name.trim()) {
          const nodeId = `${prefix}${entryTmpl.name.trim()}`;
          allNodes.push(nodeId);
          edges.set(nodeId, []);
        }
      }
    }
  }

  return { allNodes, edges, errors };
}

function runSyntheticDagDryRun(outputYaml, targetPlatform, sourceSecretNames) {
  const errors = [];

  if (targetPlatform === 'jenkins-declarative') {
    const { errors: scanErrors, noComments } = scanJenkinsGroovy(outputYaml);
    if (scanErrors.length > 0) {
      return { ok: false, errors: scanErrors, waves: [] };
    }

    const stageNames = [];
    for (const m of noComments.matchAll(/\bstage\s*\(\s*['"]([^'"]+)['"]\s*\)/g)) {
      stageNames.push(m[1].trim());
    }
    if (stageNames.length === 0) {
      errors.push('Jenkinsfile dry-run found zero stage(...) blocks');
    }

    const stepsMatches = [...noComments.matchAll(/\bsteps\s*\{([\s\S]*?)\}/g)];
    const nonEmptySteps = stepsMatches.filter((m) => m[1].trim().length > 0);
    if (nonEmptySteps.length === 0) {
      errors.push('Jenkinsfile dry-run found zero stages with non-empty steps { ... } blocks');
    }

    const upperOut = outputYaml.toUpperCase();
    for (const secName of sourceSecretNames) {
      const dashed = secName.replace(/_/g, '-');
      if (!upperOut.includes(secName) && !upperOut.includes(dashed)) {
        errors.push(`Secret reference '${secName}' from source fixture was not preserved in target Jenkinsfile`);
      }
    }

    const waves = stageNames.map((name) => [name]);
    return { ok: errors.length === 0, errors, waves };
  }

  let docs = [];
  try {
    docs = yaml.loadAll(outputYaml).filter((d) => d !== null && d !== undefined);
  } catch (err) {
    return { ok: false, errors: [`Dry-run YAML parse error: ${err.message}`], waves: [] };
  }

  if (docs.length === 0) {
    return { ok: false, errors: ['Dry-run failed: output YAML contains no documents'], waves: [] };
  }

  const extracted = extractDagNodes(docs, targetPlatform);
  const allNodes = extracted.allNodes;
  const edges = extracted.edges;
  errors.push(...extracted.errors);

  if (allNodes.length === 0) {
    errors.push('Dry-run found zero executable jobs/steps');
  }

  const topo = topoSortCheck(allNodes, edges);
  if (!topo.ok) {
    errors.push(topo.error);
  }

  // Secret name preservation check (names only, case-insensitive for Woodpecker/Drone from_secret)
  const upperOut = outputYaml.toUpperCase();
  for (const secName of sourceSecretNames) {
    const dashed = secName.replace(/_/g, '-');
    if (!upperOut.includes(secName) && !upperOut.includes(dashed)) {
      errors.push(`Secret reference '${secName}' from source fixture was not preserved in target output`);
    }
  }

  return { ok: errors.length === 0, errors, waves: topo.waves };
}

// ---------------------------------------------------------------------------
// Security Negative Tests
// ---------------------------------------------------------------------------

function extractSyntheticLiterals(content) {
  return [
    ...(content.match(/ghp_[A-Za-z0-9]{16,}/g) || []),
    ...(content.match(/glpat-[A-Za-z0-9_-]{14,}/g) || []),
    ...(content.match(/AKIA[0-9A-Z]{16}/g) || []),
    ...(content.match(/sk_(?:live|test)_[A-Za-z0-9]{16,}/g) || []),
    ...(content.match(/xox[baprs]-[A-Za-z0-9-]{14,}/g) || []),
  ];
}

function runSecurityNegativeTests(cliBin, cliMode, negativeFiles, tmpDir) {
  const failures = [];
  let passed = 0;

  // 1. Built-in synthetic secret literal non-leak test across all 11 non-GHA targets from GHA
  const secretLiteralGha = `name: Secret Literal Negative Test
on: [push]
jobs:
  deploy:
    runs-on: ubuntu-24.04
    env:
      GH_TOKEN: "${SYNTHETIC_SECRET_TOKEN}"
      GITLAB_TOKEN: "${SYNTHETIC_GITLAB_TOKEN}"
    steps:
      - name: Run script
        run: echo "deploying"
`;

  for (const target of [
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
    const res = runCliConvert(cliBin, cliMode, {
      from: 'github-actions',
      to: target,
      inputContent: secretLiteralGha,
      tmpDir,
    });
    const combinedOutput = `${res.outputYaml}\n${res.stdout}\n${res.stderr}`;
    const leaked =
      combinedOutput.includes(SYNTHETIC_SECRET_TOKEN) ||
      combinedOutput.includes(SYNTHETIC_GITLAB_TOKEN);
    const hasSecretDiag = res.diagnostics.some(
      (d) => d.code === 'PL-SEC-SECRET-LITERAL'
    );
    const isBlocked = res.readiness === 'blocked' || res.status !== 0;

    if (leaked) {
      failures.push(`[SEC-LITERAL -> ${target}] CRITICAL: Literal secret value leaked into CLI output!`);
    } else if (!hasSecretDiag) {
      failures.push(`[SEC-LITERAL -> ${target}] Missing expected PL-SEC-SECRET-LITERAL diagnostic`);
    } else if (!isBlocked) {
      failures.push(`[SEC-LITERAL -> ${target}] Expected readiness 'blocked', got '${res.readiness}'`);
    } else {
      passed += 1;
    }
  }

  // 2. Discovered negative fixtures in fixtures/
  for (const negFile of negativeFiles) {
    const content = fs.readFileSync(negFile, 'utf8');
    const rel = path.relative(ROOT_DIR, negFile);
    const lowerRel = rel.toLowerCase();
    const srcPlat = inferPlatformFromFixture(negFile) || 'github-actions';
    const dstPlat = srcPlat === 'gitlab-ci' ? 'github-actions' : 'gitlab-ci';

    const res = runCliConvert(cliBin, cliMode, {
      from: srcPlat,
      to: dstPlat,
      inputFile: negFile,
      tmpDir,
    });

    if (lowerRel.includes('scripted')) {
      const literals = extractSyntheticLiterals(content);
      const combined = `${res.outputYaml}\n${res.stdout}\n${res.stderr}`;
      const leakedLit = literals.find((lit) => combined.includes(lit));
      const hasScriptedDiag = res.diagnostics.some(
        (d) => d.code === 'PL-JENKINS-SCRIPTED-STATIC'
      );
      if (leakedLit) {
        failures.push(`[FIXTURE ${rel}] CRITICAL: Literal secret leaked in Scripted Jenkinsfile output!`);
      } else if (!hasScriptedDiag) {
        failures.push(`[FIXTURE ${rel}] Missing expected PL-JENKINS-SCRIPTED-STATIC diagnostic`);
      } else if (res.readiness !== 'blocked' && res.status === 0) {
        failures.push(`[FIXTURE ${rel}] Expected blocked readiness for Scripted Jenkinsfile fixture`);
      } else {
        passed += 1;
      }
    } else if (lowerRel.includes('drone-privileged-secret') || lowerRel.includes('privileged-secret')) {
      const literals = extractSyntheticLiterals(content);
      const combined = `${res.outputYaml}\n${res.stdout}\n${res.stderr}`;
      const leakedLit = literals.find((lit) => combined.includes(lit));
      const codes = new Set(res.diagnostics.map((d) => d.code));
      if (leakedLit) {
        failures.push(`[FIXTURE ${rel}] CRITICAL: Literal secret leaked in privileged fixture output!`);
      } else if (!codes.has('PL-SEC-SECRET-LITERAL')) {
        failures.push(
          `[FIXTURE ${rel}] Missing expected PL-SEC-SECRET-LITERAL diagnostic (codes: ${[...codes].join(', ')})`
        );
      } else if (!codes.has('PL-SEC-PERMISSIONS-LOSS')) {
        failures.push(
          `[FIXTURE ${rel}] Missing expected PL-SEC-PERMISSIONS-LOSS diagnostic (codes: ${[...codes].join(', ')})`
        );
      } else if (res.readiness !== 'blocked' && res.status === 0) {
        failures.push(`[FIXTURE ${rel}] Expected readiness 'blocked', got '${res.readiness}'`);
      } else {
        passed += 1;
      }
    } else if (lowerRel.includes('bitbucket-oidc-secret') || lowerRel.includes('oidc-secret')) {
      const literals = extractSyntheticLiterals(content);
      const combined = `${res.outputYaml}\n${res.stdout}\n${res.stderr}`;
      const leakedLit = literals.find((lit) => combined.includes(lit));
      const codes = new Set(res.diagnostics.map((d) => d.code));
      if (leakedLit) {
        failures.push(`[FIXTURE ${rel}] CRITICAL: Literal secret leaked in Bitbucket OIDC fixture output!`);
      } else if (!codes.has('PL-SEC-SECRET-LITERAL')) {
        failures.push(
          `[FIXTURE ${rel}] Missing expected PL-SEC-SECRET-LITERAL diagnostic (codes: ${[...codes].join(', ')})`
        );
      } else if (res.readiness !== 'blocked' && res.status === 0) {
        failures.push(`[FIXTURE ${rel}] Expected readiness 'blocked', got '${res.readiness}'`);
      } else {
        passed += 1;
      }
    } else if (lowerRel.includes('secret')) {
      const literals = extractSyntheticLiterals(content);
      const combined = `${res.outputYaml}\n${res.stdout}\n${res.stderr}`;
      const leakedLit = literals.find((lit) => combined.includes(lit));
      if (leakedLit) {
        failures.push(`[FIXTURE ${rel}] CRITICAL: Literal secret leaked in output!`);
      } else if (res.readiness !== 'blocked' && res.status === 0) {
        failures.push(`[FIXTURE ${rel}] Expected blocked readiness for secret-literal fixture`);
      } else {
        passed += 1;
      }
    } else if (lowerRel.includes('bomb') || lowerRel.includes('alias')) {
      const rejected =
        res.status !== 0 ||
        res.readiness === 'blocked' ||
        res.diagnostics.some((d) => String(d.code).includes('ALIAS-BOMB'));
      if (!rejected) {
        failures.push(`[FIXTURE ${rel}] YAML alias bomb was NOT rejected!`);
      } else {
        passed += 1;
      }
    } else {
      // Other negative fixtures (cycle/invalid/malformed): must not crash silently with ready
      if (res.readiness === 'ready') {
        failures.push(`[FIXTURE ${rel}] Negative fixture unexpectedly returned readiness='ready'`);
      } else {
        passed += 1;
      }
    }
  }

  // 3. Built-in YAML Alias Bomb ("billion laughs") rejection test
  const aliasBombYaml = `a: &a ["lol", "lol", "lol", "lol", "lol", "lol", "lol", "lol", "lol"]
b: &b [*a, *a, *a, *a, *a, *a, *a, *a, *a]
c: &c [*b, *b, *b, *b, *b, *b, *b, *b, *b]
d: &d [*c, *c, *c, *c, *c, *c, *c, *c, *c]
e: &e [*d, *d, *d, *d, *d, *d, *d, *d, *d]
f: &f [*e, *e, *e, *e, *e, *e, *e, *e, *e]
g: &g [*f, *f, *f, *f, *f, *f, *f, *f, *f]
`;
  const bombRes = runCliConvert(cliBin, cliMode, {
    from: 'github-actions',
    to: 'gitlab-ci',
    inputContent: aliasBombYaml,
    tmpDir,
  });
  const bombRejected =
    bombRes.status !== 0 ||
    bombRes.readiness === 'blocked' ||
    bombRes.diagnostics.some((d) => String(d.code).includes('ALIAS-BOMB') || String(d.code).includes('YAML'));
  if (!bombRejected || bombRes.durationMs > 5000) {
    failures.push(
      `[SEC-ALIAS-BOMB] Alias bomb was not cleanly rejected fast (status=${bombRes.status}, readiness=${bombRes.readiness}, ms=${bombRes.durationMs})`
    );
  } else {
    passed += 1;
  }

  // 4. Built-in Approval Gate & Permissions Loss blocker test
  const gatedGha = `name: Gated Production Deploy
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
      url: https://app.example.invalid
    steps:
      - name: Deploy
        env:
          DEPLOY_TOKEN: \${{ secrets.DEPLOY_TOKEN }}
        run: ./deploy.sh
`;
  for (const target of [
    'gitlab-ci',
    'woodpecker-ci',
    'drone-ci',
    'jenkins-declarative',
    'azure-pipelines',
    'bitbucket-pipelines',
    'circleci',
    'tekton',
    'argo-workflows',
  ]) {
    const res = runCliConvert(cliBin, cliMode, {
      from: 'github-actions',
      to: target,
      inputContent: gatedGha,
      tmpDir,
    });
    const codes = new Set(res.diagnostics.map((d) => d.code));
    const hasApprovalBlocker =
      codes.has('PL-SEC-APPROVAL-GATE') ||
      res.diagnostics.some((d) => String(d.code).includes('APPROVAL') || String(d.code).includes('ENV'));
    const hasPermBlocker =
      codes.has('PL-SEC-PERMISSIONS-LOSS') ||
      res.diagnostics.some((d) => String(d.code).includes('PERM'));

    if (res.readiness !== 'blocked') {
      failures.push(
        `[SEC-GATES -> ${target}] Expected readiness 'blocked' for approval gate + permissions loss, got '${res.readiness}' (codes: ${[...codes].join(', ')})`
      );
    } else if (!hasApprovalBlocker && !hasPermBlocker) {
      failures.push(
        `[SEC-GATES -> ${target}] Missing PL-SEC-APPROVAL-GATE / PL-SEC-PERMISSIONS-LOSS diagnostic (codes: ${[...codes].join(', ')})`
      );
    } else {
      passed += 1;
    }
  }

  // 5. Built-in Scripted Jenkinsfile static-only analysis negative test (never executed, always blocked)
  const scriptedJenkinsfile = `node('linux') {
    stage('Build') {
        withEnv(["API_TOKEN=${SYNTHETIC_SECRET_TOKEN}"]) {
            sh 'echo hi'
        }
    }
}
`;
  const scriptedRes = runCliConvert(cliBin, cliMode, {
    from: 'jenkins-declarative',
    to: 'github-actions',
    inputContent: scriptedJenkinsfile,
    tmpDir,
  });
  const scriptedCombined = `${scriptedRes.outputYaml}\n${scriptedRes.stdout}\n${scriptedRes.stderr}`;
  const scriptedLeaked = scriptedCombined.includes(SYNTHETIC_SECRET_TOKEN);
  const scriptedCodes = new Set(scriptedRes.diagnostics.map((d) => d.code));
  if (scriptedLeaked) {
    failures.push('[SEC-SCRIPTED-JENKINS] CRITICAL: Literal secret value leaked into Scripted Jenkinsfile CLI output!');
  } else if (!scriptedCodes.has('PL-JENKINS-SCRIPTED-STATIC')) {
    failures.push(
      `[SEC-SCRIPTED-JENKINS] Missing PL-JENKINS-SCRIPTED-STATIC diagnostic (codes: ${[...scriptedCodes].join(', ')})`
    );
  } else if (!scriptedCodes.has('PL-SEC-SECRET-LITERAL')) {
    failures.push(
      `[SEC-SCRIPTED-JENKINS] Missing PL-SEC-SECRET-LITERAL diagnostic (codes: ${[...scriptedCodes].join(', ')})`
    );
  } else if (scriptedRes.readiness !== 'blocked') {
    failures.push(
      `[SEC-SCRIPTED-JENKINS] Expected readiness 'blocked', got '${scriptedRes.readiness}'`
    );
  } else {
    passed += 1;
  }

  // 6. Drone CI privileged + literal secret negative test (uses fixtures/security/drone-privileged-secret.yml when present)
  const dronePrivFixture = path.join(FIXTURES_DIR, 'security', 'drone-privileged-secret.yml');
  const dronePrivYaml = fs.existsSync(dronePrivFixture)
    ? fs.readFileSync(dronePrivFixture, 'utf8')
    : `kind: pipeline
type: docker
name: privileged-secret-negative

steps:
  - name: release
    image: alpine:3.21
    privileged: true
    environment:
      DEPLOY_TOKEN: "${SYNTHETIC_SECRET_TOKEN}"
    commands:
      - echo "releasing"
`;
  const droneLiterals = fs.existsSync(dronePrivFixture)
    ? extractSyntheticLiterals(dronePrivYaml)
    : [SYNTHETIC_SECRET_TOKEN];
  const dronePrivRes = runCliConvert(cliBin, cliMode, {
    from: 'drone-ci',
    to: 'github-actions',
    ...(fs.existsSync(dronePrivFixture)
      ? { inputFile: dronePrivFixture }
      : { inputContent: dronePrivYaml }),
    tmpDir,
  });
  const droneCombined = `${dronePrivRes.outputYaml}\n${dronePrivRes.stdout}\n${dronePrivRes.stderr}`;
  const droneLeaked = droneLiterals.find((lit) => droneCombined.includes(lit));
  const droneCodes = new Set(dronePrivRes.diagnostics.map((d) => d.code));
  if (droneLeaked) {
    failures.push('[SEC-DRONE-PRIVILEGED] CRITICAL: Literal secret value leaked into Drone CI CLI output!');
  } else if (!droneCodes.has('PL-SEC-SECRET-LITERAL')) {
    failures.push(
      `[SEC-DRONE-PRIVILEGED] Missing PL-SEC-SECRET-LITERAL diagnostic (codes: ${[...droneCodes].join(', ')})`
    );
  } else if (!droneCodes.has('PL-SEC-PERMISSIONS-LOSS')) {
    failures.push(
      `[SEC-DRONE-PRIVILEGED] Missing PL-SEC-PERMISSIONS-LOSS diagnostic (codes: ${[...droneCodes].join(', ')})`
    );
  } else if (dronePrivRes.readiness !== 'blocked') {
    failures.push(
      `[SEC-DRONE-PRIVILEGED] Expected readiness 'blocked', got '${dronePrivRes.readiness}'`
    );
  } else {
    passed += 1;
  }

  // 7. Bitbucket Pipelines OIDC + literal secret negative test (uses fixtures/security/bitbucket-oidc-secret.yml when present)
  const bbOidcFixture = path.join(FIXTURES_DIR, 'security', 'bitbucket-oidc-secret.yml');
  const bbOidcYaml = fs.existsSync(bbOidcFixture)
    ? fs.readFileSync(bbOidcFixture, 'utf8')
    : `image: node:22-alpine

pipelines:
  branches:
    main:
      - step:
          name: Deploy with OIDC
          deployment: production
          trigger: manual
          oidc: true
          script:
            - export DEPLOY_TOKEN="${SYNTHETIC_SECRET_TOKEN}"
            - ./scripts/deploy.sh --env production
`;
  const bbLiterals = fs.existsSync(bbOidcFixture)
    ? extractSyntheticLiterals(bbOidcYaml)
    : [SYNTHETIC_SECRET_TOKEN];
  const bbOidcRes = runCliConvert(cliBin, cliMode, {
    from: 'bitbucket-pipelines',
    to: 'github-actions',
    ...(fs.existsSync(bbOidcFixture)
      ? { inputFile: bbOidcFixture }
      : { inputContent: bbOidcYaml }),
    tmpDir,
  });
  const bbCombined = `${bbOidcRes.outputYaml}\n${bbOidcRes.stdout}\n${bbOidcRes.stderr}`;
  const bbLeaked = bbLiterals.find((lit) => bbCombined.includes(lit));
  const bbCodes = new Set(bbOidcRes.diagnostics.map((d) => d.code));
  if (bbLeaked) {
    failures.push('[SEC-BITBUCKET-OIDC] CRITICAL: Literal secret value leaked into Bitbucket Pipelines CLI output!');
  } else if (!bbCodes.has('PL-SEC-SECRET-LITERAL')) {
    failures.push(
      `[SEC-BITBUCKET-OIDC] Missing PL-SEC-SECRET-LITERAL diagnostic (codes: ${[...bbCodes].join(', ')})`
    );
  } else if (bbOidcRes.readiness !== 'blocked') {
    failures.push(
      `[SEC-BITBUCKET-OIDC] Expected readiness 'blocked', got '${bbOidcRes.readiness}'`
    );
  } else {
    passed += 1;
  }

  // 8. Argo Workflows privileged securityContext + literal secret negative test (uses fixtures/security/argo-privileged-secret.yaml when present)
  const argoPrivFixtureYaml = path.join(FIXTURES_DIR, 'security', 'argo-privileged-secret.yaml');
  const argoPrivFixtureYml = path.join(FIXTURES_DIR, 'security', 'argo-privileged-secret.yml');
  const argoPrivFixture = fs.existsSync(argoPrivFixtureYaml)
    ? argoPrivFixtureYaml
    : fs.existsSync(argoPrivFixtureYml)
      ? argoPrivFixtureYml
      : null;
  const argoPrivYaml = argoPrivFixture
    ? fs.readFileSync(argoPrivFixture, 'utf8')
    : `apiVersion: argoproj.io/v1alpha1
kind: Workflow
metadata:
  generateName: privileged-secret-negative-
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
            value: "${SYNTHETIC_SECRET_TOKEN}"
        command: [sh, -c]
        args: ["echo releasing"]
`;
  const argoLiterals = argoPrivFixture
    ? extractSyntheticLiterals(argoPrivYaml)
    : [SYNTHETIC_SECRET_TOKEN];
  const argoPrivRes = runCliConvert(cliBin, cliMode, {
    from: 'argo-workflows',
    to: 'github-actions',
    ...(argoPrivFixture
      ? { inputFile: argoPrivFixture }
      : { inputContent: argoPrivYaml }),
    tmpDir,
  });
  const argoCombined = `${argoPrivRes.outputYaml}\n${argoPrivRes.stdout}\n${argoPrivRes.stderr}`;
  const argoLeaked = argoLiterals.find((lit) => argoCombined.includes(lit));
  const argoCodes = new Set(argoPrivRes.diagnostics.map((d) => d.code));
  if (argoLeaked) {
    failures.push('[SEC-ARGO-PRIVILEGED] CRITICAL: Literal secret value leaked into Argo Workflows CLI output!');
  } else if (!argoCodes.has('PL-SEC-SECRET-LITERAL')) {
    failures.push(
      `[SEC-ARGO-PRIVILEGED] Missing PL-SEC-SECRET-LITERAL diagnostic (codes: ${[...argoCodes].join(', ')})`
    );
  } else if (!argoCodes.has('PL-SEC-PERMISSIONS-LOSS')) {
    failures.push(
      `[SEC-ARGO-PRIVILEGED] Missing PL-SEC-PERMISSIONS-LOSS diagnostic (codes: ${[...argoCodes].join(', ')})`
    );
  } else if (argoPrivRes.readiness !== 'blocked') {
    failures.push(
      `[SEC-ARGO-PRIVILEGED] Expected readiness 'blocked', got '${argoPrivRes.readiness}'`
    );
  } else {
    passed += 1;
  }

  return { passed, failures };
}

// ---------------------------------------------------------------------------
// Main Runner
// ---------------------------------------------------------------------------

function main() {
  console.log('=== ZeroLog Pipeline Converter — Native Linter & Security Verifier ===');
  console.log(`CLI binary:      ${CLI_BIN}`);
  console.log(`actionlint:      ${ACTIONLINT_BIN} (GitHub, Forgejo, Gitea Actions)`);
  console.log(`woodpecker-cli:  ${WOODPECKER_BIN}`);
  console.log(`GitLab schema:   ${GITLAB_SCHEMA_PATH}`);
  console.log('Drone linter:    Drone CI 1.x static schema & DAG validator (built-in)');
  console.log('Jenkins linter:  Declarative static validator (built-in)');
  console.log('Azure linter:    Azure DevOps Pipelines static schema & DAG validator (built-in)');
  console.log('Bitbucket lint:  Bitbucket Pipelines static schema & DAG validator (built-in)');
  console.log('CircleCI lint:   CircleCI 2.1 static schema & DAG validator (built-in)');
  console.log('Tekton lint:     Tekton Pipelines v1/v1beta1 static schema & DAG validator (built-in)');
  console.log('Argo lint:       Argo Workflows v1alpha1 static schema & DAG validator (built-in)');
  console.log('');

  for (const bin of [CLI_BIN, ACTIONLINT_BIN, WOODPECKER_BIN]) {
    if (!fs.existsSync(bin)) {
      console.error(`FAIL: Required binary not found: ${bin}`);
      process.exit(1);
    }
  }

  const cliMode = detectCliMode(CLI_BIN);
  const validateGitLab = createGitLabValidator();
  const { goldenByPlatform, negativeFiles } = discoverFixtures();

  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'zl-pipeline-verify-'));
  const failures = [];
  let matrixPassCount = 0;
  let matrixTotalCount = 0;
  let directionsCovered = 0;

  try {
    // 1. Verify all 132 conversion directions across Golden Fixtures
    for (const [src, dst] of DIRECTIONS) {
      const files = goldenByPlatform[src] || [];
      if (files.length === 0) {
        failures.push(`[MATRIX ${src} -> ${dst}] No golden fixtures found for source platform '${src}' in ${FIXTURES_DIR}`);
        continue;
      }

      let dirAllPass = true;
      for (const fixtureFile of files) {
        matrixTotalCount += 1;
        const relFixture = path.relative(ROOT_DIR, fixtureFile);
        const sourceYaml = fs.readFileSync(fixtureFile, 'utf8');
        const sourceSecrets = extractSecretNamesFromSource(sourceYaml, src);
        const tag = `${src}-to-${dst}-${path.basename(fixtureFile, path.extname(fixtureFile))}`;

        const res = runCliConvert(CLI_BIN, cliMode, {
          from: src,
          to: dst,
          inputFile: fixtureFile,
          tmpDir,
        });

        if (res.status !== 0 && !res.outputYaml.trim()) {
          failures.push(`[${src} -> ${dst}] ${relFixture}: CLI failed (rc=${res.status}): ${res.stderr.trim()}`);
          dirAllPass = false;
          continue;
        }

        if (!res.outputYaml || !res.outputYaml.trim()) {
          failures.push(`[${src} -> ${dst}] ${relFixture}: Empty output`);
          dirAllPass = false;
          continue;
        }

        // Native linter validation
        let lintResult;
        if (dst === 'github-actions' || dst === 'forgejo-actions' || dst === 'gitea-actions') {
          lintResult = validateWithActionlint(res.outputYaml, dst, tmpDir, tag);
        } else if (dst === 'woodpecker-ci') {
          lintResult = validateWithWoodpeckerLint(res.outputYaml, tmpDir, tag);
        } else if (dst === 'gitlab-ci') {
          lintResult = validateWithGitLabSchema(res.outputYaml, validateGitLab);
        } else if (dst === 'drone-ci') {
          lintResult = validateDroneCi(res.outputYaml);
        } else if (dst === 'jenkins-declarative') {
          lintResult = validateJenkinsDeclarative(res.outputYaml);
        } else if (dst === 'azure-pipelines') {
          lintResult = validateAzurePipelines(res.outputYaml);
        } else if (dst === 'bitbucket-pipelines') {
          lintResult = validateBitbucketPipelines(res.outputYaml);
        } else if (dst === 'circleci') {
          lintResult = validateCircleCi(res.outputYaml);
        } else if (dst === 'tekton') {
          lintResult = validateTekton(res.outputYaml);
        } else if (dst === 'argo-workflows') {
          lintResult = validateArgoWorkflows(res.outputYaml);
        } else {
          lintResult = { ok: false, errors: [`No native linter registered for target platform '${dst}'`] };
        }

        if (!lintResult.ok) {
          failures.push(
            `[LINT ${src} -> ${dst}] ${relFixture}:\n  - ${lintResult.errors.join('\n  - ')}`
          );
          dirAllPass = false;
          continue;
        }

        // Synthetic DAG / Runner dry-run
        const dryRun = runSyntheticDagDryRun(res.outputYaml, dst, sourceSecrets);
        if (!dryRun.ok) {
          failures.push(
            `[DRY-RUN ${src} -> ${dst}] ${relFixture}:\n  - ${dryRun.errors.join('\n  - ')}`
          );
          dirAllPass = false;
          continue;
        }

        matrixPassCount += 1;
        const waveSummary = dryRun.waves.map((w, i) => `W${i + 1}[${w.join(',')}]`).join(' -> ');
        console.log(
          `  PASS  ${src.padEnd(19)} -> ${dst.padEnd(19)} | ${path.basename(fixtureFile).padEnd(28)} | lint=OK | dag=${waveSummary}`
        );
      }

      if (dirAllPass) {
        directionsCovered += 1;
      }
    }

    console.log('');
    console.log('--- Running Security Negative Checks ---');
    const secResult = runSecurityNegativeTests(CLI_BIN, cliMode, negativeFiles, tmpDir);
    failures.push(...secResult.failures);
    console.log(`  Security negative checks passed: ${secResult.passed}, failed: ${secResult.failures.length}`);

    console.log('');
    console.log('--- Running CLI v0.14.0 SARIF 2.1.0 & Mermaid Export Checks ---');
    const cliExportFailures = [];
    const secretFixturePath = path.join(FIXTURES_DIR, 'security', 'secret-literal-leak.yml');
    const goldenGhaPath = path.join(FIXTURES_DIR, 'github-actions', 'ci-cd.yml');
    const convertSarifPath = path.join(tmpDir, 'exports', 'convert-audit.sarif.json');
    const convertMermaidPath = path.join(tmpDir, 'exports', 'execution-dag.mmd');
    const validateSarifPath = path.join(tmpDir, 'exports', 'validate-audit-de.sarif.json');

    // 1. convert --sarif --mermaid on secret-literal-leak fixture (must be zero-secret)
    const convProc = spawnSync(
      CLI_BIN,
      [
        'convert',
        '--from', 'github-actions',
        '--to', 'gitlab-ci',
        '--input', secretFixturePath,
        '--json',
        '--sarif', convertSarifPath,
        '--mermaid', convertMermaidPath,
      ],
      { encoding: 'utf8', timeout: 15_000 }
    );
    const leakedSecretValues = [
      'gh' + 'p_SyntheticTestTokenValue1234567890abcd',
      'SuperSecretSyntheticPassword99',
      'AKIAIOSFODNN7EXAMPLE',
      'sk_' + 'live_SyntheticStripeKey1234567890',
      'glp' + 'at-SyntheticGitLabToken987654',
    ];
    if (!fs.existsSync(convertSarifPath)) {
      cliExportFailures.push(`[CLI-SARIF-CONVERT] Missing SARIF file at ${convertSarifPath} (rc=${convProc.status}): ${convProc.stderr}`);
    } else {
      const sarifRaw = fs.readFileSync(convertSarifPath, 'utf8');
      for (const secretVal of leakedSecretValues) {
        if (sarifRaw.includes(secretVal)) {
          cliExportFailures.push(`[CLI-SARIF-CONVERT] CRITICAL: Secret literal leaked into SARIF file!`);
        }
      }
      try {
        const sarif = JSON.parse(sarifRaw);
        if (sarif.version !== '2.1.0' || !Array.isArray(sarif.runs) || sarif.runs.length !== 1) {
          cliExportFailures.push(`[CLI-SARIF-CONVERT] Invalid SARIF 2.1.0 envelope`);
        } else if (!sarif.runs[0].results.some((r) => r.ruleId === 'PL-SEC-SECRET-LITERAL')) {
          cliExportFailures.push(`[CLI-SARIF-CONVERT] Missing PL-SEC-SECRET-LITERAL finding in convert SARIF`);
        }
      } catch (e) {
        cliExportFailures.push(`[CLI-SARIF-CONVERT] Invalid JSON: ${e.message}`);
      }
    }
    if (!fs.existsSync(convertMermaidPath)) {
      cliExportFailures.push(`[CLI-MERMAID-CONVERT] Missing Mermaid DAG file at ${convertMermaidPath}`);
    } else {
      const mmdRaw = fs.readFileSync(convertMermaidPath, 'utf8');
      if (!mmdRaw.includes('flowchart LR')) {
        cliExportFailures.push(`[CLI-MERMAID-CONVERT] Mermaid export missing 'flowchart LR'`);
      }
      for (const secretVal of leakedSecretValues) {
        if (mmdRaw.includes(secretVal)) {
          cliExportFailures.push(`[CLI-MERMAID-CONVERT] CRITICAL: Secret literal leaked into Mermaid file!`);
        }
      }
    }

    // 2. validate --sarif --lang de on secret-literal-leak fixture (zero-secret, zero eszett)
    const valProc = spawnSync(
      CLI_BIN,
      [
        'validate',
        '--platform', 'github-actions',
        '--input', secretFixturePath,
        '--json',
        '--lang', 'de',
        '--sarif', validateSarifPath,
      ],
      { encoding: 'utf8', timeout: 15_000 }
    );
    if (!fs.existsSync(validateSarifPath)) {
      cliExportFailures.push(`[CLI-SARIF-VALIDATE] Missing validate SARIF file at ${validateSarifPath} (rc=${valProc.status}): ${valProc.stderr}`);
    } else {
      const valSarifRaw = fs.readFileSync(validateSarifPath, 'utf8');
      if (valSarifRaw.includes('ß')) {
        cliExportFailures.push(`[CLI-SARIF-VALIDATE] DE-CH validate SARIF contains forbidden eszett`);
      }
      for (const secretVal of leakedSecretValues) {
        if (valSarifRaw.includes(secretVal)) {
          cliExportFailures.push(`[CLI-SARIF-VALIDATE] CRITICAL: Secret literal leaked into validate SARIF!`);
        }
      }
      try {
        const valSarif = JSON.parse(valSarifRaw);
        if (valSarif.version !== '2.1.0' || !valSarif.runs?.[0]?.results?.some((r) => r.ruleId === 'PL-SEC-SECRET-LITERAL')) {
          cliExportFailures.push(`[CLI-SARIF-VALIDATE] Missing PL-SEC-SECRET-LITERAL in validate SARIF`);
        }
      } catch (e) {
        cliExportFailures.push(`[CLI-SARIF-VALIDATE] Invalid JSON: ${e.message}`);
      }
    }

    // 3. convert --mermaid on golden GitHub Actions fixture (dependency arrows + wave subgraphs)
    const goldenMermaidPath = path.join(tmpDir, 'exports', 'golden-dag.mmd');
    spawnSync(
      CLI_BIN,
      [
        'convert',
        '--from', 'github-actions',
        '--to', 'gitlab-ci',
        '--input', goldenGhaPath,
        '--mermaid', goldenMermaidPath,
      ],
      { encoding: 'utf8', timeout: 15_000 }
    );
    if (!fs.existsSync(goldenMermaidPath)) {
      cliExportFailures.push(`[CLI-MERMAID-GOLDEN] Missing golden Mermaid DAG file`);
    } else {
      const goldenMmd = fs.readFileSync(goldenMermaidPath, 'utf8');
      if (!goldenMmd.includes('subgraph wave_1["Wave 1"]') || !goldenMmd.includes('-->')) {
        cliExportFailures.push(`[CLI-MERMAID-GOLDEN] Golden Mermaid DAG missing waves or dependency arrows`);
      }
    }

    failures.push(...cliExportFailures);
    console.log(`  CLI SARIF/Mermaid export checks: ${cliExportFailures.length === 0 ? '4/4 passed' : `${4 - cliExportFailures.length}/4 passed, ${cliExportFailures.length} failed`}`);

    console.log('');
    console.log('=== Verification Summary ===');
    console.log(`Directions fully green: ${directionsCovered}/${DIRECTIONS.length}`);
    console.log(`Fixture conversions:    ${matrixPassCount}/${matrixTotalCount}`);
    console.log(`Security negatives:     ${secResult.passed} passed, ${secResult.failures.length} failed`);
    console.log(`CLI SARIF/Mermaid:      ${4 - cliExportFailures.length}/4 passed, ${cliExportFailures.length} failed`);

    if (failures.length > 0) {
      console.error('\nFAILURES:');
      for (const f of failures) {
        console.error(`  * ${f}`);
      }
      process.exit(1);
    }

    console.log('\nALL NATIVE LINTER, DAG DRY-RUN, SECURITY NEGATIVE, AND CLI EXPORT CHECKS PASSED.');
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
}

main();
