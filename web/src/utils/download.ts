import type { ConvertResponse, Lang, SupplyChainRef } from '../types';

export function downloadTextFile(filename: string, content: string, mimeType: string): void {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  document.body.appendChild(anchor);
  anchor.click();
  document.body.removeChild(anchor);
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function copyToClipboard(text: string): Promise<boolean> {
  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall back below
    }
  }

  try {
    const textarea = document.createElement('textarea');
    textarea.value = text;
    textarea.setAttribute('readonly', 'true');
    textarea.className = 'sr-only';
    document.body.appendChild(textarea);
    textarea.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(textarea);
    return ok;
  } catch {
    return false;
  }
}

export function buildMigrationBundleJson(result: ConvertResponse): string {
  const bundle = {
    schema: 'zerolog-pipeline-migration-bundle/v1',
    exported_at: new Date().toISOString(),
    engine_version: result.engine_version,
    ir_schema_version: result.ir_schema_version,
    manifest: result.manifest,
    output_yaml: result.output_yaml,
    summary: result.summary,
    diagnostics: result.diagnostics,
    feature_matrix: result.feature_matrix,
    supply_chain_refs: result.supply_chain_refs,
    secret_checklist: result.secret_checklist,
    dag_preview: result.dag_preview,
    report_markdown_en: result.report_markdown_en,
    report_markdown_de: result.report_markdown_de,
    rollback_guide_en: result.rollback_guide_en,
    rollback_guide_de: result.rollback_guide_de,
  };
  return JSON.stringify(bundle, null, 2);
}

export function buildPrChecklistMarkdown(result: ConvertResponse, lang: Lang): string {
  const isDe = lang === 'de';
  const lines: string[] = [];

  lines.push(
    isDe
      ? `## Pipeline-Migrations-Checkliste (${result.source_platform} -> ${result.target_platform})`
      : `## Pipeline Migration Checklist (${result.source_platform} -> ${result.target_platform})`
  );
  lines.push('');
  lines.push(
    isDe
      ? `- **Zieldatei:** \`${result.target_filename}\``
      : `- **Target file:** \`${result.target_filename}\``
  );
  lines.push(
    isDe
      ? `- **Bereitschaft:** \`${result.readiness}\` (Jobs: ${result.summary.jobs_total}, Schritte: ${result.summary.steps_total}, Blocker: ${result.summary.blocked_count})`
      : `- **Readiness:** \`${result.readiness}\` (Jobs: ${result.summary.jobs_total}, Steps: ${result.summary.steps_total}, Blockers: ${result.summary.blocked_count})`
  );
  if (result.dag_preview) {
    lines.push(
      isDe
        ? `- **Ausführungs-DAG:** ${result.dag_preview.total_waves} Wellen, ${result.dag_preview.total_edges} Abhängigkeiten, kritischer Pfad ${result.dag_preview.critical_path_len}`
        : `- **Execution DAG:** ${result.dag_preview.total_waves} waves, ${result.dag_preview.total_edges} dependencies, critical path ${result.dag_preview.critical_path_len}`
    );
  }
  lines.push('');

  const blockersAndWarnings = result.diagnostics.filter(
    (d) => d.severity === 'blocker' || d.severity === 'warning' || d.status === 'blocked'
  );
  lines.push(
    isDe ? '### 1. Sicherheits- & Kompatibilitätsprüfungen' : '### 1. Security & Compatibility Checks'
  );
  if (blockersAndWarnings.length === 0) {
    lines.push(
      isDe
        ? '- [x] Keine Blocker oder Warnungen erkannt.'
        : '- [x] No blockers or warnings reported.'
    );
  } else {
    for (const diag of blockersAndWarnings) {
      const msg = isDe && diag.message_de ? diag.message_de : diag.message_en;
      const rem = isDe && diag.manual_step_de ? diag.manual_step_de : diag.manual_step_en;
      const tag = diag.severity === 'blocker' || diag.status === 'blocked' ? 'BLOCKER' : 'WARNING';
      const suffix = rem ? ` — ${rem}` : '';
      lines.push(`- [ ] **[${tag}] \`${diag.code}\`**: ${msg}${suffix}`);
    }
  }
  lines.push('');

  const secrets = result.secret_checklist?.items ?? [];
  lines.push(
    isDe
      ? '### 2. Secrets auf Zielplattform einrichten (ohne Secret-Werte)'
      : '### 2. Target-Platform Secrets Setup (Zero Secret Values)'
  );
  if (secrets.length === 0) {
    lines.push(
      isDe
        ? '- [x] Keine Secret-Referenzen in dieser Pipeline erkannt.'
        : '- [x] No secret references detected in this pipeline.'
    );
  } else {
    for (const item of secrets) {
      const rotate = item.was_redacted_literal
        ? isDe
          ? ' **[SOFORT ROTIEREN]**'
          : ' **[ROTATE IMMEDIATELY]**'
        : '';
      lines.push(
        `- [ ] \`${item.name}\`${rotate} (${item.used_in_jobs.join(', ')}) — \`${item.target_cli_command}\``
      );
    }
  }
  lines.push('');

  const unpinned = (result.supply_chain_refs ?? []).filter(
    (ref) => ref.pin_status === 'unpinned_floating' || ref.pin_status === 'version_tagged'
  );
  lines.push(
    isDe ? '### 3. Supply-Chain-Pins prüfen' : '### 3. Supply-Chain Pin Verification'
  );
  if (unpinned.length === 0) {
    lines.push(
      isDe
        ? '- [x] Alle erkannten externen Referenzen sind SHA-gepinnt oder lokal.'
        : '- [x] All detected external references are SHA-pinned or local.'
    );
  } else {
    for (const ref of unpinned) {
      lines.push(
        `- [ ] \`${ref.kind}\` \`${ref.reference}\` (\`${ref.pin_status}\`, ${ref.location})`
      );
    }
  }
  lines.push('');
  lines.push(
    isDe
      ? '_Erstellt lokal im Browser mit ZeroLog Pipeline Converter (keine Server-Uploads, keine Secret-Werte)._'
      : '_Generated locally in browser by ZeroLog Pipeline Converter (zero server uploads, zero secret values)._'
  );

  return lines.join('\n') + '\n';
}

