import { useMemo, useRef, useState } from 'react';
import {
  AlertCircle,
  ArrowLeftRight,
  ChevronDown,
  ChevronUp,
  FileCode2,
  Layers,
  Play,
  Settings,
  ShieldAlert,
  Sparkles,
  Trash2,
  Upload,
  Wand2,
} from 'lucide-react';
import type { ConvertOptions, Lang, Platform } from '../types';
import { PLATFORM_MAP, PLATFORMS } from '../data/platforms';
import { TRANSLATIONS } from '../i18n/translations';
import { detectSourcePlatform } from '../utils/detectPlatform';

const MAX_FILE_BYTES = 2 * 1024 * 1024;

interface ConverterCardProps {
  lang: Lang;
  sourcePlatform: Platform;
  targetPlatform: Platform;
  inputYaml: string;
  filename: string;
  options: ConvertOptions;
  isConverting: boolean;
  errorMessage: string | null;
  onSourceChange: (platform: Platform) => void;
  onApplyDetectedPlatform: (platform: Platform) => void;
  onTargetChange: (platform: Platform) => void;
  onSwapPlatforms: () => void;
  onInputChange: (yaml: string, filename?: string) => void;
  onOptionsChange: (options: ConvertOptions) => void;
  onLoadGoldenSample: () => void;
  onLoadSecretGuardSample: () => void;
  onClear: () => void;
  onConvert: () => void;
  onFileError: (message: string) => void;
}

