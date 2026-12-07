import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react';
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ClipboardList,
  Columns2,
  Copy,
  Download,
  FileCode2,
  FileJson,
  FileText,
  GitBranch,
  Layers,
  Lock,
  Package,
  Search,
  Server,
  ShieldAlert,
  ShieldCheck,
  Table2,
  X,
} from 'lucide-react';
import type {
  ConvertResponse,
  Lang,
  MappingStatus,
  Severity,
  SupplyChainPinStatus,
  SupplyChainRisk,
} from '../types';
import { isPlatform, PLATFORM_MAP } from '../data/platforms';
import { getReadinessCopy, TRANSLATIONS } from '../i18n/translations';
import {
  buildDagMermaid,
  buildMigrationBundleJson,
  buildPrChecklistMarkdown,
  buildSarifReport,
  buildSupplyChainCsv,
  copyToClipboard,
  downloadTextFile,
  sanitizeDownloadBase,
} from '../utils/download';

type ResultTab =
  | 'yaml'
  | 'compare'
  | 'dag'
  | 'diagnostics'
  | 'matrix'
  | 'report-md'
  | 'report-json';

const RESULT_TABS: ResultTab[] = [
  'yaml',
  'compare',
  'dag',
  'diagnostics',
  'matrix',
  'report-md',
  'report-json',
];

