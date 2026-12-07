import type { Lang, MappingStatus, Readiness, Severity } from '../types';

export interface Translations {
  // Header & Nav
  brandSub: string;
  skipToContent: string;
  navConvert: string;
  navCompatibility: string;
  navDocs: string;
  navPublicGood: string;
  toggleLangAria: string;
  toggleThemeLightAria: string;
  toggleThemeDarkAria: string;
  openMenuAria: string;
  closeMenuAria: string;

  // Hero
  heroTitle: string;
  heroSubtitle: string;
  privacyPill: string;

  // Converter Card
  sourceLabel: string;
  targetLabel: string;
  swapAria: string;
  loadSampleBtn: string;
  testSecretGuardBtn: string;
  clearBtn: string;
  dropzoneTitle: string;
  dropzoneSubtitle: string;
  selectFileBtn: string;
  editorLabel: string;
  editorPlaceholder: string;
  convertShortcutHint: string;
  bytesUnit: string;
  advancedToggle: string;
  optStrictPins: string;
  optStrictPinsHelp: string;
  optAnnotateYaml: string;
  optAnnotateYamlHelp: string;
  optDefaultRunner: string;
  optDefaultRunnerPlaceholder: string;
  convertBtn: string;
  convertingBtn: string;

  // Errors
  errEmptyInput: string;
  errSamePlatform: string;
  errFileTooLarge: string;
  errConversionFailed: string;

  // Readiness Banner
  readinessReadyTitle: string;
  readinessReadyDesc: string;
  readinessReviewTitle: string;
  readinessReviewDesc: string;
  readinessBlockedTitle: string;
  readinessBlockedDesc: string;

  // Summary Metrics
  metricJobs: string;
  metricSteps: string;
  metricSecretsRef: string;
  metricSecretsRedacted: string;
  metricExact: string;
  metricEquivalent: string;
  metricPartial: string;
  metricUnsupported: string;
  metricBlocked: string;
  secretsNamesHeading: string;
  noSecretsReferenced: string;

  // Auto-detect banner
  detectPrompt: string;
  detectApplyBtn: string;

  // Tabs
  tabYaml: string;
  tabCompare: string;
  tabDag: string;
  tabDiagnostics: string;
  tabMatrix: string;
  tabReportMd: string;
  tabReportJson: string;

  // Compare Tab
  compareSourceHeading: string;
  compareTargetHeading: string;
  compareLinesLabel: string;
  compareRedactedNotice: string;
  compareEmpty: string;

  // Supply-Chain Pin Audit
  supplyChainTitle: string;
  supplyChainSubtitle: string;
  supplyChainEmpty: string;
  supplyChainFilteredEmpty: string;
  supplyChainSearchPlaceholder: string;
  supplyChainSearchAriaLabel: string;
  supplyChainKindAll: string;
  pinStatusSha: string;
  pinStatusTag: string;
  pinStatusFloating: string;
  pinStatusLocal: string;
  riskLow: string;
  riskMedium: string;
  riskHigh: string;

  // Secret Setup & Rotation Checklist
  secretChecklistTitle: string;
  secretChecklistSubtitle: string;
  secretChecklistEmpty: string;
  secretChecklistTotalBadge: string;
  secretChecklistRotateBadge: string;
  secretChecklistRotateTag: string;
  secretChecklistScopeLabel: string;
  downloadEnvExampleBtn: string;
  downloadSecretScriptBtn: string;
  copyEnvExampleBtn: string;

  // DAG Preview
  dagTitle: string;
  dagSubtitle: string;
  dagWaveLabel: string;
  dagWavesMetric: string;
  dagEdgesMetric: string;
  dagCriticalPathMetric: string;
  dagCycleWarning: string;
  dagEmpty: string;
  dagAfterLabel: string;
  dagStepsLabel: string;
  dagGateBadge: string;
  dagMatrixBadge: string;
  dagServicesLabel: string;
  dagSecretsRefLabel: string;

