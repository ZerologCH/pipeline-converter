(function () {
  try {
    var root = document.documentElement;
    var storedTheme = localStorage.getItem('zl-pipeline-theme');
    var prefersDark =
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: dark)').matches;
    var isDark = storedTheme === 'dark' || (storedTheme !== 'light' && prefersDark);
    if (isDark) {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }

    var storedLang = localStorage.getItem('zl-pipeline-lang');
    var lang = storedLang === 'de' || storedLang === 'en' ? storedLang : 'en';
    root.setAttribute('data-lang', lang);
    root.lang = lang === 'de' ? 'de-CH' : 'en';
  } catch (_err) {
    // Ignore storage access errors in restricted browser contexts.
  }
})();