function parseTabFromHash(): ResultTab | null {
  if (typeof window === 'undefined') return null;
  const raw = window.location.hash.replace(/^#/, '');
  const match = /^tab=([a-z-]+)$/.exec(raw);
  if (!match) return null;
  const candidate = match[1] as ResultTab;
  return RESULT_TABS.includes(candidate) ? candidate : null;
}

const PIN_FILTER_ORDER: Array<'all' | SupplyChainPinStatus> = [
  'all',
  'unpinned_floating',
  'version_tagged',
  'sha_pinned',
  'local_relative',
];

interface ResultCardProps {
  lang: Lang;
  result: ConvertResponse;
}

const STATUS_BADGE_CLASSES: Record<MappingStatus, string> = {
  exact: 'border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300',
  equivalent_with_conditions: 'border-sky-500/35 bg-sky-500/10 text-sky-700 dark:text-sky-300',
  partial: 'border-amber-500/35 bg-amber-500/10 text-amber-800 dark:text-amber-300',
  unsupported: 'border-orange-500/35 bg-orange-500/10 text-orange-800 dark:text-orange-300',
  blocked: 'border-red-500/40 bg-red-500/10 text-red-700 dark:text-red-300',
  unknown: 'border-border bg-hover text-muted-foreground',
};

const SEVERITY_BADGE_CLASSES: Record<Severity, string> = {
  info: 'border-border bg-hover text-muted-foreground',
  warning: 'border-amber-500/35 bg-amber-500/10 text-amber-800 dark:text-amber-300',
  blocker: 'border-red-600/50 bg-red-600/15 text-red-700 dark:text-red-300 font-bold',
};

const PIN_STATUS_BADGE_CLASSES: Record<SupplyChainPinStatus, string> = {
  sha_pinned: 'border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300',
  version_tagged: 'border-sky-500/35 bg-sky-500/10 text-sky-700 dark:text-sky-300',
  unpinned_floating: 'border-red-500/40 bg-red-500/10 text-red-700 dark:text-red-300',
  local_relative: 'border-border bg-hover text-muted-foreground',
};

const RISK_BADGE_CLASSES: Record<SupplyChainRisk, string> = {
  low: 'border-emerald-500/35 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300',
  medium: 'border-amber-500/35 bg-amber-500/10 text-amber-800 dark:text-amber-300',
  high: 'border-red-600/50 bg-red-600/15 text-red-700 dark:text-red-300 font-bold',
};

const FILTER_ORDER: Array<'all' | MappingStatus> = [
  'all',
  'blocked',
  'unsupported',
  'partial',
  'equivalent_with_conditions',
  'exact',
  'unknown',
];

function splitCodeLines(text: string): string[] {
  if (!text) return [];
  return text.replace(/\r?\n$/, '').split(/\r?\n/);
}

export function ResultCard({ lang, result }: ResultCardProps) {
  const tr = TRANSLATIONS[lang];
  const [activeTab, setActiveTab] = useState<ResultTab>(() => parseTabFromHash() ?? 'yaml');
  const [statusFilter, setStatusFilter] = useState<'all' | MappingStatus>('all');
  const [diagQuery, setDiagQuery] = useState('');
  const [pinFilter, setPinFilter] = useState<'all' | SupplyChainPinStatus>('all');
  const [pinKindFilter, setPinKindFilter] = useState<string>('all');
  const [supplyChainQuery, setSupplyChainQuery] = useState('');
  const [copied, setCopied] = useState(false);
  const [copiedCompareSource, setCopiedCompareSource] = useState(false);
  const [copiedSecretCli, setCopiedSecretCli] = useState<string | null>(null);
  const [copiedMermaid, setCopiedMermaid] = useState(false);
  const [copiedSecretScript, setCopiedSecretScript] = useState(false);
  const [copiedMd, setCopiedMd] = useState(false);
  const [copiedJson, setCopiedJson] = useState(false);
  const [copiedSarif, setCopiedSarif] = useState(false);
  const [jsonFormat, setJsonFormat] = useState<'report' | 'sarif'>('report');
  const [copiedChecklist, setCopiedChecklist] = useState(false);
  const tabRefs = useRef<Partial<Record<ResultTab, HTMLButtonElement | null>>>({});

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const onHashChange = () => {
      const fromHash = parseTabFromHash();
      if (fromHash) setActiveTab(fromHash);
    };
    window.addEventListener('hashchange', onHashChange);
    return () => window.removeEventListener('hashchange', onHashChange);
  }, []);

  useEffect(() => {
    if (typeof window === 'undefined') return;
    const currentHash = window.location.hash;
    const desiredHash = `#tab=${activeTab}`;
    if (activeTab === 'yaml' && !currentHash.startsWith('#tab=')) return;
    if (currentHash === desiredHash) return;
    try {
      const url = new URL(window.location.href);
      url.hash = desiredHash;
      window.history.replaceState({}, '', `${url.pathname}${url.search}${url.hash}`);
    } catch {
      // Ignore history API restrictions in embedded frames
    }
  }, [activeTab]);

  const handleTabKeyDown = (e: KeyboardEvent<HTMLButtonElement>, current: ResultTab) => {
    const idx = RESULT_TABS.indexOf(current);
    if (idx === -1) return;
    let nextTab: ResultTab | null = null;
    if (e.key === 'ArrowRight') {
      nextTab = RESULT_TABS[(idx + 1) % RESULT_TABS.length];
    } else if (e.key === 'ArrowLeft') {
      nextTab = RESULT_TABS[(idx - 1 + RESULT_TABS.length) % RESULT_TABS.length];
    } else if (e.key === 'Home') {
      nextTab = RESULT_TABS[0];
    } else if (e.key === 'End') {
      nextTab = RESULT_TABS[RESULT_TABS.length - 1];
    }
    if (nextTab) {
      e.preventDefault();
      setActiveTab(nextTab);
      tabRefs.current[nextTab]?.focus();
    }
  };

  const readinessCopy = getReadinessCopy(lang, result.readiness);

  const readinessStyles =
    result.readiness === 'ready'
      ? 'border-emerald-500/35 bg-emerald-500/10 text-emerald-800 dark:text-emerald-300'
      : result.readiness === 'blocked'
        ? 'border-red-500/40 bg-red-500/10 text-red-800 dark:text-red-300'
        : 'border-amber-500/40 bg-amber-500/10 text-amber-900 dark:text-amber-300';

  const filteredDiagnostics = useMemo(() => {
    const q = diagQuery.trim().toLowerCase();
    return result.diagnostics.filter((d) => {
      if (statusFilter !== 'all' && d.status !== statusFilter) return false;
      if (!q) return true;
      const haystack = [
        d.code,
        d.message_en,
        d.message_de,
        d.manual_step_en,
        d.manual_step_de,
        d.source_path,
      ]
        .filter(Boolean)
        .join(' ')
        .toLowerCase();
      return haystack.includes(q);
    });
  }, [result.diagnostics, statusFilter, diagQuery]);

  const activeReportMd =
    lang === 'de' && result.report_markdown_de
      ? result.report_markdown_de
      : result.report_markdown_en;

  const prChecklistMd = useMemo(() => buildPrChecklistMarkdown(result, lang), [result, lang]);
  const dagMermaid = useMemo(() => buildDagMermaid(result), [result]);

  const activeRollbackGuide =
    lang === 'de' && result.rollback_guide_de
      ? result.rollback_guide_de
      : result.rollback_guide_en;

  const dagPreview = result.dag_preview ?? {
    total_waves: 0,
    total_edges: 0,
    critical_path_len: 0,
    has_cycle: false,
    waves: [],
  };

  const sanitizedSourceYaml = result.sanitized_source_yaml ?? '';
  const supplyChainRefs = result.supply_chain_refs ?? [];
  const supplyChainKindCounts = useMemo(() => {
    const counts = new Map<string, number>();
    for (const ref of supplyChainRefs) {
      const k = (ref.kind || 'other').trim();
      counts.set(k, (counts.get(k) ?? 0) + 1);
    }
    return [...counts.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  }, [supplyChainRefs]);

  const effectivePinKindFilter =
    pinKindFilter !== 'all' && !supplyChainKindCounts.some(([k]) => k === pinKindFilter)
      ? 'all'
      : pinKindFilter;

  const filteredSupplyChainRefs = useMemo(() => {
    const q = supplyChainQuery.trim().toLowerCase();
    return supplyChainRefs.filter((ref) => {
      if (pinFilter !== 'all' && ref.pin_status !== pinFilter) return false;
      if (effectivePinKindFilter !== 'all' && (ref.kind || 'other').trim() !== effectivePinKindFilter) {
        return false;
      }
      if (!q) return true;
      const haystack = [
        ref.kind,
        ref.reference,
        ref.location,
        ref.pin_status,
        ref.risk,
        ref.recommendation_en,
        ref.recommendation_de,
      ]
        .filter(Boolean)
        .join(' ')
        .toLowerCase();
      return haystack.includes(q);
    });
  }, [supplyChainRefs, pinFilter, effectivePinKindFilter, supplyChainQuery]);
  const supplyChainCsv = useMemo(
    () => buildSupplyChainCsv(filteredSupplyChainRefs, lang),
    [filteredSupplyChainRefs, lang]
  );

  const secretChecklist = result.secret_checklist ?? {
    total_secrets: 0,
    rotation_required_count: 0,
    items: [],
    env_example: '',
    setup_script: '',
  };
  const [copiedEnv, setCopiedEnv] = useState(false);

  const sourcePlatformLabel = isPlatform(result.source_platform)
    ? PLATFORM_MAP[result.source_platform].name
    : result.source_platform;

  const sourceCompareLines = useMemo(
    () => splitCodeLines(sanitizedSourceYaml),
    [sanitizedSourceYaml]
  );
  const targetCompareLines = useMemo(() => splitCodeLines(result.output_yaml), [result.output_yaml]);

  const pinCounts = useMemo(() => {
    const counts: Record<SupplyChainPinStatus, number> = {
      sha_pinned: 0,
      version_tagged: 0,
      unpinned_floating: 0,
      local_relative: 0,
    };
    for (const ref of supplyChainRefs) {
      counts[ref.pin_status] = (counts[ref.pin_status] ?? 0) + 1;
    }
    return counts;
  }, [supplyChainRefs]);

  const pinStatusLabels: Record<SupplyChainPinStatus, string> = {
    sha_pinned: tr.pinStatusSha,
    version_tagged: tr.pinStatusTag,
    unpinned_floating: tr.pinStatusFloating,
    local_relative: tr.pinStatusLocal,
  };

  const riskLabels: Record<SupplyChainRisk, string> = {
    low: tr.riskLow,
    medium: tr.riskMedium,
    high: tr.riskHigh,
  };

  const formattedJson = useMemo(() => {
    const payload = {
      ok: result.ok,
      error: result.error,
      engine_version: result.engine_version,
      ir_schema_version: result.ir_schema_version,
      manifest: result.manifest,
      summary: result.summary,
      dag_preview: dagPreview,
      diagnostics: result.diagnostics,
      feature_matrix: result.feature_matrix,
      supply_chain_refs: supplyChainRefs,
      secret_checklist: secretChecklist,
    };
    return JSON.stringify(payload, null, 2);
  }, [result, dagPreview, supplyChainRefs, secretChecklist]);

  const formattedSarif = useMemo(() => buildSarifReport(result, lang), [result, lang]);

  const handleCopyYaml = async () => {
    const ok = await copyToClipboard(result.output_yaml);
    if (ok) {
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    }
  };

  const handleCopyCompareSource = async () => {
    const ok = await copyToClipboard(sanitizedSourceYaml);
    if (ok) {
      setCopiedCompareSource(true);
      setTimeout(() => setCopiedCompareSource(false), 1800);
    }
  };

  const handleCopySecretCli = async (secretName: string, command: string) => {
    const ok = await copyToClipboard(command);
    if (ok) {
      setCopiedSecretCli(secretName);
      setTimeout(() => {
        setCopiedSecretCli((prev) => (prev === secretName ? null : prev));
      }, 1800);
    }
  };

  const handleCopyMermaid = async () => {
    const ok = await copyToClipboard(dagMermaid);
    if (ok) {
      setCopiedMermaid(true);
      setTimeout(() => setCopiedMermaid(false), 1800);
    }
  };

  const handleCopyEnvExample = async () => {
    const ok = await copyToClipboard(secretChecklist.env_example);
    if (ok) {
      setCopiedEnv(true);
      setTimeout(() => setCopiedEnv(false), 1800);
    }
  };

  const handleCopySecretScript = async () => {
    const ok = await copyToClipboard(secretChecklist.setup_script);
    if (ok) {
      setCopiedSecretScript(true);
      setTimeout(() => setCopiedSecretScript(false), 1800);
    }
  };

  const handleCopyMd = async () => {
    const ok = await copyToClipboard(activeReportMd);
    if (ok) {
      setCopiedMd(true);
      setTimeout(() => setCopiedMd(false), 1800);
    }
  };

  const handleCopyJson = async () => {
    const ok = await copyToClipboard(formattedJson);
    if (ok) {
      setCopiedJson(true);
      setTimeout(() => setCopiedJson(false), 1800);
    }
  };

  const handleCopySarif = async () => {
    const ok = await copyToClipboard(formattedSarif);
    if (ok) {
      setCopiedSarif(true);
      setTimeout(() => setCopiedSarif(false), 1800);
    }
  };

  const handleCopyPrChecklist = async () => {
    const ok = await copyToClipboard(prChecklistMd);
    if (ok) {
      setCopiedChecklist(true);
      setTimeout(() => setCopiedChecklist(false), 1800);
    }
  };

  const baseName = sanitizeDownloadBase(result.target_filename);

  return (
    <section
      data-testid="result-card"
      aria-label="Conversion result"
      className="mx-auto mt-6 max-w-[960px] rounded-2xl border border-border bg-card p-5 sm:p-7"
    >
      {/* Honest Readiness Banner */}
      <div
        role="status"
        aria-live="polite"
        data-testid="readiness-banner"
        data-readiness={result.readiness}
        className={`flex items-start gap-3 rounded-xl border p-4 ${readinessStyles}`}
      >
        {result.readiness === 'ready' ? (
          <CheckCircle2 className="mt-0.5 h-5 w-5 shrink-0" aria-hidden="true" />
        ) : result.readiness === 'blocked' ? (
          <ShieldAlert className="mt-0.5 h-5 w-5 shrink-0" aria-hidden="true" />
        ) : (
          <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0" aria-hidden="true" />
        )}
        <div>
          <p className="text-sm font-bold">{readinessCopy.title}</p>
          <p className="mt-0.5 text-xs opacity-90">
            {result.error ? result.error : readinessCopy.desc}
          </p>
        </div>
      </div>

      {/* Summary Metrics Grid */}
      <div className="mt-4 grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-5">
        <MetricTile label={tr.metricJobs} value={result.summary.jobs_total} />
        <MetricTile label={tr.metricSteps} value={result.summary.steps_total} />
        <MetricTile label={tr.metricSecretsRef} value={result.summary.secrets_referenced} />
        <MetricTile
          label={tr.metricSecretsRedacted}
          value={result.summary.secret_literals_redacted}
          highlight={result.summary.secret_literals_redacted > 0 ? 'red' : undefined}
        />
        <MetricTile
          label={tr.metricBlocked}
          value={result.summary.blocked_count}
          highlight={result.summary.blocked_count > 0 ? 'red' : undefined}
        />
      </div>

      <div className="mt-2.5 flex flex-wrap items-center gap-2 text-xs">
        <span className={`rounded-full border px-2.5 py-0.5 font-medium ${STATUS_BADGE_CLASSES.exact}`}>
          {tr.metricExact}: {result.summary.exact_count}
        </span>
        <span
          className={`rounded-full border px-2.5 py-0.5 font-medium ${STATUS_BADGE_CLASSES.equivalent_with_conditions}`}
        >
          {tr.metricEquivalent}: {result.summary.equivalent_count}
        </span>
        <span className={`rounded-full border px-2.5 py-0.5 font-medium ${STATUS_BADGE_CLASSES.partial}`}>
          {tr.metricPartial}: {result.summary.partial_count}
        </span>
        <span
          className={`rounded-full border px-2.5 py-0.5 font-medium ${STATUS_BADGE_CLASSES.unsupported}`}
        >
          {tr.metricUnsupported}: {result.summary.unsupported_count}
        </span>
      </div>

      {/* Tabs */}
      <div
        role="tablist"
        aria-label="Conversion outputs"
        className="mt-5 flex flex-wrap gap-1.5 border-b border-border pb-3"
      >
        <TabButton
          id="tab-yaml"
          controlsId="panel-yaml"
          testId="tab-yaml"
          active={activeTab === 'yaml'}
          buttonRef={(el) => {
            tabRefs.current.yaml = el;
          }}
          onClick={() => setActiveTab('yaml')}
          onKeyDown={(e) => handleTabKeyDown(e, 'yaml')}
          icon={<FileCode2 className="h-3.5 w-3.5" aria-hidden="true" />}
          label={tr.tabYaml}
        />
        <TabButton
          id="tab-compare"
          controlsId="panel-compare"
          testId="tab-compare"
          active={activeTab === 'compare'}
          buttonRef={(el) => {
            tabRefs.current.compare = el;
          }}
          onClick={() => setActiveTab('compare')}
          onKeyDown={(e) => handleTabKeyDown(e, 'compare')}
          icon={<Columns2 className="h-3.5 w-3.5" aria-hidden="true" />}
          label={tr.tabCompare}
        />
        <TabButton
          id="tab-dag"
          controlsId="panel-dag"
          testId="tab-dag"
          active={activeTab === 'dag'}
          buttonRef={(el) => {
            tabRefs.current.dag = el;
          }}
          onClick={() => setActiveTab('dag')}
          onKeyDown={(e) => handleTabKeyDown(e, 'dag')}
          icon={<GitBranch className="h-3.5 w-3.5" aria-hidden="true" />}
          label={tr.tabDag}
        />
        <TabButton
          id="tab-diagnostics"
          controlsId="panel-diagnostics"
          testId="tab-diagnostics"
          active={activeTab === 'diagnostics'}
          buttonRef={(el) => {
            tabRefs.current.diagnostics = el;
          }}
          onClick={() => setActiveTab('diagnostics')}
          onKeyDown={(e) => handleTabKeyDown(e, 'diagnostics')}
          icon={<ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />}
          label={`${tr.tabDiagnostics} (${result.diagnostics.length})`}
        />
        <TabButton
          id="tab-matrix"
          controlsId="panel-matrix"
          testId="tab-matrix"
          active={activeTab === 'matrix'}
          buttonRef={(el) => {
            tabRefs.current.matrix = el;
          }}
          onClick={() => setActiveTab('matrix')}
          onKeyDown={(e) => handleTabKeyDown(e, 'matrix')}
          icon={<Table2 className="h-3.5 w-3.5" aria-hidden="true" />}
          label={tr.tabMatrix}
        />
        <TabButton
          id="tab-report-md"
          controlsId="panel-report-md"
          testId="tab-report-md"
          active={activeTab === 'report-md'}
          buttonRef={(el) => {
            tabRefs.current['report-md'] = el;
          }}
          onClick={() => setActiveTab('report-md')}
          onKeyDown={(e) => handleTabKeyDown(e, 'report-md')}
          icon={<FileText className="h-3.5 w-3.5" aria-hidden="true" />}
          label={tr.tabReportMd}
        />
        <TabButton
          id="tab-report-json"
          controlsId="panel-report-json"
          testId="tab-report-json"
          active={activeTab === 'report-json'}
          buttonRef={(el) => {
            tabRefs.current['report-json'] = el;
          }}
          onClick={() => setActiveTab('report-json')}
          onKeyDown={(e) => handleTabKeyDown(e, 'report-json')}
          icon={<FileJson className="h-3.5 w-3.5" aria-hidden="true" />}
          label={tr.tabReportJson}
        />
      </div>

      {/* Tab 1: Target YAML */}
      {activeTab === 'yaml' && (
        <div id="panel-yaml" role="tabpanel" aria-labelledby="tab-yaml" className="mt-4">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 py-1 font-mono text-xs font-medium text-foreground">
              {result.target_filename}
            </span>
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                data-testid="copy-yaml-btn"
                disabled={!result.output_yaml}
                onClick={() => void handleCopyYaml()}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover disabled:opacity-50"
              >
                {copied ? (
                  <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                ) : (
                  <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                )}
                <span>{copied ? tr.copiedBtn : tr.copyBtn}</span>
              </button>
              <button
                type="button"
                data-testid="download-yaml-btn"
                disabled={!result.output_yaml}
                onClick={() =>
                  downloadTextFile(baseName, result.output_yaml, 'text/yaml;charset=utf-8')
                }
                className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-primary px-3 text-xs font-semibold text-white transition-colors hover:bg-primary-hover disabled:opacity-50"
              >
                <Download className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{tr.downloadYamlBtn}</span>
              </button>
            </div>
          </div>

          <pre className="max-h-[520px] overflow-auto rounded-xl border border-border bg-input p-4 font-mono text-[13px] leading-relaxed text-foreground">
            <code data-testid="output-yaml">
              {result.output_yaml || '# No target YAML emitted due to blocking error.'}
            </code>
          </pre>
        </div>
      )}

      {/* Tab 2: Redacted Side-by-Side Compare */}
      {activeTab === 'compare' && (
        <div
          id="panel-compare"
          role="tabpanel"
          aria-labelledby="tab-compare"
          data-testid="compare-panel"
          className="mt-4 min-w-0"
        >
          {result.summary.secret_literals_redacted > 0 && (
            <div
              data-testid="compare-redacted-notice"
              className="mb-3 flex items-start gap-2 rounded-xl border border-amber-500/40 bg-amber-500/10 px-3.5 py-2.5 text-xs font-medium text-amber-900 dark:text-amber-300"
            >
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
              <span>
                {tr.compareRedactedNotice} ({result.summary.secret_literals_redacted})
              </span>
            </div>
          )}

          <div className="grid min-w-0 grid-cols-1 gap-3 lg:grid-cols-2">
            {/* Left Pane: Sanitized Source (NEVER raw unredacted input) */}
            <div
              data-testid="compare-source-pane"
              className="min-w-0 overflow-hidden rounded-xl border border-border bg-input"
            >
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-card px-3.5 py-2.5">
                <div className="min-w-0">
                  <span className="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                    {tr.compareSourceHeading}
                  </span>
                  <div className="truncate font-mono text-xs font-semibold text-foreground">
                    {sourcePlatformLabel}
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  <span className="rounded-full border border-border bg-input px-2 py-0.5 font-mono text-[11px] text-muted-foreground">
                    {sourceCompareLines.length} {tr.compareLinesLabel}
                  </span>
                  {sanitizedSourceYaml && (
                    <button
                      type="button"
                      data-testid="copy-compare-source-btn"
                      onClick={() => void handleCopyCompareSource()}
                      className="inline-flex h-7 items-center gap-1 rounded-md border border-border bg-input px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                    >
                      {copiedCompareSource ? (
                        <Check className="h-3 w-3 text-emerald-500" aria-hidden="true" />
                      ) : (
                        <Copy className="h-3 w-3" aria-hidden="true" />
                      )}
                      <span>{copiedCompareSource ? tr.copiedBtn : tr.copySourceBtn}</span>
                    </button>
                  )}
                </div>
              </div>
              <NumberedCodePane lines={sourceCompareLines} emptyMessage={tr.compareEmpty} />
            </div>

            {/* Right Pane: Target Output */}
            <div
              data-testid="compare-target-pane"
              className="min-w-0 overflow-hidden rounded-xl border border-border bg-input"
            >
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-card px-3.5 py-2.5">
                <div className="min-w-0">
                  <span className="text-[11px] font-semibold uppercase tracking-wide text-muted-foreground">
                    {tr.compareTargetHeading}
                  </span>
                  <div className="truncate font-mono text-xs font-semibold text-foreground">
                    {result.target_filename}
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-1.5">
                  <span className="rounded-full border border-border bg-input px-2 py-0.5 font-mono text-[11px] text-muted-foreground">
                    {targetCompareLines.length} {tr.compareLinesLabel}
                  </span>
                  {result.output_yaml && (
                    <button
                      type="button"
                      data-testid="copy-compare-target-btn"
                      onClick={() => void handleCopyYaml()}
                      className="inline-flex h-7 items-center gap-1 rounded-md border border-border bg-input px-2 text-[11px] font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                    >
                      {copied ? (
                        <Check className="h-3 w-3 text-emerald-500" aria-hidden="true" />
                      ) : (
                        <Copy className="h-3 w-3" aria-hidden="true" />
                      )}
                      <span>{copied ? tr.copiedBtn : tr.copyBtn}</span>
                    </button>
                  )}
                </div>
              </div>
              <NumberedCodePane lines={targetCompareLines} emptyMessage={tr.compareEmpty} />
            </div>
          </div>
        </div>
      )}

      {/* Tab 3: Execution DAG Preview */}
      {activeTab === 'dag' && (
        <div
          id="panel-dag"
          role="tabpanel"
          aria-labelledby="tab-dag"
          data-testid="dag-preview-panel"
          className="mt-4 min-w-0"
        >
          <div className="mb-3 flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
            <div className="flex flex-col gap-1">
              <h3 className="text-sm font-semibold text-foreground">{tr.dagTitle}</h3>
              <p className="text-xs text-muted-foreground">{tr.dagSubtitle}</p>
            </div>
            {dagPreview.waves.length > 0 && (
              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  data-testid="copy-dag-mermaid-btn"
                  onClick={handleCopyMermaid}
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                >
                  {copiedMermaid ? (
                    <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                  )}
                  <span>{copiedMermaid ? tr.copiedBtn : tr.copyMermaidBtn}</span>
                </button>
                <button
                  type="button"
                  data-testid="download-dag-mermaid-btn"
                  onClick={() =>
                    downloadTextFile(
                      'pipeline-execution-dag.mmd',
                      dagMermaid,
                      'text/plain;charset=utf-8'
                    )
                  }
                  className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                >
                  <Download className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>{tr.downloadMermaidBtn}</span>
                </button>
              </div>
            )}
          </div>

          {/* DAG Summary Metrics Strip */}
          <div className="mb-4 flex flex-wrap items-center gap-2 text-xs">
            <span className="inline-flex items-center gap-1.5 rounded-full border border-border bg-input px-3 py-1 font-medium text-foreground">
              <span className="text-muted-foreground">{tr.dagWavesMetric}:</span>
              <strong className="font-bold">{dagPreview.total_waves}</strong>
            </span>
            <span className="inline-flex items-center gap-1.5 rounded-full border border-border bg-input px-3 py-1 font-medium text-foreground">
              <span className="text-muted-foreground">{tr.dagEdgesMetric}:</span>
              <strong className="font-bold">{dagPreview.total_edges}</strong>
            </span>
            <span className="inline-flex items-center gap-1.5 rounded-full border border-border bg-input px-3 py-1 font-medium text-foreground">
              <span className="text-muted-foreground">{tr.dagCriticalPathMetric}:</span>
              <strong className="font-bold">{dagPreview.critical_path_len}</strong>
            </span>
            {dagPreview.has_cycle && (
              <span className="inline-flex items-center gap-1.5 rounded-full border border-red-500/40 bg-red-500/10 px-3 py-1 font-semibold text-red-700 dark:text-red-300">
                <AlertTriangle className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                <span>{tr.dagCycleWarning}</span>
              </span>
            )}
          </div>

          {dagPreview.waves.length === 0 ? (
            <div className="rounded-xl border border-border bg-input p-6 text-center text-sm text-muted-foreground">
              {tr.dagEmpty}
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
              {dagPreview.waves.map((wave, wIdx) => {
                const waveOffset = dagPreview.waves[0]?.wave_index === 0 ? 1 : 0;
                const displayWaveNum = wave.wave_index + waveOffset;
                return (
                  <div
                    key={`wave-${wave.wave_index}-${wIdx}`}
                    className="min-w-0 rounded-xl border border-border bg-input p-3.5"
                  >
                    <div className="mb-3 flex items-center justify-between gap-2 border-b border-border pb-2">
                      <span className="inline-flex items-center gap-1.5 text-xs font-bold uppercase tracking-wide text-foreground">
                        <GitBranch className="h-3.5 w-3.5 shrink-0 text-primary" aria-hidden="true" />
                        <span>
                          {tr.dagWaveLabel} {displayWaveNum}
                        </span>
                      </span>
                      <span className="rounded-full border border-border bg-card px-2 py-0.5 font-mono text-[11px] text-muted-foreground">
                        {wave.jobs.length}
                      </span>
                    </div>

                    <div className="space-y-2.5">
                      {wave.jobs.map((job) => (
                        <article
                          key={job.id}
                          data-testid="dag-job-node"
                          className="min-w-0 rounded-xl border border-border bg-card p-3"
                        >
                          <div className="flex flex-wrap items-start justify-between gap-1.5">
                            <div className="min-w-0">
                              <h4 className="break-words text-sm font-semibold text-foreground">
                                {job.name}
                              </h4>
                              <code className="mt-0.5 inline-block max-w-full break-all font-mono text-[11px] text-muted-foreground">
                                {job.id}
                              </code>
                            </div>
                            {job.stage && (
                              <span className="shrink-0 rounded-full border border-border bg-input px-2 py-0.5 font-mono text-[10px] font-medium text-muted-foreground">
                                {job.stage}
                              </span>
                            )}
                          </div>

                          {job.depends_on.length > 0 && (
                            <div className="mt-2 flex flex-wrap gap-1">
                              {job.depends_on.map((dep) => (
                                <span
                                  key={dep}
                                  className="inline-flex max-w-full items-center break-all rounded-md border border-primary/30 bg-primary/10 px-1.5 py-0.5 font-mono text-[10px] font-medium text-primary"
                                >
                                  {tr.dagAfterLabel}: {dep}
                                </span>
                              ))}
                            </div>
                          )}

                          <div className="mt-2.5 flex flex-wrap items-center gap-1.5 text-[11px]">
                            <span className="inline-flex items-center rounded-full border border-border bg-input px-2 py-0.5 font-medium text-muted-foreground">
                              {job.steps_count} {tr.dagStepsLabel}
                            </span>

                            {job.has_approval_gate && (
                              <span className="inline-flex items-center gap-1 rounded-full border border-red-500/40 bg-red-500/10 px-2 py-0.5 font-semibold text-red-700 dark:text-red-300">
                                <ShieldAlert className="h-3 w-3 shrink-0" aria-hidden="true" />
                                <span>{tr.dagGateBadge}</span>
                              </span>
                            )}

                            {job.environment && (
                              <span className="inline-flex max-w-full items-center break-all rounded-full border border-sky-500/35 bg-sky-500/10 px-2 py-0.5 font-medium text-sky-700 dark:text-sky-300">
                                {job.environment}
                              </span>
                            )}

                            {job.has_matrix && (
                              <span className="inline-flex items-center gap-1 rounded-full border border-amber-500/35 bg-amber-500/10 px-2 py-0.5 font-medium text-amber-800 dark:text-amber-300">
                                <Layers className="h-3 w-3 shrink-0" aria-hidden="true" />
                                <span>{tr.dagMatrixBadge}</span>
                              </span>
                            )}

                            {job.services_count > 0 && (
                              <span className="inline-flex items-center gap-1 rounded-full border border-border bg-input px-2 py-0.5 font-medium text-foreground">
                                <Server className="h-3 w-3 shrink-0 text-muted-foreground" aria-hidden="true" />
                                <span>
                                  {job.services_count} {tr.dagServicesLabel}
                                </span>
                              </span>
                            )}

                            {job.secrets_count > 0 && (
                              <span className="inline-flex items-center gap-1 rounded-full border border-amber-500/35 bg-amber-500/10 px-2 py-0.5 font-medium text-amber-800 dark:text-amber-300">
                                <Lock className="h-3 w-3 shrink-0" aria-hidden="true" />
                                <span>
                                  {job.secrets_count} {tr.dagSecretsRefLabel}
                                </span>
                              </span>
                            )}
                          </div>
                        </article>
                      ))}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Tab 4: Diagnostics & Security */}
      {activeTab === 'diagnostics' && (
        <div id="panel-diagnostics" role="tabpanel" aria-labelledby="tab-diagnostics" className="mt-4">
          <div className="mb-3 flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex flex-wrap gap-1.5">
              {FILTER_ORDER.map((status) => {
                const count =
                  status === 'all'
                    ? result.diagnostics.length
                    : result.diagnostics.filter((d) => d.status === status).length;
                const active = statusFilter === status;
                return (
                  <button
                    key={status}
                    type="button"
                    aria-pressed={active}
                    data-testid={`diag-filter-${status}`}
                    onClick={() => setStatusFilter(status)}
                    className={`inline-flex h-7 items-center rounded-full border px-2.5 text-xs font-medium transition-colors ${
                      active
                        ? 'border-primary bg-primary text-white'
                        : 'border-border bg-input text-muted-foreground hover:bg-hover hover:text-foreground'
                    }`}
                  >
                    {status === 'all' ? tr.filterAll : tr.statusLabels[status]} ({count})
                  </button>
                );
              })}
            </div>

            {result.diagnostics.length > 0 && (
              <div className="relative w-full sm:w-64">
                <Search
                  className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
                  aria-hidden="true"
                />
                <input
                  type="search"
                  data-testid="diag-search-input"
                  value={diagQuery}
                  onChange={(e) => setDiagQuery(e.target.value)}
                  placeholder={tr.diagSearchPlaceholder}
                  aria-label={tr.diagSearchAriaLabel}
                  className="h-8 w-full rounded-lg border border-border bg-input pl-8 pr-7 text-xs text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                />
                {diagQuery && (
                  <button
                    type="button"
                    data-testid="diag-search-clear"
                    onClick={() => setDiagQuery('')}
                    aria-label={tr.diagClearSearch}
                    className="absolute right-1.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-muted-foreground hover:bg-hover hover:text-foreground"
                  >
                    <X className="h-3.5 w-3.5" aria-hidden="true" />
                  </button>
                )}
              </div>
            )}
          </div>

          {filteredDiagnostics.length === 0 ? (
            <div className="rounded-xl border border-border bg-input p-6 text-center text-sm text-muted-foreground">
              {result.diagnostics.length === 0 ? tr.noDiagnostics : tr.noDiagnosticsFiltered}
            </div>
          ) : (
            <div className="space-y-2.5">
              {filteredDiagnostics.map((diag, idx) => {
                const msg = lang === 'de' && diag.message_de ? diag.message_de : diag.message_en;
                const rem =
                  lang === 'de' && diag.manual_step_de ? diag.manual_step_de : diag.manual_step_en;
                return (
                  <article
                    key={`${diag.code}-${idx}`}
                    className="rounded-xl border border-border bg-input p-3.5"
                  >
                    <div className="flex flex-wrap items-center gap-2">
                      <span
                        className={`rounded-full border px-2 py-0.5 text-[11px] font-semibold ${
                          STATUS_BADGE_CLASSES[diag.status]
                        }`}
                      >
                        {tr.statusLabels[diag.status]}
                      </span>
                      <span
                        className={`rounded-full border px-2 py-0.5 text-[11px] font-medium ${
                          SEVERITY_BADGE_CLASSES[diag.severity]
                        }`}
                      >
                        {tr.severityLabels[diag.severity]}
                      </span>
                      <code className="rounded border border-border bg-card px-1.5 py-0.5 font-mono text-[11px] text-foreground">
                        {diag.code}
                      </code>
                      {(diag.source_path || diag.source_line) && (
                        <span className="font-mono text-[11px] text-muted-foreground">
                          {tr.sourceLocationLabel}: {diag.source_path}
                          {diag.source_line ? `:${diag.source_line}` : ''}
                        </span>
                      )}
                    </div>
                    <p className="mt-2 text-sm text-foreground">{msg}</p>
                    {rem && (
                      <p className="mt-1.5 text-xs text-muted-foreground">
                        <strong className="font-semibold text-foreground">
                          {tr.remediationLabel}:{' '}
                        </strong>
                        {rem}
                      </p>
                    )}
                  </article>
                );
              })}
            </div>
          )}
        </div>
      )}

      {/* Tab 5: Feature Matrix & Supply-Chain Pin Audit */}
      {activeTab === 'matrix' && (
        <div id="panel-matrix" role="tabpanel" aria-labelledby="tab-matrix" className="mt-4 min-w-0">
          {result.feature_matrix.length === 0 ? (
            <div className="rounded-xl border border-border bg-input p-6 text-center text-sm text-muted-foreground">
              {tr.matrixEmpty}
            </div>
          ) : (
            <div className="overflow-x-auto rounded-xl border border-border bg-input">
              <table className="w-full border-collapse text-left text-xs">
                <thead>
                  <tr className="border-b border-border bg-card text-muted-foreground">
                    <th className="px-4 py-3 font-semibold">{tr.matrixColFeature}</th>
                    <th className="px-4 py-3 font-semibold">{tr.matrixColStatus}</th>
                    <th className="px-4 py-3 font-semibold">{tr.matrixColNotes}</th>
                  </tr>
                </thead>
                <tbody>
                  {result.feature_matrix.map((row, idx) => (
                    <tr
                      key={`${row.feature}-${idx}`}
                      className="border-b border-border last:border-0"
                    >
                      <td className="px-4 py-3 font-mono font-medium text-foreground">
                        {row.feature}
                      </td>
                      <td className="px-4 py-3">
                        <span
                          className={`inline-flex rounded-full border px-2 py-0.5 text-[11px] font-semibold ${
                            STATUS_BADGE_CLASSES[row.status]
                          }`}
                        >
                          {tr.statusLabels[row.status]}
                        </span>
                      </td>
                      <td className="px-4 py-3 text-muted-foreground">
                        {lang === 'de' && row.detail_de ? row.detail_de : row.detail_en || '—'}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}

          {/* Supply-Chain & External Reference Pin Audit */}
          <section data-testid="supply-chain-audit" className="mt-6 min-w-0">
            <div className="mb-3 flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
              <div className="flex flex-col gap-1">
                <h3 className="text-sm font-semibold text-foreground">{tr.supplyChainTitle}</h3>
                <p className="text-xs text-muted-foreground">{tr.supplyChainSubtitle}</p>
              </div>
              {filteredSupplyChainRefs.length > 0 && (
                <button
                  type="button"
                  data-testid="download-supply-chain-csv-btn"
                  onClick={() =>
                    downloadTextFile(
                      'pipeline-supply-chain-audit.csv',
                      supplyChainCsv,
                      'text/csv;charset=utf-8'
                    )
                  }
                  className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                >
                  <Download className="h-3.5 w-3.5" aria-hidden="true" />
                  <span>{tr.downloadSupplyChainCsvBtn}</span>
                </button>
              )}
            </div>

            <div className="mb-3 flex flex-wrap items-center gap-1.5 text-xs">
              {PIN_FILTER_ORDER.map((status) => {
                const count = status === 'all' ? supplyChainRefs.length : pinCounts[status];
                const active = pinFilter === status;
                const label = status === 'all' ? tr.filterAll : pinStatusLabels[status];
                return (
                  <button
                    key={status}
                    type="button"
                    aria-pressed={active}
                    data-testid={`pin-filter-${status}`}
                    onClick={() => setPinFilter(status)}
                    className={`inline-flex h-7 items-center rounded-full border px-2.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${
                      active
                        ? 'border-primary bg-primary text-white'
                        : status === 'all'
                          ? 'border-border bg-input text-muted-foreground hover:bg-hover hover:text-foreground'
                          : `${PIN_STATUS_BADGE_CLASSES[status]} hover:opacity-90`
                    }`}
                  >
                    {label}: {count}
                  </button>
                );
              })}
            </div>

            {supplyChainRefs.length > 0 && (
              <div className="mb-3 flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                {supplyChainKindCounts.length > 1 && (
                  <div
                    data-testid="supply-chain-kind-filters"
                    className="flex flex-wrap items-center gap-1.5 text-xs"
                  >
                    <button
                      type="button"
                      aria-pressed={effectivePinKindFilter === 'all'}
                      data-testid="supply-chain-kind-filter-all"
                      onClick={() => setPinKindFilter('all')}
                      className={`inline-flex h-7 items-center rounded-full border px-2.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${
                        effectivePinKindFilter === 'all'
                          ? 'border-primary bg-primary text-white'
                          : 'border-border bg-input text-muted-foreground hover:bg-hover hover:text-foreground'
                      }`}
                    >
                      {tr.supplyChainKindAll}: {supplyChainRefs.length}
                    </button>
                    {supplyChainKindCounts.map(([kind, count]) => {
                      const active = effectivePinKindFilter === kind;
                      return (
                        <button
                          key={kind}
                          type="button"
                          aria-pressed={active}
                          data-testid={`supply-chain-kind-filter-${kind}`}
                          onClick={() => setPinKindFilter(kind)}
                          className={`inline-flex h-7 items-center rounded-full border px-2.5 font-mono text-[11px] font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${
                            active
                              ? 'border-primary bg-primary text-white'
                              : 'border-border bg-input text-muted-foreground hover:bg-hover hover:text-foreground'
                          }`}
                        >
                          {kind}: {count}
                        </button>
                      );
                    })}
                  </div>
                )}
                <div className="relative min-w-0 flex-1 sm:max-w-xs">
                  <Search
                    className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-muted-foreground"
                    aria-hidden="true"
                  />
                  <input
                    type="search"
                    value={supplyChainQuery}
                    onChange={(e) => setSupplyChainQuery(e.target.value)}
                    placeholder={tr.supplyChainSearchPlaceholder}
                    aria-label={tr.supplyChainSearchAriaLabel}
                    data-testid="supply-chain-search-input"
                    className="h-8 w-full rounded-lg border border-border bg-input pl-8 pr-8 text-xs text-foreground placeholder:text-muted-foreground focus:border-primary focus:outline-none focus:ring-2 focus:ring-primary/30"
                  />
                  {supplyChainQuery && (
                    <button
                      type="button"
                      onClick={() => setSupplyChainQuery('')}
                      aria-label={tr.diagClearSearch}
                      data-testid="supply-chain-clear-search"
                      className="absolute right-1.5 top-1/2 inline-flex h-5 w-5 -translate-y-1/2 items-center justify-center rounded text-muted-foreground hover:bg-hover hover:text-foreground"
                    >
                      <X className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                  )}
                </div>
              </div>
            )}

            {filteredSupplyChainRefs.length === 0 ? (
              <div className="rounded-xl border border-border bg-input p-6 text-center text-sm text-muted-foreground">
                {supplyChainRefs.length === 0 ? tr.supplyChainEmpty : tr.supplyChainFilteredEmpty}
              </div>
            ) : (
              <div className="space-y-2.5">
                {filteredSupplyChainRefs.map((ref, idx) => {
                  const rec =
                    lang === 'de' && ref.recommendation_de
                      ? ref.recommendation_de
                      : ref.recommendation_en;
                  return (
                    <article
                      key={`${ref.kind}-${ref.reference}-${idx}`}
                      data-testid="supply-chain-row"
                      className="min-w-0 rounded-xl border border-border bg-input p-3.5"
                    >
                      <div className="flex flex-wrap items-center gap-2">
                        <code className="rounded border border-border bg-card px-1.5 py-0.5 font-mono text-[11px] font-medium text-foreground">
                          {ref.kind}
                        </code>
                        <span
                          className={`rounded-full border px-2 py-0.5 text-[11px] font-semibold ${
                            PIN_STATUS_BADGE_CLASSES[ref.pin_status]
                          }`}
                        >
                          {pinStatusLabels[ref.pin_status]}
                        </span>
                        <span
                          className={`rounded-full border px-2 py-0.5 text-[11px] font-medium ${
                            RISK_BADGE_CLASSES[ref.risk]
                          }`}
                        >
                          {riskLabels[ref.risk]}
                        </span>
                        {ref.location && (
                          <span className="break-all font-mono text-[11px] text-muted-foreground">
                            {ref.location}
                          </span>
                        )}
                      </div>
                      <code className="mt-2 block break-all font-mono text-xs font-medium text-foreground">
                        {ref.reference}
                      </code>
                      {rec && <p className="mt-1.5 text-xs text-muted-foreground">{rec}</p>}
                    </article>
                  );
                })}
              </div>
            )}
          </section>

          {/* Secret Setup & Rotation Checklist (Zero Secret Values) */}
          <section data-testid="secret-checklist-section" className="mt-6 min-w-0">
            <div className="mb-3 flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
              <div className="min-w-0">
                <h3 className="text-sm font-semibold text-foreground">{tr.secretChecklistTitle}</h3>
                <p className="text-xs text-muted-foreground">{tr.secretChecklistSubtitle}</p>
              </div>
              {secretChecklist.items.length > 0 && (
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    data-testid="copy-env-example-btn"
                    onClick={handleCopyEnvExample}
                    className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  >
                    {copiedEnv ? (
                      <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                    )}
                    <span>{copiedEnv ? tr.copiedBtn : tr.copyEnvExampleBtn}</span>
                  </button>
                  <button
                    type="button"
                    data-testid="download-env-example-btn"
                    onClick={() =>
                      downloadTextFile(
                        'pipeline-secrets.env.example',
                        secretChecklist.env_example,
                        'text/plain;charset=utf-8'
                      )
                    }
                    className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  >
                    <Download className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{tr.downloadEnvExampleBtn}</span>
                  </button>
                  <button
                    type="button"
                    data-testid="copy-secret-script-btn"
                    onClick={handleCopySecretScript}
                    className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                  >
                    {copiedSecretScript ? (
                      <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                    )}
                    <span>{copiedSecretScript ? tr.copiedBtn : tr.copySecretScriptBtn}</span>
                  </button>
                  <button
                    type="button"
                    data-testid="download-secret-script-btn"
                    onClick={() =>
                      downloadTextFile(
                        'setup-target-secrets.sh',
                        secretChecklist.setup_script,
                        'text/x-shellscript;charset=utf-8'
                      )
                    }
                    className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-primary px-2.5 text-xs font-semibold text-white transition-colors hover:bg-primary-hover"
                  >
                    <Download className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>{tr.downloadSecretScriptBtn}</span>
                  </button>
                </div>
              )}
            </div>

            <div className="mb-3 flex flex-wrap items-center gap-2 text-xs">
              <span className="rounded-full border border-border bg-input px-2.5 py-0.5 font-medium text-foreground">
                {tr.secretChecklistTotalBadge}: {secretChecklist.total_secrets}
              </span>
              {secretChecklist.rotation_required_count > 0 && (
                <span className="rounded-full border border-red-600/50 bg-red-600/15 px-2.5 py-0.5 font-semibold text-red-700 dark:text-red-300">
                  {tr.secretChecklistRotateBadge}: {secretChecklist.rotation_required_count}
                </span>
              )}
            </div>

            {secretChecklist.items.length === 0 ? (
              <div className="rounded-xl border border-border bg-input p-6 text-center text-sm text-muted-foreground">
                {tr.secretChecklistEmpty}
              </div>
            ) : (
              <div className="space-y-2.5">
                {secretChecklist.items.map((item) => {
                  const hint =
                    lang === 'de' && item.setup_hint_de ? item.setup_hint_de : item.setup_hint_en;
                  return (
                    <article
                      key={item.name}
                      data-testid="secret-checklist-row"
                      className="min-w-0 rounded-xl border border-border bg-input p-3.5"
                    >
                      <div className="flex flex-wrap items-center gap-2">
                        <code className="rounded border border-border bg-card px-1.5 py-0.5 font-mono text-xs font-semibold text-foreground">
                          {item.name}
                        </code>
                        {item.was_redacted_literal && (
                          <span className="rounded-full border border-red-600/50 bg-red-600/15 px-2 py-0.5 text-[11px] font-bold text-red-700 dark:text-red-300">
                            {tr.secretChecklistRotateTag}
                          </span>
                        )}
                        <span className="font-mono text-[11px] text-muted-foreground">
                          {tr.secretChecklistScopeLabel}: {item.used_in_jobs.join(', ')}
                        </span>
                      </div>
                      <p className="mt-1.5 text-xs text-muted-foreground">{hint}</p>
                      <div className="mt-2 flex items-start gap-2">
                        <pre className="min-w-0 flex-1 overflow-x-auto rounded-lg border border-border bg-card px-3 py-2 font-mono text-[11px] text-foreground">
                          <code>{item.target_cli_command}</code>
                        </pre>
                        <button
                          type="button"
                          data-testid="copy-secret-cli-btn"
                          onClick={() =>
                            void handleCopySecretCli(item.name, item.target_cli_command)
                          }
                          aria-label={`${tr.copyCommandBtn}: ${item.name}`}
                          className="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg border border-border bg-card px-2.5 text-[11px] font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
                        >
                          {copiedSecretCli === item.name ? (
                            <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                          ) : (
                            <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                          )}
                          <span>
                            {copiedSecretCli === item.name ? tr.copiedBtn : tr.copyCommandBtn}
                          </span>
                        </button>
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </section>
        </div>
      )}

      {/* Tab 6: Markdown Report */}
      {activeTab === 'report-md' && (
        <div id="panel-report-md" role="tabpanel" aria-labelledby="tab-report-md" className="mt-4">
          <div className="mb-3 flex flex-wrap justify-end gap-2">
            <button
              type="button"
              data-testid="copy-md-btn"
              onClick={() => void handleCopyMd()}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover"
            >
              {copiedMd ? (
                <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
              ) : (
                <Copy className="h-3.5 w-3.5" aria-hidden="true" />
              )}
              <span>{copiedMd ? tr.copiedBtn : tr.copyMdBtn}</span>
            </button>
            <button
              type="button"
              data-testid="copy-pr-checklist-btn"
              onClick={() => void handleCopyPrChecklist()}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover"
            >
              {copiedChecklist ? (
                <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
              ) : (
                <ClipboardList className="h-3.5 w-3.5" aria-hidden="true" />
              )}
              <span>{copiedChecklist ? tr.copiedBtn : tr.copyPrChecklistBtn}</span>
            </button>
            <button
              type="button"
              data-testid="download-pr-checklist-btn"
              onClick={() =>
                downloadTextFile(
                  'pipeline-pr-checklist.md',
                  prChecklistMd,
                  'text/markdown;charset=utf-8'
                )
              }
              className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover"
            >
              <Download className="h-3.5 w-3.5" aria-hidden="true" />
              <span>{tr.downloadPrChecklistBtn}</span>
            </button>
            <button
              type="button"
              data-testid="download-md-btn"
              onClick={() =>
                downloadTextFile(
                  'pipeline-migration-report.md',
                  activeReportMd,
                  'text/markdown;charset=utf-8'
                )
              }
              className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-primary px-3 text-xs font-semibold text-white transition-colors hover:bg-primary-hover"
            >
              <Download className="h-3.5 w-3.5" aria-hidden="true" />
              <span>{tr.downloadMdBtn}</span>
            </button>
          </div>

          <pre className="max-h-[420px] overflow-auto whitespace-pre-wrap rounded-xl border border-border bg-input p-4 font-mono text-xs leading-relaxed text-foreground">
            {activeReportMd}
          </pre>

          {activeRollbackGuide && (
            <div className="mt-4 rounded-xl border border-border bg-input p-4">
              <h3 className="text-sm font-semibold text-foreground">{tr.rollbackTitle}</h3>
              <pre className="mt-2 whitespace-pre-wrap font-mono text-xs leading-relaxed text-muted-foreground">
                {activeRollbackGuide}
              </pre>
            </div>
          )}
        </div>
      )}

      {/* Tab 7: JSON Report, SARIF 2.1.0 & Full Bundle */}
      {activeTab === 'report-json' && (
        <div id="panel-report-json" role="tabpanel" aria-labelledby="tab-report-json" className="mt-4">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div className="inline-flex flex-wrap items-center gap-1 rounded-lg border border-border bg-input p-0.5">
              <button
                type="button"
                data-testid="view-json-report-btn"
                aria-pressed={jsonFormat === 'report'}
                onClick={() => setJsonFormat('report')}
                className={`inline-flex h-7 items-center rounded-md px-2.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${
                  jsonFormat === 'report'
                    ? 'bg-primary text-white'
                    : 'text-muted-foreground hover:bg-hover hover:text-foreground'
                }`}
              >
                {tr.reportViewJson}
              </button>
              <button
                type="button"
                data-testid="view-sarif-btn"
                aria-pressed={jsonFormat === 'sarif'}
                onClick={() => setJsonFormat('sarif')}
                className={`inline-flex h-7 items-center rounded-md px-2.5 text-xs font-medium transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${
                  jsonFormat === 'sarif'
                    ? 'bg-primary text-white'
                    : 'text-muted-foreground hover:bg-hover hover:text-foreground'
                }`}
              >
                {tr.reportViewSarif}
              </button>
            </div>
            <div className="flex flex-wrap justify-end gap-2">
              <button
                type="button"
                data-testid="copy-json-btn"
                onClick={() => void handleCopyJson()}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover"
              >
                {copiedJson ? (
                  <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                ) : (
                  <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                )}
                <span>{copiedJson ? tr.copiedBtn : tr.copyJsonBtn}</span>
              </button>
              <button
                type="button"
                data-testid="copy-sarif-btn"
                onClick={() => void handleCopySarif()}
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover"
              >
                {copiedSarif ? (
                  <Check className="h-3.5 w-3.5 text-emerald-500" aria-hidden="true" />
                ) : (
                  <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                )}
                <span>{copiedSarif ? tr.copiedBtn : tr.copySarifBtn}</span>
              </button>
              <button
                type="button"
                onClick={() =>
                  downloadTextFile(
                    'pipeline-migration-report.json',
                    formattedJson,
                    'application/json;charset=utf-8'
                  )
                }
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover"
              >
                <Download className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{tr.downloadJsonBtn}</span>
              </button>
              <button
                type="button"
                data-testid="download-sarif-btn"
                onClick={() =>
                  downloadTextFile(
                    'pipeline-migration-audit.sarif.json',
                    formattedSarif,
                    'application/sarif+json;charset=utf-8'
                  )
                }
                className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover"
              >
                <Download className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{tr.downloadSarifBtn}</span>
              </button>
              <button
                type="button"
                data-testid="download-bundle-btn"
                onClick={() =>
                  downloadTextFile(
                    'pipeline-migration-bundle.json',
                    buildMigrationBundleJson(result),
                    'application/json;charset=utf-8'
                  )
                }
                className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-primary px-3 text-xs font-semibold text-white transition-colors hover:bg-primary-hover"
              >
                <Package className="h-3.5 w-3.5" aria-hidden="true" />
                <span>{tr.downloadBundleBtn}</span>
              </button>
            </div>
          </div>

          <pre
            data-testid="report-json-preview"
            className="max-h-[460px] overflow-auto rounded-xl border border-border bg-input p-4 font-mono text-xs leading-relaxed text-foreground"
          >
            {jsonFormat === 'sarif' ? formattedSarif : formattedJson}
          </pre>
        </div>
      )}
    </section>
  );
}

function MetricTile({
  label,
  value,
  highlight,
}: {
  label: string;
  value: number;
  highlight?: 'red';
}) {
  return (
    <div className="rounded-xl border border-border bg-input px-3.5 py-2.5">
      <div className="text-[11px] font-medium uppercase tracking-wide text-muted-foreground">
        {label}
      </div>
      <div
        className={`mt-0.5 text-lg font-bold tracking-tight ${
          highlight === 'red' ? 'text-red-600 dark:text-red-400' : 'text-foreground'
        }`}
      >
        {value}
      </div>
    </div>
  );
}

function TabButton({
  id,
  controlsId,
  testId,
  active,
  buttonRef,
  onClick,
  onKeyDown,
  icon,
  label,
}: {
  id: string;
  controlsId: string;
  testId: string;
  active: boolean;
  buttonRef: (el: HTMLButtonElement | null) => void;
  onClick: () => void;
  onKeyDown: (e: KeyboardEvent<HTMLButtonElement>) => void;
  icon: React.ReactNode;
  label: string;
}) {
  return (
    <button
      ref={buttonRef}
      id={id}
      type="button"
      role="tab"
      aria-selected={active}
      aria-controls={controlsId}
      tabIndex={active ? 0 : -1}
      data-testid={testId}
      onClick={onClick}
      onKeyDown={onKeyDown}
      className={`inline-flex h-9 items-center gap-1.5 rounded-xl px-3 text-xs font-semibold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary ${
        active
          ? 'bg-primary text-white'
          : 'border border-border bg-input text-muted-foreground hover:bg-hover hover:text-foreground'
      }`}
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}

function NumberedCodePane({ lines, emptyMessage }: { lines: string[]; emptyMessage: string }) {
  if (lines.length === 0) {
    return <div className="p-4 text-xs text-muted-foreground">{emptyMessage}</div>;
  }

  return (
    <pre className="max-h-[480px] min-w-0 overflow-x-auto overflow-y-auto p-3 font-mono text-xs leading-relaxed text-foreground">
      <code>
        {lines.map((line, idx) => (
          <div key={idx} className="flex min-w-max">
            <span
              aria-hidden="true"
              className="mr-3 inline-block w-8 shrink-0 select-none text-right text-muted-foreground/70"
            >
              {idx + 1}
            </span>
            <span className="whitespace-pre">{line || ' '}</span>
          </div>
        ))}
      </code>
    </pre>
  );
}