function sanitizeMermaidId(raw: string, fallbackIndex: number): string {
  const cleaned = raw.replace(/[^A-Za-z0-9_]/g, '_').replace(/^_+/, '');
  if (!cleaned) return `job_${fallbackIndex}`;
  return /^[0-9]/.test(cleaned) ? `j_${cleaned}` : cleaned;
}

function escapeMermaidLabel(text: string): string {
  return text.replace(/"/g, "'").replace(/[\r\n]+/g, ' ').trim();
}

export function buildDagMermaid(result: ConvertResponse): string {
  const dag = result.dag_preview;
  const lines: string[] = [
    `%% ZeroLog Pipeline Converter — Execution DAG (${result.source_platform} -> ${result.target_platform})`,
    '%% Generated locally in browser — zero server uploads, zero secret values',
    'flowchart LR',
  ];

  if (!dag || dag.waves.length === 0) {
    lines.push('  empty["No jobs extracted"]');
    return lines.join('\n') + '\n';
  }

  const idMap = new Map<string, string>();
  let seq = 0;
  for (const wave of dag.waves) {
    for (const job of wave.jobs) {
      let candidate = sanitizeMermaidId(job.id, seq);
      while ([...idMap.values()].includes(candidate)) {
        seq += 1;
        candidate = `${sanitizeMermaidId(job.id, seq)}_${seq}`;
      }
      idMap.set(job.id, candidate);
      seq += 1;
    }
  }

  const waveOffset = dag.waves[0]?.wave_index === 0 ? 1 : 0;
  for (const wave of dag.waves) {
    const waveNum = wave.wave_index + waveOffset;
    lines.push(`  subgraph wave_${waveNum}["Wave ${waveNum}"]`);
    for (const job of wave.jobs) {
      const nodeId = idMap.get(job.id) ?? sanitizeMermaidId(job.id, seq++);
      const tags: string[] = [`${job.steps_count} steps`];
      if (job.has_approval_gate) tags.push('Approval Gate');
      if (job.has_matrix) tags.push('Matrix');
      if (job.environment) tags.push(`env:${job.environment}`);
      const label = escapeMermaidLabel(`${job.name} (${tags.join(', ')})`);
      lines.push(`    ${nodeId}["${label}"]`);
    }
    lines.push('  end');
  }

  for (const wave of dag.waves) {
    for (const job of wave.jobs) {
      const targetId = idMap.get(job.id);
      if (!targetId) continue;
      for (const dep of job.depends_on) {
        const depId = idMap.get(dep);
        if (depId) {
          lines.push(`  ${depId} --> ${targetId}`);
        }
      }
    }
  }

  return lines.join('\n') + '\n';
}

function escapeCsvCell(raw: string): string {
  const str = String(raw ?? '');
  const neutralized = /^[=+\-@\t\r]/.test(str) ? `'${str}` : str;
  if (/[",\r\n]/.test(neutralized)) {
    return `"${neutralized.replace(/"/g, '""')}"`;
  }
  return neutralized;
}

export function buildSupplyChainCsv(refs: SupplyChainRef[], lang: Lang): string {
  const header = ['kind', 'reference', 'pin_status', 'risk', 'location', 'recommendation'];
  const rows = [header.join(',')];
  for (const ref of refs) {
    const rec =
      lang === 'de' && ref.recommendation_de ? ref.recommendation_de : ref.recommendation_en;
    rows.push(
      [
        escapeCsvCell(ref.kind),
        escapeCsvCell(ref.reference),
        escapeCsvCell(ref.pin_status),
        escapeCsvCell(ref.risk),
        escapeCsvCell(ref.location),
        escapeCsvCell(rec),
      ].join(',')
    );
  }
  return rows.join('\n') + '\n';
}

const DEFAULT_SOURCE_ARTIFACT_URI: Record<string, string> = {
  'github-actions': '.github/workflows/pipeline.yml',
  'gitlab-ci': '.gitlab-ci.yml',
  'forgejo-actions': '.forgejo/workflows/pipeline.yml',
  'gitea-actions': '.gitea/workflows/pipeline.yml',
  'woodpecker-ci': '.woodpecker.yml',
  'drone-ci': '.drone.yml',
  'jenkins-declarative': 'Jenkinsfile',
  'azure-pipelines': 'azure-pipelines.yml',
  'bitbucket-pipelines': 'bitbucket-pipelines.yml',
  circleci: '.circleci/config.yml',
  tekton: 'pipeline.yaml',
  'argo-workflows': 'workflow.yaml',
};

type SarifLevel = 'error' | 'warning' | 'note';

interface SarifRule {
  id: string;
  name: string;
  shortDescription: { text: string };
  help?: { text: string };
  defaultConfiguration: { level: SarifLevel };
  properties: {
    tags: string[];
  };
}

interface SarifResult {
  ruleId: string;
  level: SarifLevel;
  message: { text: string };
  locations: Array<{
    physicalLocation: {
      artifactLocation: { uri: string };
      region?: { startLine: number };
    };
  }>;
  properties: Record<string, string | number | boolean>;
}

function mapDiagnosticToSarifLevel(severity: string, status: string): SarifLevel {
  if (severity === 'blocker' || status === 'blocked') return 'error';
  if (severity === 'warning' || status === 'unsupported' || status === 'partial') return 'warning';
  return 'note';
}

export function buildSarifReport(result: ConvertResponse, lang: Lang): string {
  const isDe = lang === 'de';
  const sourceUri =
    DEFAULT_SOURCE_ARTIFACT_URI[result.source_platform] ?? `${result.source_platform}-pipeline.yml`;

  const ruleMap = new Map<string, SarifRule>();
  const sarifResults: SarifResult[] = [];

  for (const diag of result.diagnostics) {
    const level = mapDiagnosticToSarifLevel(diag.severity, diag.status);
    const msg = (isDe && diag.message_de ? diag.message_de : diag.message_en).trim();
    const rem = (isDe && diag.manual_step_de ? diag.manual_step_de : diag.manual_step_en).trim();
    const isSec = diag.code.startsWith('PL-SEC-') || diag.code.startsWith('PL-JENKINS-SCRIPTED');
    const isSupplyChain = diag.code.includes('PIN') || diag.code.includes('ACTION');

    if (!ruleMap.has(diag.code)) {
      const tags = ['ci-migration', result.source_platform, result.target_platform];
      if (isSec) tags.push('security');
      if (isSupplyChain) tags.push('supply-chain');
      const rule: SarifRule = {
        id: diag.code,
        name: diag.code.replace(/[^A-Za-z0-9]/g, ''),
        shortDescription: {
          text: msg || `${diag.code} (${diag.feature})`,
        },
        defaultConfiguration: { level },
        properties: { tags },
      };
      if (rem) {
        rule.help = { text: rem };
      }
      ruleMap.set(diag.code, rule);
    }

    const physicalLocation: SarifResult['locations'][number]['physicalLocation'] = {
      artifactLocation: { uri: sourceUri },
    };
    if (typeof diag.source_line === 'number' && Number.isInteger(diag.source_line) && diag.source_line >= 1) {
      physicalLocation.region = { startLine: diag.source_line };
    }

    sarifResults.push({
      ruleId: diag.code,
      level,
      message: {
        text: rem ? `${msg} (${rem})` : msg,
      },
      locations: [{ physicalLocation }],
      properties: {
        feature: diag.feature,
        status: diag.status,
        severity: diag.severity,
        source_path: diag.source_path,
      },
    });
  }

  for (const ref of result.supply_chain_refs ?? []) {
    if (ref.pin_status !== 'unpinned_floating' && ref.pin_status !== 'version_tagged') {
      continue;
    }
    const isFloating = ref.pin_status === 'unpinned_floating';
    const ruleId = isFloating ? 'PL-SC-UNPINNED-FLOATING' : 'PL-SC-VERSION-TAGGED';
    const level: SarifLevel = isFloating ? 'error' : 'warning';
    const rec = (
      isDe && ref.recommendation_de ? ref.recommendation_de : ref.recommendation_en
    ).trim();

    if (!ruleMap.has(ruleId)) {
      ruleMap.set(ruleId, {
        id: ruleId,
        name: isFloating ? 'SupplyChainUnpinnedFloating' : 'SupplyChainVersionTagged',
        shortDescription: {
          text: isFloating
            ? isDe
              ? 'Ungepinnte oder mutable externe CI/CD-Referenz erkannt'
              : 'Unpinned or floating external CI/CD reference detected'
            : isDe
              ? 'Versions-getaggte externe CI/CD-Referenz ohne SHA-Digest erkannt'
              : 'Version-tagged external CI/CD reference without immutable SHA digest detected',
        },
        help: {
          text: isDe
            ? 'Externe Actions, Container-Images und Templates für reproduzierbare Builds auf unveränderliche SHA-Digests pinnen.'
            : 'Pin external actions, container images, and templates to immutable SHA digests for reproducible supply-chain integrity.',
        },
        defaultConfiguration: { level },
        properties: {
          tags: ['ci-migration', 'security', 'supply-chain'],
        },
      });
    }

    sarifResults.push({
      ruleId,
      level,
      message: {
        text: `${ref.kind} ${ref.reference} (${ref.location}): ${rec}`,
      },
      locations: [
        {
          physicalLocation: {
            artifactLocation: { uri: sourceUri },
          },
        },
      ],
      properties: {
        kind: ref.kind,
        reference: ref.reference,
        pin_status: ref.pin_status,
        risk: ref.risk,
        location: ref.location,
      },
    });
  }

  const sarif = {
    $schema: 'https://json.schemastore.org/sarif-2.1.0.json',
    version: '2.1.0',
    runs: [
      {
        tool: {
          driver: {
            name: 'ZeroLog Pipeline Converter',
            version: result.engine_version || '0.8.0',
            semanticVersion: result.engine_version || '0.8.0',
            informationUri: 'https://pipeline-converter.zerolog.ch/',
            rules: [...ruleMap.values()],
          },
        },
        results: sarifResults,
        properties: {
          ir_schema_version: result.ir_schema_version,
          source_platform: result.source_platform,
          target_platform: result.target_platform,
          target_filename: result.target_filename,
          readiness: result.readiness,
          secret_literals_redacted: result.summary.secret_literals_redacted,
          local_only: true,
        },
      },
    ],
  };

  return JSON.stringify(sarif, null, 2) + '\n';
}

export function sanitizeDownloadBase(targetFilename: string): string {
  const leaf = targetFilename.split('/').pop() || 'pipeline.yml';
  return leaf.replace(/^\.+/, '') || 'pipeline.yml';
}