  // Actions
  copyBtn: string;
  copiedBtn: string;
  downloadYamlBtn: string;
  copyMermaidBtn: string;
  downloadMermaidBtn: string;
  downloadSupplyChainCsvBtn: string;
  copySecretScriptBtn: string;
  copyCommandBtn: string;
  copySourceBtn: string;
  copyMdBtn: string;
  copyJsonBtn: string;
  copySarifBtn: string;
  copyPrChecklistBtn: string;
  downloadPrChecklistBtn: string;
  downloadMdBtn: string;
  downloadJsonBtn: string;
  downloadSarifBtn: string;
  downloadBundleBtn: string;
  reportViewJson: string;
  reportViewSarif: string;

  // Diagnostics & Matrix
  filterAll: string;
  diagSearchPlaceholder: string;
  diagSearchAriaLabel: string;
  diagClearSearch: string;
  noDiagnostics: string;
  noDiagnosticsFiltered: string;
  sourceLocationLabel: string;
  remediationLabel: string;
  matrixColFeature: string;
  matrixColCount: string;
  matrixColStatus: string;
  matrixColNotes: string;
  matrixEmpty: string;
  rollbackTitle: string;

  // Status Labels
  statusLabels: Record<MappingStatus, string>;
  severityLabels: Record<Severity, string>;

  // Trust Pillars
  pillar1Title: string;
  pillar1Desc: string;
  pillar2Title: string;
  pillar2Desc: string;
  pillar3Title: string;
  pillar3Desc: string;

  // Footer
  footerMeta: string;
  footerPublicGood: string;
  footerCompatibility: string;
  footerDocs: string;
  footerStatus: string;
  footerLicense: string;
}

