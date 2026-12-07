# Design Guide & Audit — ZeroLog Pipeline Converter

## 1. Source of Truth

The visual design of ZeroLog Pipeline Converter follows [https://converter.zerolog.ch/](https://converter.zerolog.ch/) (ZeroLog Network Converter), per Masterplan v2 §3. No invented color palettes, no generic third-party UI kits, no marketing hero bloat, and no emojis.

### Captured Reference Audit Screenshots

Captured directly from `https://converter.zerolog.ch/` and stored under `docs/design-audit/`:

| Viewport & Theme | Reference Screenshot | Observed Layout Characteristics |
|---|---|---|
| Desktop Light (`1440x900`) | [ref-light-1440.png](docs/design-audit/ref-light-1440.png) | Full-width top bar with official `.Z` ZeroLog icon, centered navigation pill group, right-aligned support/language/theme controls; centered converter card (`max-width` constrained) with side-by-side Source -> Target selectors, dashed dropzone/input surface, secondary options button on left, purple primary action button on right; 3-column minimal trust strip below card (Local / Secure / Cross-Platform) |
| Desktop Dark (`1440x900`) | [ref-dark-1440.png](docs/design-audit/ref-dark-1440.png) | Near-black canvas (`#0D0D10`), subtly elevated card surface (`#141417`), crisp 1 px hairline borders (`#303036`), high-contrast foreground (`#FAFAFA`), identical `#633BFF` primary accent |
| Mobile Light (`390x844`) | [ref-light-390.png](docs/design-audit/ref-light-390.png) | Compact header with logo + wordmark, `DE`/`EN` toggle, theme toggle, menu button; stacked vertical Source -> arrow -> Target selectors inside card; full-width controls; zero horizontal overflow; centered trust pillars stacked vertically; minimal single-column footer |

---

## 2. Exact Design Token Mapping

The CSS custom properties below are enforced in both the stylesheet and automated Playwright E2E checks (`tests/e2e/deep/deep.spec.mjs`):

| Token | Light Mode (`:root`) | Dark Mode (`html.dark`) | Usage |
|---|---|---|---|
| `--bg` | `#FFFFFF` | `#0D0D10` | Page canvas background |
| `--card` | `#FAFAFA` | `#141417` | Converter workspace card, panels, result containers |
| `--input` | `#FFFFFF` | `#111114` | Editor and input field surfaces |
| `--border` | `#E4E4E7` | `#303036` | 1 px structural borders, dividers, dashed upload zone |
| `--fg` | `#09090B` | `#FAFAFA` | Primary headings, labels, body text |
| `--muted-fg` | `#71717A` | `#A1A1AA` | Secondary captions, metadata, helper text |
| `--accent` | `#633BFF` | `#633BFF` | Primary Convert CTA, active pill/tab indicator, focus rings |
| `--accent-hover` | `#532BE8` | `#734FFF` | Primary action hover state |
| `--hover` | `#F4F4F5` | `#202024` | Neutral button and row hover background |

### Secondary & Semantic Tokens

- **Muted text:** `--muted-fg` (`#71717A` light / `#A1A1AA` dark) maintaining >= 4.5:1 WCAG AA contrast against `--bg` and `--card`.
- **Diagnostic severity indicators:** Never rely on color alone — every status (`ready`, `review_required`, `blocked`, `exact`, `equivalent_with_conditions`, `partial`, `unsupported`, `unknown`) renders an explicit text badge and icon/label.
- **Typography:** Self-hosted Inter (`@fontsource/inter` weights 400, 500, 600, 700, bundled locally — zero external font CDN requests) paired with a system monospace stack for YAML editors, diagnostics line numbers, and code snippets.
- **Radii & Borders:** Crisp 1 px borders (`var(--border)`), rounded card corners (`12px`–`16px`), rounded buttons/inputs (`8px`–`10px`), zero heavy drop shadows.

---

## 3. Page Architecture & Shared Chrome

All page types share the exact same header, footer, language toggle, theme toggle, and token system:

1. **Converter Home (`/`):**
   - Source platform selector -> directional arrow -> Target platform selector (12 valid MVP directions; same-platform selection prevented or swapped).
   - Dual input options: drag-and-drop / file upload AND direct YAML editor paste + Golden Sample loader.
   - Primary purple Convert button (`#633BFF`).
   - Output area: Readiness status banner, tabbed workspace (Converted YAML, Diagnostics, Migration Report / Diff), Copy & Download export actions.
   - Three concise trust statements below the card (Local in Browser, No Server Uploads, Deterministic & Security-Audited).
2. **Compatibility Matrix (`/compatibility/`):**
   - Interactive/filterable table reflecting [SUPPORT_MATRIX.md](SUPPORT_MATRIX.md) with explicit fidelity badges (`exact`, `equivalent_with_conditions`, `partial`, `unsupported`, `blocked`).
3. **Documentation (`/docs/`):**
   - Clean technical reference covering IR v1, security guardrails, CLI usage, and diagnostic codes.
4. **Direction Landing Pages (`/github-actions-to-gitlab/`, `/gitlab-to-github-actions/`, `/github-actions-to-woodpecker/`, etc.):**
   - Pre-selected source/target converter instance + honest direction-specific notes, example fixture, and known caveats (only for tested MVP directions; no doorway pages).
5. **Error Page (`/404.html`):**
   - Same header/footer chrome, clear error message in active language, direct link back to `/`.

---

## 4. Theme Persistence, Localization & Accessibility Rules

- **No theme flash (FOUC):** An inline theme initializer (or equivalent early script compliant with CSP) resolves saved `localStorage` preference or `prefers-color-scheme` before first paint and sets the theme attribute on `<html>`.
- **Localization (DE / EN):**
  - Default and toggleable between German (`de-CH`) and English (`en`).
  - German copy strictly uses **Swiss spelling (`ss`, never `\u00df`)** — e.g., `Grösse`, `heisst`, `gemäss`, `schliessen`, `aussen`.
  - Zero emojis in UI text, headings, badges, or documentation.
- **Accessibility (WCAG 2.2 AA):**
  - Semantic landmarks: single `<header>`, `<main>`, `<footer>`, and a single `<h1>` per page.
  - Proper `<html lang="de-CH">` or `<html lang="en">` kept in sync with the language toggle.
  - All icon-only controls (theme toggle, swap direction, copy, download) carry descriptive `aria-label` attributes.
  - Full keyboard navigation with visible `:focus-visible` outlines (`var(--accent)`).
  - Respects `prefers-reduced-motion: reduce`.
- **Responsive Design:**
  - Verified at `1440x900` (desktop) and `390x844` (mobile) in both Light and Dark themes.
  - Zero horizontal overflow (`document.documentElement.scrollWidth <= window.innerWidth`).
