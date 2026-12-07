import { useEffect, useState } from 'react';
import { Shield } from 'lucide-react';
import type {
  ConvertOptions,
  ConvertRequest,
  ConvertResponse,
  Lang,
  Platform,
  Theme,
} from './types';
import { getDefaultTarget, normalizePlatformParam, PLATFORM_MAP } from './data/platforms';
import { GOLDEN_SAMPLES, SECRET_GUARD_SAMPLE } from './data/samples';
import { TRANSLATIONS } from './i18n/translations';
import { convertPipelineInWorker } from './utils/workerClient';
import { Header } from './components/Header';
import { ConverterCard } from './components/ConverterCard';
import { ResultCard } from './components/ResultCard';
import { TrustPillars } from './components/TrustPillars';
import { Footer } from './components/Footer';

const STORAGE_LANG_KEY = 'zl-pipeline-lang';
const STORAGE_THEME_KEY = 'zl-pipeline-theme';

function readInitialLang(): Lang {
  try {
    const stored = localStorage.getItem(STORAGE_LANG_KEY);
    if (stored === 'de' || stored === 'en') return stored;
  } catch {
    // Ignore storage access errors
  }
  return 'en';
}

function readInitialTheme(): Theme {
  try {
    const stored = localStorage.getItem(STORAGE_THEME_KEY);
    if (stored === 'dark' || stored === 'light') return stored;
    if (
      typeof window !== 'undefined' &&
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches
    ) {
      return 'dark';
    }
  } catch {
    // Ignore storage access errors
  }
  return 'light';
}

function readInitialPlatforms(): { source: Platform; target: Platform } {
  if (typeof window === 'undefined') {
    return { source: 'github-actions', target: 'gitlab-ci' };
  }
  const params = new URLSearchParams(window.location.search);
  const fromParam = normalizePlatformParam(params.get('from'));
  const toParam = normalizePlatformParam(params.get('to'));

  const source: Platform = fromParam ?? 'github-actions';
  let target: Platform = toParam ?? getDefaultTarget(source);
  if (target === source) {
    target = getDefaultTarget(source);
  }
  return { source, target };
}

export interface AppProps {
  converterFn?: (request: ConvertRequest) => Promise<ConvertResponse>;
}