export function ConverterCard({
  lang,
  sourcePlatform,
  targetPlatform,
  inputYaml,
  filename,
  options,
  isConverting,
  errorMessage,
  onSourceChange,
  onApplyDetectedPlatform,
  onTargetChange,
  onSwapPlatforms,
  onInputChange,
  onOptionsChange,
  onLoadGoldenSample,
  onLoadSecretGuardSample,
  onClear,
  onConvert,
  onFileError,
}: ConverterCardProps) {
  const tr = TRANSLATIONS[lang];
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [dragActive, setDragActive] = useState(false);
  const [advancedOpen, setAdvancedOpen] = useState(false);

  const byteSize = new TextEncoder().encode(inputYaml).length;

  const detectedSource = useMemo(() => {
    if (inputYaml.trim().length === 0) return null;
    const res = detectSourcePlatform(inputYaml, filename);
    if (!res.detected || !res.platform || res.platform === sourcePlatform) {
      return null;
    }
    return res;
  }, [inputYaml, filename, sourcePlatform]);

  const handleFiles = async (files: FileList | null) => {
    if (!files || files.length === 0) return;
    const file = files[0];
    if (file.size > MAX_FILE_BYTES) {
      onFileError(tr.errFileTooLarge);
      return;
    }
    const text = await file.text();
    onInputChange(text, file.name);
  };

  return (
    <section
      aria-label="Pipeline Converter"
      className="mx-auto max-w-[960px] rounded-2xl border border-border bg-card p-5 sm:p-7"
    >
      {/* Source / Swap / Target Row */}
      <div className="grid grid-cols-1 items-end gap-3 md:grid-cols-[1fr_auto_1fr]">
        <div>
          <label
            htmlFor="source-platform"
            className="mb-1.5 block text-xs font-semibold uppercase tracking-wide text-muted-foreground"
          >
            {tr.sourceLabel}
          </label>
          <div className="relative">
            <Layers
              className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
            <select
              id="source-platform"
              data-testid="source-platform"
              value={sourcePlatform}
              onChange={(e) => onSourceChange(e.target.value as Platform)}
              className="h-11 w-full appearance-none rounded-xl border border-border bg-input pl-10 pr-9 text-sm font-medium text-foreground transition-colors hover:border-muted-foreground/60 focus:border-primary focus:outline-none"
            >
              {PLATFORMS.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.defaultFile})
                </option>
              ))}
            </select>
            <ChevronDown
              className="pointer-events-none absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
          </div>
        </div>

        <div className="flex justify-center md:pb-0.5">
          <button
            type="button"
            data-testid="swap-platforms"
            onClick={onSwapPlatforms}
            aria-label={tr.swapAria}
            title={tr.swapAria}
            className="inline-flex h-10 w-10 items-center justify-center rounded-xl border border-border bg-input text-muted-foreground transition-colors hover:bg-hover hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            <ArrowLeftRight className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        <div>
          <label
            htmlFor="target-platform"
            className="mb-1.5 block text-xs font-semibold uppercase tracking-wide text-muted-foreground"
          >
            {tr.targetLabel}
          </label>
          <div className="relative">
            <Layers
              className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
            <select
              id="target-platform"
              data-testid="target-platform"
              value={targetPlatform}
              onChange={(e) => onTargetChange(e.target.value as Platform)}
              className="h-11 w-full appearance-none rounded-xl border border-border bg-input pl-10 pr-9 text-sm font-medium text-foreground transition-colors hover:border-muted-foreground/60 focus:border-primary focus:outline-none"
            >
              {PLATFORMS.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.defaultFile})
                </option>
              ))}
            </select>
            <ChevronDown
              className="pointer-events-none absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
          </div>
        </div>
      </div>

      {/* Quick Sample Loader Bar */}
      <div className="mt-4 flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            data-testid="load-sample-btn"
            onClick={onLoadGoldenSample}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            <Sparkles className="h-3.5 w-3.5 text-primary" aria-hidden="true" />
            <span>{tr.loadSampleBtn}</span>
          </button>
          <button
            type="button"
            data-testid="load-secret-sample-btn"
            onClick={onLoadSecretGuardSample}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-3 text-xs font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            <ShieldAlert className="h-3.5 w-3.5 text-amber-500" aria-hidden="true" />
            <span>{tr.testSecretGuardBtn}</span>
          </button>
        </div>

        {inputYaml.length > 0 && (
          <button
            type="button"
            onClick={onClear}
            className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-border bg-input px-2.5 text-xs font-medium text-muted-foreground transition-colors hover:bg-hover hover:text-foreground"
          >
            <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{tr.clearBtn}</span>
          </button>
        )}
      </div>

      {/* Dashed Dropzone */}
      <div
        onDragEnter={(e) => {
          e.preventDefault();
          setDragActive(true);
        }}
        onDragOver={(e) => {
          e.preventDefault();
          setDragActive(true);
        }}
        onDragLeave={() => setDragActive(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragActive(false);
          void handleFiles(e.dataTransfer.files);
        }}
        className={`mt-4 rounded-xl border border-dashed p-5 text-center transition-colors ${
          dragActive
            ? 'border-primary bg-primary/5'
            : 'border-border bg-input hover:border-muted-foreground/60'
        }`}
      >
        <input
          ref={fileInputRef}
          type="file"
          accept=".yml,.yaml,.Jenkinsfile,.jenkinsfile,.groovy,text/yaml,application/x-yaml,text/plain"
          className="sr-only"
          aria-label={tr.selectFileBtn}
          onChange={(e) => {
            void handleFiles(e.target.files);
            e.target.value = '';
          }}
        />
        <div className="mx-auto mb-2.5 flex h-10 w-10 items-center justify-center rounded-xl border border-border bg-card text-foreground">
          <Upload className="h-4 w-4" aria-hidden="true" />
        </div>
        <p className="text-sm font-semibold text-foreground">{tr.dropzoneTitle}</p>
        <p className="mt-0.5 text-xs text-muted-foreground">{tr.dropzoneSubtitle}</p>
        <button
          type="button"
          onClick={() => fileInputRef.current?.click()}
          className="mt-3 inline-flex h-9 items-center gap-2 rounded-xl border border-border bg-card px-3.5 text-xs font-semibold text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
        >
          <FileCode2 className="h-3.5 w-3.5 text-muted-foreground" aria-hidden="true" />
          <span>{tr.selectFileBtn}</span>
        </button>
      </div>

      {/* Integrated Monospace YAML Editor */}
      <div className="mt-4 overflow-hidden rounded-xl border border-border bg-input">
        <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-card px-3.5 py-2 text-xs">
          <label htmlFor="pipeline-input" className="font-mono font-medium text-foreground">
            {filename || tr.editorLabel}
          </label>
          <div className="flex items-center gap-2 font-mono text-muted-foreground">
            <kbd className="hidden rounded border border-border bg-input px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground sm:inline-block">
              {tr.convertShortcutHint}
            </kbd>
            <span>
              {byteSize.toLocaleString()} {tr.bytesUnit}
            </span>
          </div>
        </div>
        <textarea
          id="pipeline-input"
          data-testid="pipeline-input"
          value={inputYaml}
          onChange={(e) => onInputChange(e.target.value)}
          onKeyDown={(e) => {
            if ((e.ctrlKey || e.metaKey) && e.key === 'Enter' && !isConverting) {
              e.preventDefault();
              onConvert();
            }
          }}
          placeholder={tr.editorPlaceholder}
          spellCheck={false}
          rows={11}
          className="block w-full resize-y bg-input p-3.5 font-mono text-[13px] leading-relaxed text-foreground placeholder:text-muted-foreground focus:outline-none"
        />
      </div>

      {/* Local Source Auto-Detection Suggestion Banner */}
      {detectedSource && detectedSource.platform && (
        <div
          role="status"
          aria-live="polite"
          data-testid="platform-detect-banner"
          className="mt-3 flex flex-wrap items-center justify-between gap-2.5 rounded-xl border border-primary/35 bg-primary/5 px-3.5 py-2.5 text-xs"
        >
          <div className="flex min-w-0 items-start gap-2">
            <Wand2 className="mt-0.5 h-4 w-4 shrink-0 text-primary" aria-hidden="true" />
            <div className="min-w-0">
              <span className="font-semibold text-foreground">
                {tr.detectPrompt} {PLATFORM_MAP[detectedSource.platform].name}
              </span>
              {(lang === 'de' ? detectedSource.reason_de : detectedSource.reason_en) && (
                <span className="mt-0.5 block break-words text-[11px] text-muted-foreground">
                  {lang === 'de' ? detectedSource.reason_de : detectedSource.reason_en}
                </span>
              )}
            </div>
          </div>
          <button
            type="button"
            data-testid="apply-detected-platform-btn"
            onClick={() => onApplyDetectedPlatform(detectedSource.platform!)}
            className="inline-flex h-8 shrink-0 items-center gap-1.5 rounded-lg bg-primary px-3 text-xs font-semibold text-white transition-colors hover:bg-primary-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            <span>
              {tr.detectApplyBtn}: {PLATFORM_MAP[detectedSource.platform].shortName}
            </span>
          </button>
        </div>
      )}

      {/* Collapsible Advanced Settings + Primary CTA */}
      <div className="mt-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <button
          type="button"
          data-testid="advanced-toggle"
          onClick={() => setAdvancedOpen((prev) => !prev)}
          aria-expanded={advancedOpen}
          className="inline-flex h-10 items-center justify-center gap-2 self-start rounded-xl border border-border bg-input px-3.5 text-sm font-medium text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
        >
          <Settings className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
          <span>{tr.advancedToggle}</span>
          {advancedOpen ? (
            <ChevronUp className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
          ) : (
            <ChevronDown className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
          )}
        </button>

        <button
          type="button"
          data-testid="convert-btn"
          disabled={isConverting}
          onClick={onConvert}
          className="inline-flex h-11 items-center justify-center gap-2 rounded-xl bg-primary px-6 text-sm font-semibold text-white transition-colors hover:bg-primary-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-2 disabled:pointer-events-none disabled:opacity-50"
        >
          <Play className="h-4 w-4" aria-hidden="true" />
          <span>{isConverting ? tr.convertingBtn : tr.convertBtn}</span>
        </button>
      </div>

      {isConverting && (
        <div
          className="mt-4 h-1.5 w-full overflow-hidden rounded-full bg-hover"
          role="progressbar"
          aria-label={tr.convertingBtn}
        >
          <div className="zl-progress-bar h-full rounded-full bg-primary" />
        </div>
      )}

      {advancedOpen && (
        <div className="mt-4 space-y-4 rounded-xl border border-border bg-input p-4">
          <label className="flex cursor-pointer items-start gap-3">
            <input
              type="checkbox"
              data-testid="opt-strict-pins"
              checked={options.strict_supply_chain_pins}
              onChange={(e) =>
                onOptionsChange({
                  ...options,
                  strict_supply_chain_pins: e.target.checked,
                })
              }
              className="mt-0.5 h-4 w-4 rounded border-border accent-primary"
            />
            <span>
              <span className="block text-sm font-medium text-foreground">{tr.optStrictPins}</span>
              <span className="block text-xs text-muted-foreground">{tr.optStrictPinsHelp}</span>
            </span>
          </label>

          <label className="flex cursor-pointer items-start gap-3">
            <input
              type="checkbox"
              data-testid="opt-annotate-yaml"
              checked={options.annotate_yaml}
              onChange={(e) =>
                onOptionsChange({
                  ...options,
                  annotate_yaml: e.target.checked,
                })
              }
              className="mt-0.5 h-4 w-4 rounded border-border accent-primary"
            />
            <span>
              <span className="block text-sm font-medium text-foreground">
                {tr.optAnnotateYaml}
              </span>
              <span className="block text-xs text-muted-foreground">{tr.optAnnotateYamlHelp}</span>
            </span>
          </label>

          <div>
            <label
              htmlFor="default-runner-override"
              className="mb-1.5 block text-xs font-semibold text-foreground"
            >
              {tr.optDefaultRunner}
            </label>
            <input
              id="default-runner-override"
              data-testid="opt-default-runner"
              type="text"
              value={options.default_runner ?? ''}
              onChange={(e) =>
                onOptionsChange({
                  ...options,
                  default_runner: e.target.value,
                })
              }
              placeholder={tr.optDefaultRunnerPlaceholder}
              className="h-10 w-full rounded-xl border border-border bg-card px-3.5 font-mono text-xs text-foreground placeholder:text-muted-foreground focus:border-primary focus:outline-none"
            />
          </div>
        </div>
      )}

      {errorMessage && (
        <div
          role="alert"
          data-testid="error-banner"
          className="mt-4 flex items-start gap-2.5 rounded-xl border border-red-500/40 bg-red-500/10 p-3.5 text-sm text-red-700 dark:text-red-300"
        >
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
          <span>{errorMessage}</span>
        </div>
      )}
    </section>
  );
}
