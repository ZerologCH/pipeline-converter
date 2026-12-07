(function () {
  var root = document.documentElement;
  var langBtn = document.getElementById('seo-lang-toggle');
  var themeBtn = document.getElementById('seo-theme-toggle');

  function syncLabels() {
    var lang = root.getAttribute('data-lang') === 'de' ? 'de' : 'en';
    var isDark = root.classList.contains('dark');
    if (langBtn) {
      langBtn.textContent = lang === 'de' ? 'EN' : 'DE';
      langBtn.setAttribute(
        'aria-label',
        lang === 'de' ? 'Switch language to English' : 'Sprache auf Deutsch wechseln'
      );
    }
    if (themeBtn) {
      themeBtn.setAttribute(
        'aria-label',
        isDark
          ? lang === 'de'
            ? 'Helles Design aktivieren'
            : 'Switch to light theme'
          : lang === 'de'
            ? 'Dunkles Design aktivieren'
            : 'Switch to dark theme'
      );
      var sun = themeBtn.querySelector('[data-icon="sun"]');
      var moon = themeBtn.querySelector('[data-icon="moon"]');
      if (sun && moon) {
        sun.hidden = !isDark;
        moon.hidden = isDark;
      }
    }
  }

  if (langBtn) {
    langBtn.addEventListener('click', function () {
      var next = root.getAttribute('data-lang') === 'de' ? 'en' : 'de';
      root.setAttribute('data-lang', next);
      root.lang = next === 'de' ? 'de-CH' : 'en';
      try {
        localStorage.setItem('zl-pipeline-lang', next);
      } catch (_err) {
        // Ignore storage errors
      }
      syncLabels();
    });
  }

  if (themeBtn) {
    themeBtn.addEventListener('click', function () {
      var nextDark = !root.classList.contains('dark');
      root.classList.toggle('dark', nextDark);
      try {
        localStorage.setItem('zl-pipeline-theme', nextDark ? 'dark' : 'light');
      } catch (_err) {
        // Ignore storage errors
      }
      syncLabels();
    });
  }

  syncLabels();
})();
