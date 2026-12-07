import type { Lang } from '../types';
import { TRANSLATIONS } from '../i18n/translations';

export function Footer({ lang }: { lang: Lang }) {
  const tr = TRANSLATIONS[lang];

  return (
    <footer className="mt-16 border-t border-border">
      <div className="mx-auto flex max-w-[1280px] flex-col gap-3 px-4 py-7 text-xs text-muted-foreground sm:flex-row sm:items-center sm:justify-between sm:px-6 lg:px-8">
        <div className="flex items-start gap-2.5">
          <img
            src="/assets/zerolog-klein.webp"
            alt=""
            width={24}
            height={24}
            draggable={false}
            loading="lazy"
            decoding="async"
            className="mt-0.5 h-6 w-6 shrink-0 rounded-md"
          />
          <div className="space-y-1">
            <p className="text-foreground/90">{tr.footerMeta}</p>
            <p>{tr.footerLicense}</p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-4">
          <a
            href="https://zerolog.ch/public-good"
            target="_blank"
            rel="noopener noreferrer"
            className="transition-colors hover:text-foreground hover:underline"
          >
            {tr.footerPublicGood}
          </a>
          <a
            href="/compatibility/"
            className="transition-colors hover:text-foreground hover:underline"
          >
            {tr.footerCompatibility}
          </a>
          <a href="/docs/" className="transition-colors hover:text-foreground hover:underline">
            {tr.footerDocs}
          </a>
          <a
            href="/status.json"
            className="font-mono transition-colors hover:text-foreground hover:underline"
          >
            {tr.footerStatus}
          </a>
        </div>
      </div>
    </footer>
  );
}