export const TRANSLATIONS: Record<Lang, Translations> = {
  en: {
    brandSub: 'Pipeline Converter',
    skipToContent: 'Skip to main content',
    navConvert: 'Convert',
    navCompatibility: 'Compatibility',
    navDocs: 'Docs',
    navPublicGood: 'Public Good',
    toggleLangAria: 'Switch language to German',
    toggleThemeLightAria: 'Switch to light theme',
    toggleThemeDarkAria: 'Switch to dark theme',
    openMenuAria: 'Open navigation menu',
    closeMenuAria: 'Close navigation menu',

    heroTitle: 'CI/CD Pipeline Converter',
    heroSubtitle:
      'Migrate across all 12 platforms (132 directions): GitHub Actions, GitLab CI/CD, Forgejo Actions, Gitea Actions, Woodpecker CI, Drone CI, Jenkins (Declarative), Azure DevOps Pipelines, Bitbucket Pipelines, CircleCI, Tekton Pipelines, and Argo Workflows locally in your browser.',
    privacyPill: '100% local in WebAssembly · Zero uploads · Pipelines never leave your browser',

    sourceLabel: 'Source platform',
    targetLabel: 'Target platform',
    swapAria: 'Swap source and target platforms',
    loadSampleBtn: 'Load Golden Sample',
    testSecretGuardBtn: 'Test Secret-Leak Guard',
    clearBtn: 'Clear',
    dropzoneTitle: 'Drop pipeline YAML or Declarative Jenkinsfile here or browse',
    dropzoneSubtitle:
      'Supports .yml, .yaml, and Jenkinsfile up to 2 MB · Scripted Jenkinsfiles are statically analyzed only',
    selectFileBtn: 'Select file',
    editorLabel: 'Pipeline YAML / Jenkinsfile input',
    editorPlaceholder:
      'Paste your CI/CD YAML or Declarative Jenkinsfile here or drop a file above...',
    convertShortcutHint: 'Ctrl+Enter',
    bytesUnit: 'bytes',
    advancedToggle: 'Advanced settings',
    optStrictPins: 'Strict supply-chain SHA pin check',
    optStrictPinsHelp: 'Flags unpinned mutable tags on third-party actions and container images.',
    optAnnotateYaml: 'Annotate generated output with migration notes',
    optAnnotateYamlHelp: 'Inserts concise comments where semantics differ or manual checks apply.',
    optDefaultRunner: 'Default runner / container image override (optional)',
    optDefaultRunnerPlaceholder: 'e.g. ubuntu-24.04, alpine:3.21, or any',
    convertBtn: 'Convert Pipeline',
    convertingBtn: 'Converting locally...',

    errEmptyInput: 'Please paste a pipeline YAML or Jenkinsfile, or select a file first.',
    errSamePlatform: 'Source and target platforms must be different.',
    errFileTooLarge: 'Input file exceeds the 2 MB local processing limit.',
    errConversionFailed: 'Conversion failed in local WASM engine.',

    readinessReadyTitle: 'Ready to Export',
    readinessReadyDesc:
      'All detected pipeline constructs mapped cleanly without blocking security or semantic gaps.',
    readinessReviewTitle: 'Review Required — Compatibility or Security Conditions',
    readinessReviewDesc:
      'Conversion succeeded with conditional or partial mappings. Review diagnostics before merging to production.',
    readinessBlockedTitle:
      'Blocked — Security Gate, Permission Loss, or Secret Redaction Requires Manual Action',
    readinessBlockedDesc:
      'Critical security controls, approval gates, scripted pipelines, or hardcoded secret literals require manual remediation before running this pipeline.',

    metricJobs: 'Jobs',
    metricSteps: 'Steps',
    metricSecretsRef: 'Secrets Ref',
    metricSecretsRedacted: 'Redacted',
    metricExact: 'Exact',
    metricEquivalent: 'Equivalent',
    metricPartial: 'Partial',
    metricUnsupported: 'Unsupported',
    metricBlocked: 'Blocked',
    secretsNamesHeading: 'Referenced secret names (values never inspected or stored):',
    noSecretsReferenced: 'None detected',

    detectPrompt: 'Detected source format:',
    detectApplyBtn: 'Switch source',

    tabYaml: 'Target Output',
    tabCompare: 'Compare',
    tabDag: 'Execution DAG',
    tabDiagnostics: 'Diagnostics & Security',
    tabMatrix: 'Feature Matrix',
    tabReportMd: 'Report (.md)',
    tabReportJson: 'Report (.json)',

    compareSourceHeading: 'Sanitized Source',
    compareTargetHeading: 'Target Output',
    compareLinesLabel: 'lines',
    compareRedactedNotice: 'Secret literals were redacted in the source pane before display.',
    compareEmpty: 'No content available for comparison.',

    supplyChainTitle: 'Supply-Chain & External Reference Pin Audit',
    supplyChainSubtitle:
      'Static pin inspection of container images, actions, orbs, tasks, and reusable templates — zero remote lookups.',
    supplyChainEmpty: 'No external container images, actions, or template references detected.',
    supplyChainFilteredEmpty: 'No external references match the selected pin status, kind, or search filter.',
    supplyChainSearchPlaceholder: 'Search references, kinds, or locations...',
    supplyChainSearchAriaLabel: 'Filter supply-chain references by name, kind, or location',
    supplyChainKindAll: 'All kinds',
    pinStatusSha: 'SHA-pinned',
    pinStatusTag: 'Version-tagged',
    pinStatusFloating: 'Unpinned / Floating',
    pinStatusLocal: 'Local',
    riskLow: 'Low',
    riskMedium: 'Medium',
    riskHigh: 'High',

    secretChecklistTitle: 'Secret Setup & Rotation Checklist',
    secretChecklistSubtitle:
      'Target-platform CLI setup templates and .env.example generated locally — zero secret values included.',
    secretChecklistEmpty: 'No secrets need to be configured for this pipeline.',
    secretChecklistTotalBadge: 'Secrets to configure',
    secretChecklistRotateBadge: 'Rotation required',
    secretChecklistRotateTag: 'Rotate immediately',
    secretChecklistScopeLabel: 'Scope',
    downloadEnvExampleBtn: 'Download .env.example',
    downloadSecretScriptBtn: 'Download setup script',
    copyEnvExampleBtn: 'Copy .env.example',

    dagTitle: 'Deterministic Execution DAG',
    dagSubtitle:
      'Topological execution waves computed locally from canonical Pipeline IR v1 job dependencies.',
    dagWaveLabel: 'Wave',
    dagWavesMetric: 'Waves',
    dagEdgesMetric: 'Dependencies',
    dagCriticalPathMetric: 'Critical Path',
    dagCycleWarning: 'Dependency cycle detected — execution order cannot be resolved',
    dagEmpty: 'No jobs or DAG waves were extracted for this conversion.',
    dagAfterLabel: 'after',
    dagStepsLabel: 'steps',
    dagGateBadge: 'Approval Gate',
    dagMatrixBadge: 'Matrix',
    dagServicesLabel: 'services',
    dagSecretsRefLabel: 'secret refs',

    copyBtn: 'Copy',
    copiedBtn: 'Copied',
    downloadYamlBtn: 'Download File',
    copyMermaidBtn: 'Copy Mermaid',
    downloadMermaidBtn: 'Download .mmd',
    downloadSupplyChainCsvBtn: 'Export CSV',
    copySecretScriptBtn: 'Copy setup script',
    copyCommandBtn: 'Copy CLI',
    copySourceBtn: 'Copy redacted',
    copyMdBtn: 'Copy .md',
    copyJsonBtn: 'Copy .json',
    copySarifBtn: 'Copy SARIF',
    copyPrChecklistBtn: 'Copy PR Checklist',
    downloadPrChecklistBtn: 'Download PR Checklist',
    downloadMdBtn: 'Download .md',
    downloadJsonBtn: 'Download .json',
    downloadSarifBtn: 'Download .sarif.json',
    downloadBundleBtn: 'Download Full Bundle',
    reportViewJson: 'Migration Report (.json)',
    reportViewSarif: 'SARIF 2.1.0 (.sarif.json)',

    filterAll: 'All',
    diagSearchPlaceholder: 'Filter by code, message, or path...',
    diagSearchAriaLabel: 'Filter diagnostics by code, message, or source path',
    diagClearSearch: 'Clear search',
    noDiagnostics: 'No warnings or security findings reported.',
    noDiagnosticsFiltered: 'No diagnostics match the selected status or search filter.',
    sourceLocationLabel: 'Source',
    remediationLabel: 'Manual remediation',
    matrixColFeature: 'Feature',
    matrixColCount: 'Count',
    matrixColStatus: 'Fidelity',
    matrixColNotes: 'Notes',
    matrixEmpty: 'No feature entries recorded.',
    rollbackTitle: 'Rollback & Verification Checklist',

    statusLabels: {
      exact: 'Exact',
      equivalent_with_conditions: 'Equivalent',
      partial: 'Partial',
      unsupported: 'Unsupported',
      blocked: 'Blocked',
      unknown: 'Unknown',
    },
    severityLabels: {
      info: 'Info',
      warning: 'Warning',
      blocker: 'Blocker',
    },

    pillar1Title: 'Deterministic WASM Engine',
    pillar1Desc: 'Runs offline in a Web Worker with a compiled Rust IR engine — zero LLM guesswork.',
    pillar2Title: 'Local Privacy Guarantee',
    pillar2Desc: 'Pipelines, tokens, and internal runner names never leave your browser.',
    pillar3Title: 'Security-First Migration',
    pillar3Desc: 'Preserves or flags permissions, approval gates, secret literals, and supply-chain pins.',

    footerMeta: 'ZeroLog Pipeline Converter · Local in browser · Zero server uploads',
    footerPublicGood: 'Public Good',
    footerCompatibility: 'Compatibility',
    footerDocs: 'Docs',
    footerStatus: 'status.json',
    footerLicense: 'Public Good — Free without account, zero trackers',
  },

  de: {
    brandSub: 'Pipeline Converter',
    skipToContent: 'Zum Hauptinhalt springen',
    navConvert: 'Konvertieren',
    navCompatibility: 'Kompatibilität',
    navDocs: 'Dokumentation',
    navPublicGood: 'Public Good',
    toggleLangAria: 'Sprache auf Englisch wechseln',
    toggleThemeLightAria: 'Helles Design aktivieren',
    toggleThemeDarkAria: 'Dunkles Design aktivieren',
    openMenuAria: 'Navigationsmenü öffnen',
    closeMenuAria: 'Navigationsmenü schliessen',

    heroTitle: 'CI/CD-Pipeline-Konverter',
    heroSubtitle:
      'Über alle 12 Plattformen (132 Richtungen) lokal im Browser migrieren: GitHub Actions, GitLab CI/CD, Forgejo Actions, Gitea Actions, Woodpecker CI, Drone CI, Jenkins (Declarative), Azure DevOps Pipelines, Bitbucket Pipelines, CircleCI, Tekton Pipelines und Argo Workflows.',
    privacyPill: '100 % lokal in WebAssembly · Keine Uploads · Pipelines verlassen nie Ihren Browser',

    sourceLabel: 'Quellplattform',
    targetLabel: 'Zielplattform',
    swapAria: 'Quell- und Zielplattform tauschen',
    loadSampleBtn: 'Beispiel laden',
    testSecretGuardBtn: 'Secret-Schutz testen',
    clearBtn: 'Leeren',
    dropzoneTitle: 'Pipeline-YAML oder Declarative Jenkinsfile hierhin ziehen oder Datei wählen',
    dropzoneSubtitle:
      'Unterstützt .yml, .yaml und Jenkinsfile bis 2 MB · Scripted Jenkinsfiles werden nur statisch analysiert',
    selectFileBtn: 'Datei auswählen',
    editorLabel: 'Pipeline-YAML- / Jenkinsfile-Eingabe',
    editorPlaceholder:
      'CI/CD-YAML oder Declarative Jenkinsfile hier einfügen oder oben eine Datei ablegen...',
    convertShortcutHint: 'Ctrl+Enter',
    bytesUnit: 'Bytes',
    advancedToggle: 'Erweiterte Einstellungen',
    optStrictPins: 'Strikte Supply-Chain-SHA-Pin-Prüfung',
    optStrictPinsHelp: 'Markiert ungepinnte mutable Tags bei fremden Actions und Container-Images.',
    optAnnotateYaml: 'Zielausgabe mit Migrationshinweisen kommentieren',
    optAnnotateYamlHelp: 'Fügt präzise Kommentare bei semantischen Unterschieden oder Prüfpunkten ein.',
    optDefaultRunner: 'Standard-Runner / Container-Image überschreiben (optional)',
    optDefaultRunnerPlaceholder: 'z. B. ubuntu-24.04, alpine:3.21 oder any',
    convertBtn: 'Pipeline konvertieren',
    convertingBtn: 'Konvertiere lokal...',

    errEmptyInput: 'Bitte zuerst eine Pipeline-YAML oder ein Jenkinsfile einfügen oder eine Datei auswählen.',
    errSamePlatform: 'Quell- und Zielplattform müssen unterschiedlich sein.',
    errFileTooLarge: 'Die Eingabedatei überschreitet das lokale Limit von 2 MB.',
    errConversionFailed: 'Konvertierung in der lokalen WASM-Engine fehlgeschlagen.',

    readinessReadyTitle: 'Bereit für den Export',
    readinessReadyDesc:
      'Alle erkannten Pipeline-Konstrukte wurden sauber ohne blockierende Sicherheits- oder Semantiklücken übertragen.',
    readinessReviewTitle: 'Prüfung erforderlich — Kompatibilitäts- oder Sicherheitsbedingungen',
    readinessReviewDesc:
      'Konvertierung mit bedingten oder teilweisen Mappings abgeschlossen. Bitte Diagnosen vor dem Produktiveinsatz prüfen.',
    readinessBlockedTitle:
      'Blockiert — Sicherheits-Gate, Berechtigungsverlust oder Secret-Redaktion erfordert manuellen Eingriff',
    readinessBlockedDesc:
      'Kritische Sicherheitskontrollen, Freigabe-Gates, Scripted Pipelines oder hartcodierte Secret-Literale müssen vor der Ausführung manuell bereinigt werden.',

    metricJobs: 'Jobs',
    metricSteps: 'Schritte',
    metricSecretsRef: 'Secrets-Ref.',
    metricSecretsRedacted: 'Redigiert',
    metricExact: 'Exakt',
    metricEquivalent: 'Äquivalent',
    metricPartial: 'Teilweise',
    metricUnsupported: 'Nicht unterst.',
    metricBlocked: 'Blockiert',
    secretsNamesHeading: 'Referenzierte Secret-Namen (Werte werden nie ausgewertet oder gespeichert):',
    noSecretsReferenced: 'Keine erkannt',

    detectPrompt: 'Erkanntes Quellformat:',
    detectApplyBtn: 'Quelle wechseln',

    tabYaml: 'Zielausgabe',
    tabCompare: 'Vergleich',
    tabDag: 'Ausführungs-DAG',
    tabDiagnostics: 'Diagnosen & Sicherheit',
    tabMatrix: 'Feature-Matrix',
    tabReportMd: 'Bericht (.md)',
    tabReportJson: 'Bericht (.json)',

    compareSourceHeading: 'Bereinigte Quelle',
    compareTargetHeading: 'Zielausgabe',
    compareLinesLabel: 'Zeilen',
    compareRedactedNotice: 'Secret-Literale wurden im Quellbereich vor der Anzeige redigiert.',
    compareEmpty: 'Kein Inhalt für den Vergleich verfügbar.',

    supplyChainTitle: 'Supply-Chain- & Referenz-Pin-Prüfung',
    supplyChainSubtitle:
      'Statische Pin-Prüfung von Container-Images, Actions, Orbs, Tasks und Templates — ohne Netzwerkabrufe.',
    supplyChainEmpty: 'Keine externen Container-Images, Actions oder Template-Referenzen erkannt.',
    supplyChainFilteredEmpty: 'Keine externen Referenzen für den gewählten Pin-Status-, Typ- oder Suchfilter.',
    supplyChainSearchPlaceholder: 'Nach Referenz, Typ oder Ort suchen...',
    supplyChainSearchAriaLabel: 'Supply-Chain-Referenzen nach Name, Typ oder Ort filtern',
    supplyChainKindAll: 'Alle Typen',
    pinStatusSha: 'SHA-gepinnt',
    pinStatusTag: 'Versions-Tag',
    pinStatusFloating: 'Ungepinnt / Floating',
    pinStatusLocal: 'Lokal',
    riskLow: 'Tief',
    riskMedium: 'Mittel',
    riskHigh: 'Hoch',

    secretChecklistTitle: 'Secret-Einrichtungs- & Rotations-Checkliste',
    secretChecklistSubtitle:
      'Zielplattform-CLI-Vorlagen und .env.example lokal erzeugt — garantiert ohne Secret-Werte.',
    secretChecklistEmpty: 'Für diese Pipeline müssen keine Secrets eingerichtet werden.',
    secretChecklistTotalBadge: 'Einzurichtende Secrets',
    secretChecklistRotateBadge: 'Rotation erforderlich',
    secretChecklistRotateTag: 'Sofort rotieren',
    secretChecklistScopeLabel: 'Bereich',
    downloadEnvExampleBtn: '.env.example laden',
    downloadSecretScriptBtn: 'Setup-Skript laden',
    copyEnvExampleBtn: '.env.example kopieren',

    dagTitle: 'Deterministischer Ausführungs-DAG',
    dagSubtitle:
      'Topologische Ausführungswellen, lokal aus den kanonischen Pipeline-IR-v1-Job-Abhängigkeiten berechnet.',
    dagWaveLabel: 'Welle',
    dagWavesMetric: 'Wellen',
    dagEdgesMetric: 'Abhängigkeiten',
    dagCriticalPathMetric: 'Kritischer Pfad',
    dagCycleWarning: 'Abhängigkeitszyklus erkannt — Ausführungsreihenfolge nicht auflösbar',
    dagEmpty: 'Für diese Konvertierung wurden keine Jobs oder DAG-Wellen extrahiert.',
    dagAfterLabel: 'nach',
    dagStepsLabel: 'Schritte',
    dagGateBadge: 'Freigabe-Gate',
    dagMatrixBadge: 'Matrix',
    dagServicesLabel: 'Services',
    dagSecretsRefLabel: 'Secret-Refs',

    copyBtn: 'Kopieren',
    copiedBtn: 'Kopiert',
    downloadYamlBtn: 'Datei herunterladen',
    copyMermaidBtn: 'Mermaid kopieren',
    downloadMermaidBtn: '.mmd laden',
    downloadSupplyChainCsvBtn: 'CSV exportieren',
    copySecretScriptBtn: 'Setup-Skript kopieren',
    copyCommandBtn: 'CLI kopieren',
    copySourceBtn: 'Redigiert kopieren',
    copyMdBtn: '.md kopieren',
    copyJsonBtn: '.json kopieren',
    copySarifBtn: 'SARIF kopieren',
    copyPrChecklistBtn: 'PR-Checkliste kopieren',
    downloadPrChecklistBtn: 'PR-Checkliste laden',
    downloadMdBtn: '.md herunterladen',
    downloadJsonBtn: '.json herunterladen',
    downloadSarifBtn: '.sarif.json laden',
    downloadBundleBtn: 'Komplettpaket laden',
    reportViewJson: 'Migrationsbericht (.json)',
    reportViewSarif: 'SARIF 2.1.0 (.sarif.json)',

    filterAll: 'Alle',
    diagSearchPlaceholder: 'Nach Code, Meldung oder Pfad filtern...',
    diagSearchAriaLabel: 'Diagnosen nach Code, Meldung oder Quellpfad filtern',
    diagClearSearch: 'Suche leeren',
    noDiagnostics: 'Keine Warnungen oder Sicherheitsfunde gemeldet.',
    noDiagnosticsFiltered: 'Keine Diagnosen für den gewählten Status- oder Suchfilter.',
    sourceLocationLabel: 'Quelle',
    remediationLabel: 'Manuelle Behebung',
    matrixColFeature: 'Feature',
    matrixColCount: 'Anzahl',
    matrixColStatus: 'Abbildungsgrad',
    matrixColNotes: 'Hinweise',
    matrixEmpty: 'Keine Feature-Einträge vorhanden.',
    rollbackTitle: 'Rollback- und Prüf-Checkliste',

    statusLabels: {
      exact: 'Exakt',
      equivalent_with_conditions: 'Äquivalent',
      partial: 'Teilweise',
      unsupported: 'Nicht unterstützt',
      blocked: 'Blockiert',
      unknown: 'Unbekannt',
    },
    severityLabels: {
      info: 'Info',
      warning: 'Warnung',
      blocker: 'Blocker',
    },

    pillar1Title: 'Deterministische WASM-Engine',
    pillar1Desc: 'Läuft offline im Web Worker mit kompilierter Rust-IR-Engine — ohne LLM-Raten.',
    pillar2Title: 'Lokale Datenschutzgarantie',
    pillar2Desc: 'Pipelines, Tokens und interne Runner-Namen verlassen niemals Ihren Browser.',
    pillar3Title: 'Security-First-Migration',
    pillar3Desc: 'Erhält oder markiert Berechtigungen, Freigabe-Gates, Secret-Literale und SHA-Pins.',

    footerMeta: 'ZeroLog Pipeline Converter · Lokal im Browser · Keine Server-Uploads',
    footerPublicGood: 'Public Good',
    footerCompatibility: 'Kompatibilität',
    footerDocs: 'Dokumentation',
    footerStatus: 'status.json',
    footerLicense: 'Public Good — Kostenlos ohne Konto, ohne Tracker',
  },
};

export function getReadinessCopy(lang: Lang, readiness: Readiness): { title: string; desc: string } {
  const tr = TRANSLATIONS[lang];
  if (readiness === 'ready') {
    return { title: tr.readinessReadyTitle, desc: tr.readinessReadyDesc };
  }
  if (readiness === 'blocked') {
    return { title: tr.readinessBlockedTitle, desc: tr.readinessBlockedDesc };
  }
  return { title: tr.readinessReviewTitle, desc: tr.readinessReviewDesc };
}
