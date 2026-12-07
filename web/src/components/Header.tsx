import { useState } from 'react';
import { ExternalLink, Menu, Moon, Sun, X } from 'lucide-react';
import type { Lang, Theme } from '../types';
import { TRANSLATIONS } from '../i18n/translations';

interface HeaderProps {
  lang: Lang;
  theme: Theme;
  onToggleLang: () => void;
  onToggleTheme: () => void;
}

export function Header({ lang, theme, onToggleLang, onToggleTheme }: HeaderProps) {
  const [mobileOpen, setMobileOpen] = useState(false);
  const tr = TRANSLATIONS[lang];

  return (
    <header className="sticky top-0 z-30 border-b border-border bg-background/95 backdrop-blur">
      <div className="mx-auto flex h-20 max-w-[1280px] items-center justify-between gap-4 px-4 sm:px-6 lg:px-8">
        <a
          href="/"
          className="inline-flex items-center gap-3 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:rounded-lg"
        >
          <img
            src="/assets/zerolog-klein.webp"
            alt=""
            width={32}
            height={32}
            draggable={false}
            className="h-8 w-8 shrink-0 rounded-lg"
          />
          <span className="text-[17px] font-bold tracking-tight text-foreground">ZeroLog</span>
          <span className="hidden h-[18px] w-px bg-border sm:block" aria-hidden="true" />
          <span className="hidden text-sm font-medium text-muted-foreground sm:block">
            {tr.brandSub}
          </span>
        </a>

        <nav className="hidden items-center gap-1.5 lg:flex" aria-label="Primary">
          <a
            href="/"
            aria-current="page"
            className="inline-flex h-9 items-center rounded-xl bg-primary px-3.5 text-sm font-medium text-white transition-colors hover:bg-primary-hover"
          >
            {tr.navConvert}
          </a>
          <a
            href="/compatibility/"
            className="inline-flex h-9 items-center rounded-xl border border-transparent px-3.5 text-sm font-medium text-muted-foreground transition-colors hover:border-border hover:bg-hover hover:text-foreground"
          >
            {tr.navCompatibility}
          </a>
          <a
            href="/docs/"
            className="inline-flex h-9 items-center rounded-xl border border-transparent px-3.5 text-sm font-medium text-muted-foreground transition-colors hover:border-border hover:bg-hover hover:text-foreground"
          >
            {tr.navDocs}
          </a>
          <a
            href="https://zerolog.ch/public-good"
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex h-9 items-center gap-1.5 rounded-xl border border-transparent px-3.5 text-sm font-medium text-muted-foreground transition-colors hover:border-border hover:bg-hover hover:text-foreground"
          >
            <span>{tr.navPublicGood}</span>
            <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
          </a>
        </nav>

        <div className="flex items-center gap-2">
          <button
            type="button"
            data-testid="lang-toggle"
            onClick={onToggleLang}
            aria-label={tr.toggleLangAria}
            className="inline-flex h-9 min-w-[42px] items-center justify-center rounded-xl border border-border bg-card px-2.5 text-xs font-semibold tracking-wide text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            {lang === 'de' ? 'EN' : 'DE'}
          </button>

          <button
            type="button"
            data-testid="theme-toggle"
            onClick={onToggleTheme}
            aria-label={theme === 'dark' ? tr.toggleThemeLightAria : tr.toggleThemeDarkAria}
            className="inline-flex h-9 w-9 items-center justify-center rounded-xl border border-border bg-card text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
          >
            {theme === 'dark' ? (
              <Sun className="h-4 w-4" aria-hidden="true" />
            ) : (
              <Moon className="h-4 w-4" aria-hidden="true" />
            )}
          </button>

          <button
            type="button"
            onClick={() => setMobileOpen((prev) => !prev)}
            aria-label={mobileOpen ? tr.closeMenuAria : tr.openMenuAria}
            aria-expanded={mobileOpen}
            className="inline-flex h-9 w-9 items-center justify-center rounded-xl border border-border bg-card text-foreground transition-colors hover:bg-hover focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary lg:hidden"
          >
            {mobileOpen ? (
              <X className="h-4 w-4" aria-hidden="true" />
            ) : (
              <Menu className="h-4 w-4" aria-hidden="true" />
            )}
          </button>
        </div>
      </div>

      {mobileOpen && (
        <nav
          className="border-t border-border bg-background px-4 py-3 lg:hidden"
          aria-label="Mobile navigation"
        >
          <div className="flex flex-col gap-1.5">
            <a
              href="/"
              aria-current="page"
              onClick={() => setMobileOpen(false)}
              className="flex h-10 items-center rounded-xl bg-primary px-3.5 text-sm font-medium text-white"
            >
              {tr.navConvert}
            </a>
            <a
              href="/compatibility/"
              className="flex h-10 items-center rounded-xl px-3.5 text-sm font-medium text-foreground hover:bg-hover"
            >
              {tr.navCompatibility}
            </a>
            <a
              href="/docs/"
              className="flex h-10 items-center rounded-xl px-3.5 text-sm font-medium text-foreground hover:bg-hover"
            >
              {tr.navDocs}
            </a>
            <a
              href="https://zerolog.ch/public-good"
              target="_blank"
              rel="noopener noreferrer"
              className="flex h-10 items-center justify-between rounded-xl px-3.5 text-sm font-medium text-foreground hover:bg-hover"
            >
              <span>{tr.navPublicGood}</span>
              <ExternalLink className="h-3.5 w-3.5 text-muted-foreground" aria-hidden="true" />
            </a>
          </div>
        </nav>
      )}
    </header>
  );
}