export function App({ converterFn = convertPipelineInWorker }: AppProps) {
  const initialPlatforms = readInitialPlatforms();
  const [lang, setLang] = useState<Lang>(readInitialLang);
  const [theme, setTheme] = useState<Theme>(readInitialTheme);
  const [sourcePlatform, setSourcePlatform] = useState<Platform>(initialPlatforms.source);
  const [targetPlatform, setTargetPlatform] = useState<Platform>(initialPlatforms.target);
  const [inputYaml, setInputYaml] = useState<string>('');
  const [filename, setFilename] = useState<string>(PLATFORM_MAP[initialPlatforms.source].defaultFile);
  const [options, setOptions] = useState<ConvertOptions>({
    strict_supply_chain_pins: true,
    annotate_yaml: true,
    default_runner: '',
  });
  const [isConverting, setIsConverting] = useState<boolean>(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [result, setResult] = useState<ConvertResponse | null>(null);

  const tr = TRANSLATIONS[lang];

  useEffect(() => {
    const root = document.documentElement;
    root.lang = lang === 'de' ? 'de-CH' : 'en';
    root.setAttribute('data-lang', lang);
    try {
      localStorage.setItem(STORAGE_LANG_KEY, lang);
    } catch {
      // Ignore storage access errors
    }
  }, [lang]);

  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle('dark', theme === 'dark');
    try {
      localStorage.setItem(STORAGE_THEME_KEY, theme);
    } catch {
      // Ignore storage access errors
    }
  }, [theme]);

  useEffect(() => {
    if (typeof window === 'undefined' || window.location.pathname !== '/') return;
    try {
      const params = new URLSearchParams(window.location.search);
      if (params.get('from') === sourcePlatform && params.get('to') === targetPlatform) {
        return;
      }
      params.set('from', sourcePlatform);
      params.set('to', targetPlatform);
      const nextUrl = `${window.location.pathname}?${params.toString()}${window.location.hash}`;
      window.history.replaceState(null, '', nextUrl);
    } catch {
      // Ignore history errors in restricted sandboxes
    }
  }, [sourcePlatform, targetPlatform]);

  const handleSourceChange = (nextSource: Platform) => {
    setSourcePlatform(nextSource);
    if (nextSource === targetPlatform) {
      setTargetPlatform(getDefaultTarget(nextSource));
    }
    if (!inputYaml.trim()) {
      setFilename(PLATFORM_MAP[nextSource].defaultFile);
    }
    setErrorMessage(null);
  };

  const handleApplyDetectedPlatform = (detectedSource: Platform) => {
    const prevSource = sourcePlatform;
    setSourcePlatform(detectedSource);
    if (detectedSource === targetPlatform) {
      setTargetPlatform(prevSource !== detectedSource ? prevSource : getDefaultTarget(detectedSource));
    }
    if (!filename || filename === PLATFORM_MAP[prevSource].defaultFile) {
      setFilename(PLATFORM_MAP[detectedSource].defaultFile);
    }
    setErrorMessage(null);
  };

  const handleTargetChange = (nextTarget: Platform) => {
    setTargetPlatform(nextTarget);
    if (nextTarget === sourcePlatform) {
      setSourcePlatform(getDefaultTarget(nextTarget));
    }
    setErrorMessage(null);
  };

  const handleSwapPlatforms = () => {
    const prevSource = sourcePlatform;
    const prevTarget = targetPlatform;
    setSourcePlatform(prevTarget);
    setTargetPlatform(prevSource);
    if (!inputYaml.trim()) {
      setFilename(PLATFORM_MAP[prevTarget].defaultFile);
    }
    setErrorMessage(null);
  };

  const handleLoadGoldenSample = () => {
    const sample = GOLDEN_SAMPLES[sourcePlatform];
    setInputYaml(sample.yaml);
    setFilename(sample.filename);
    setErrorMessage(null);
  };

  const handleLoadSecretGuardSample = () => {
    setSourcePlatform('github-actions');
    if (targetPlatform === 'github-actions') {
      setTargetPlatform('gitlab-ci');
    }
    setInputYaml(SECRET_GUARD_SAMPLE.yaml);
    setFilename(SECRET_GUARD_SAMPLE.filename);
    setErrorMessage(null);
  };

  const handleClear = () => {
    setInputYaml('');
    setFilename(PLATFORM_MAP[sourcePlatform].defaultFile);
    setResult(null);
    setErrorMessage(null);
  };

  const handleConvert = async () => {
    if (!inputYaml.trim()) {
      setErrorMessage(tr.errEmptyInput);
      return;
    }
    if (sourcePlatform === targetPlatform) {
      setErrorMessage(tr.errSamePlatform);
      return;
    }

    setIsConverting(true);
    setErrorMessage(null);

    try {
      const override = options.default_runner?.trim() || undefined;
      const isContainerTarget =
        targetPlatform === 'gitlab-ci' ||
        targetPlatform === 'woodpecker-ci' ||
        targetPlatform === 'drone-ci' ||
        targetPlatform === 'bitbucket-pipelines' ||
        targetPlatform === 'circleci' ||
        targetPlatform === 'tekton' ||
        targetPlatform === 'argo-workflows';
      const request: ConvertRequest = {
        source_platform: sourcePlatform,
        target_platform: targetPlatform,
        input_yaml: inputYaml,
        filename: filename || PLATFORM_MAP[sourcePlatform].defaultFile,
        options: {
          strict_supply_chain_pins: options.strict_supply_chain_pins,
          annotate_yaml: options.annotate_yaml,
          default_runner: isContainerTarget ? undefined : override,
          default_image: isContainerTarget ? override : undefined,
        },
      };
      const conversion = await converterFn(request);
      setResult(conversion);
    } catch (err) {
      const detail = err instanceof Error ? err.message : String(err);
      setErrorMessage(detail ? `${tr.errConversionFailed} ${detail}` : tr.errConversionFailed);
    } finally {
      setIsConverting(false);
    }
  };

  return (
    <div className="flex min-h-screen flex-col bg-background text-foreground">
      <a
        href="#main-content"
        data-testid="skip-to-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-lg focus:bg-primary focus:px-4 focus:py-2 focus:text-sm focus:font-semibold focus:text-white focus:shadow-lg focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-2"
      >
        {tr.skipToContent}
      </a>
      <Header
        lang={lang}
        theme={theme}
        onToggleLang={() => setLang((prev) => (prev === 'de' ? 'en' : 'de'))}
        onToggleTheme={() => setTheme((prev) => (prev === 'dark' ? 'light' : 'dark'))}
      />

      <main id="main-content" className="flex-1 px-4 pt-10 sm:px-6 sm:pt-14 lg:px-8">
        <div className="mx-auto mb-8 max-w-[960px] text-center">
          <h1 className="text-3xl font-bold tracking-tight text-foreground sm:text-[40px] sm:leading-[1.15]">
            {tr.heroTitle}
          </h1>
          <p className="mx-auto mt-3 max-w-2xl text-base text-muted-foreground sm:text-[17px]">
            {tr.heroSubtitle}
          </p>
          <div className="mt-4 inline-flex items-center gap-2 rounded-full border border-border bg-card px-3.5 py-1.5 text-xs font-medium text-muted-foreground">
            <Shield className="h-3.5 w-3.5 shrink-0 text-primary" aria-hidden="true" />
            <span>{tr.privacyPill}</span>
          </div>
        </div>

        <ConverterCard
          lang={lang}
          sourcePlatform={sourcePlatform}
          targetPlatform={targetPlatform}
          inputYaml={inputYaml}
          filename={filename}
          options={options}
          isConverting={isConverting}
          errorMessage={errorMessage}
          onSourceChange={handleSourceChange}
          onApplyDetectedPlatform={handleApplyDetectedPlatform}
          onTargetChange={handleTargetChange}
          onSwapPlatforms={handleSwapPlatforms}
          onInputChange={(yaml, nextFilename) => {
            setInputYaml(yaml);
            if (nextFilename) setFilename(nextFilename);
            setErrorMessage(null);
          }}
          onOptionsChange={setOptions}
          onLoadGoldenSample={handleLoadGoldenSample}
          onLoadSecretGuardSample={handleLoadSecretGuardSample}
          onClear={handleClear}
          onConvert={() => void handleConvert()}
          onFileError={(msg) => setErrorMessage(msg)}
        />

        {result && <ResultCard lang={lang} result={result} />}

        <TrustPillars lang={lang} />
      </main>

      <Footer lang={lang} />
    </div>
  );
}

export default App;
