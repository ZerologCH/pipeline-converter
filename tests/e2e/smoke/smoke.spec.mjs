#!/usr/bin/env node
/**
 * ZeroLog Pipeline Converter — Playwright E2E Smoke Suite (< 2 minutes)
 *
 * Usage:
 *   BASE_URL=http://127.0.0.1:4173 node smoke/smoke.spec.mjs
 *   BASE_URL=https://pipeline-converter.zerolog.ch node smoke/smoke.spec.mjs
 */

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { chromium } from 'playwright';

const BASE_URL = (process.env.BASE_URL || 'http://127.0.0.1:4173').replace(/\/+$/, '');
const BASE_ORIGIN = new URL(BASE_URL).origin;

// Match emojis cleanly (Extended_Pictographic excludes ASCII digits/punctuation)
const EMOJI_RE = /\p{Extended_Pictographic}/u;
const ESZETT_RE = /\u00df/;

function resolveChromiumLaunchOptions() {
  const env = { ...process.env };
  const chromeLibs = process.env.CHROME_LIB_DIR || '';
  const fontConf = process.env.CHROME_FONTCONFIG_FILE || '';

  if (chromeLibs && fs.existsSync(chromeLibs)) {
    const existing = env.LD_LIBRARY_PATH || '';
    if (!existing.includes(chromeLibs)) {
      env.LD_LIBRARY_PATH = existing ? `${chromeLibs}:${existing}` : chromeLibs;
    }
  }
  if (!env.FONTCONFIG_FILE && fontConf && fs.existsSync(fontConf)) {
    env.FONTCONFIG_FILE = fontConf;
  }

  let executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH || undefined;
  if (!executablePath) {
    const defaultExe = chromium.executablePath();
    if (!fs.existsSync(defaultExe)) {
      const cacheRoot = path.join(os.homedir(), '.cache', 'ms-playwright');
      if (fs.existsSync(cacheRoot)) {
        const dirs = fs
          .readdirSync(cacheRoot)
          .filter((d) => d.startsWith('chromium_headless_shell-'))
          .sort()
          .reverse();
        for (const d of dirs) {
          const candidate = path.join(
            cacheRoot,
            d,
            'chrome-headless-shell-linux64',
            'chrome-headless-shell'
          );
          if (fs.existsSync(candidate)) {
            executablePath = candidate;
            break;
          }
        }
      }
    }
  }

  return {
    headless: true,
    ...(executablePath ? { executablePath } : {}),
    env,
  };
}

const results = [];

async function runCheck(name, fn) {
  const t0 = Date.now();
  try {
    await fn();
    const ms = Date.now() - t0;
    results.push({ name, ok: true, ms });
    console.log(`  PASS  ${name} (${ms} ms)`);
  } catch (err) {
    const ms = Date.now() - t0;
    results.push({ name, ok: false, ms, error: err });
    console.error(`  FAIL  ${name} (${ms} ms)\n        ${err?.message || err}`);
  }
}

async function main() {
  const startedAt = Date.now();
  console.log(`=== ZeroLog Pipeline Converter — E2E Smoke Suite ===`);
  console.log(`Target BASE_URL: ${BASE_URL}\n`);

  // 1. Operational contract endpoints: /healthz and /status.json
  await runCheck('GET /healthz returns 200 ok', async () => {
    const res = await fetch(`${BASE_URL}/healthz`);
    assert.equal(res.status, 200, `Expected HTTP 200 from /healthz, got ${res.status}`);
    const body = (await res.text()).trim();
    assert.equal(body, 'ok', `Expected /healthz body 'ok', got '${body}'`);
  });

  await runCheck('GET /status.json matches static monitoring contract', async () => {
    const res = await fetch(`${BASE_URL}/status.json`);
    assert.equal(res.status, 200, `Expected HTTP 200 from /status.json, got ${res.status}`);
    const data = await res.json();
    assert.equal(data.status, 'ok', `Expected status==='ok', got '${data.status}'`);
    assert.equal(data.local_only, true, `Expected local_only===true, got '${data.local_only}'`);
    assert.ok(
      Array.isArray(data.platforms) && data.platforms.length >= 12,
      `Expected platforms.length >= 12, got ${JSON.stringify(data.platforms)}`
    );
    assert.ok(
      Array.isArray(data.directions) && data.directions.length >= 132,
      `Expected directions.length >= 132, got ${data.directions?.length}`
    );
  });

  const browser = await chromium.launch(resolveChromiumLaunchOptions());

  try {
    const context = await browser.newContext({
      viewport: { width: 1440, height: 900 },
      acceptDownloads: true,
    });
    const page = await context.newPage();

    const consoleErrors = [];
    const pageErrors = [];
    const failedSameOrigin = [];

    page.on('console', (msg) => {
      if (msg.type() === 'error') {
        consoleErrors.push(msg.text());
      }
    });
    page.on('pageerror', (err) => {
      pageErrors.push(err.message);
    });
    page.on('response', (res) => {
      const url = res.url();
      if (url.startsWith(BASE_ORIGIN) && res.status() >= 400) {
        failedSameOrigin.push(`${res.status()} ${url}`);
      }
    });
    page.on('requestfailed', (req) => {
      const url = req.url();
      if (url.startsWith(BASE_ORIGIN)) {
        failedSameOrigin.push(`FAILED ${url}: ${req.failure()?.errorText}`);
      }
    });

    // 2. Load / at 1440x900 with zero errors
    await runCheck('Home / loads at 1440x900 with zero console/page/network errors', async () => {
      const resp = await page.goto(`${BASE_URL}/`, { waitUntil: 'networkidle', timeout: 30_000 });
      assert.ok(resp && resp.status() === 200, `Expected 200 on /, got ${resp?.status()}`);
      await page.waitForSelector('[data-testid="convert-btn"]', { timeout: 15_000 });
      assert.deepEqual(consoleErrors, [], `Console errors: ${consoleErrors.join('; ')}`);
      assert.deepEqual(pageErrors, [], `Page errors: ${pageErrors.join('; ')}`);
      assert.deepEqual(
        failedSameOrigin,
        [],
        `Failed same-origin requests: ${failedSameOrigin.join('; ')}`
      );
    });

    // 2b. Official self-hosted ZeroLog crystal ZL logo & favicons on /
    await runCheck('Official self-hosted ZeroLog crystal ZL logo & favicons loaded (zero icon.svg)', async () => {
      const brand = await page.evaluate(() => {
        const headerImg = document.querySelector('header a[href="/"] img');
        const footerImg = document.querySelector('footer img');
        const iconLinks = [...document.querySelectorAll('head link[rel*="icon"]')].map((el) => ({
          rel: el.getAttribute('rel') || '',
          href: el.getAttribute('href') || '',
        }));
        const html = document.documentElement.outerHTML;
        return {
          headerSrc: headerImg?.getAttribute('src') || '',
          headerW: headerImg?.getAttribute('width') || '',
          headerH: headerImg?.getAttribute('height') || '',
          headerComplete: Boolean(headerImg?.complete),
          headerNaturalWidth: headerImg?.naturalWidth || 0,
          footerSrc: footerImg?.getAttribute('src') || '',
          footerW: footerImg?.getAttribute('width') || '',
          footerH: footerImg?.getAttribute('height') || '',
          iconLinks,
          hasForbiddenIconSvg: html.includes('icon.svg'),
        };
      });

      assert.equal(brand.headerSrc, '/assets/zerolog-klein.webp', `Unexpected header logo src: ${brand.headerSrc}`);
      assert.equal(brand.headerW, '32');
      assert.equal(brand.headerH, '32');
      assert.ok(brand.headerComplete && brand.headerNaturalWidth > 0, 'Header logo image failed to load');
      assert.equal(brand.footerSrc, '/assets/zerolog-klein.webp', `Unexpected footer logo src: ${brand.footerSrc}`);
      assert.equal(brand.footerW, '24');
      assert.equal(brand.footerH, '24');
      assert.equal(brand.hasForbiddenIconSvg, false, 'Forbidden custom icon.svg reference found in DOM');
      assert.ok(
        brand.iconLinks.some((l) => l.href === '/assets/favicon.ico'),
        'Missing official /assets/favicon.ico link'
      );
      assert.ok(
        brand.iconLinks.some((l) => l.rel === 'apple-touch-icon' && l.href === '/assets/apple-touch-icon.png'),
        'Missing official /assets/apple-touch-icon.png link'
      );
    });

    // 3. Theme toggle Light/Dark persists across reload without flash
    await runCheck('Light/Dark theme toggle works and persists across reload without flash', async () => {
      const initialDark = await page.evaluate(() =>
        document.documentElement.classList.contains('dark')
      );
      await page.getByTestId('theme-toggle').click();
      const toggledDark = await page.evaluate(() =>
        document.documentElement.classList.contains('dark')
      );
      assert.notEqual(
        toggledDark,
        initialDark,
        'Clicking theme toggle did not flip html.dark class'
      );

      // Verify localStorage saved the toggled theme
      const storedTheme = await page.evaluate(() => localStorage.getItem('zl-pipeline-theme'));
      assert.equal(storedTheme, toggledDark ? 'dark' : 'light');

      // Reload and verify theme is applied immediately before/at DOMContentLoaded (no flash)
      await page.reload({ waitUntil: 'domcontentloaded' });
      const earlyDark = await page.evaluate(() =>
        document.documentElement.classList.contains('dark')
      );
      assert.equal(
        earlyDark,
        toggledDark,
        'Theme flashed or did not persist immediately at DOMContentLoaded after reload'
      );
      await page.waitForLoadState('networkidle');
      const finalDark = await page.evaluate(() =>
        document.documentElement.classList.contains('dark')
      );
      assert.equal(finalDark, toggledDark, 'Theme did not persist after full reload');

      // Toggle back to Light mode cleanly for deterministic state
      if (finalDark) {
        await page.getByTestId('theme-toggle').click();
      }
    });

    // 4. DE/EN language toggle + Swiss German spelling + zero emojis
    await runCheck('DE/EN language toggle works; DE has zero eszett and zero emojis', async () => {
      const initialLang = await page.evaluate(() => document.documentElement.lang);
      // Switch to German if currently English
      if (!initialLang.toLowerCase().startsWith('de')) {
        await page.getByTestId('lang-toggle').click();
      }
      await page.waitForFunction(() => document.documentElement.lang.toLowerCase().startsWith('de'));

      const deLang = await page.evaluate(() => document.documentElement.lang);
      assert.ok(
        deLang === 'de-CH' || deLang === 'de',
        `Expected German lang attribute, got '${deLang}'`
      );

      const deText = await page.evaluate(() => document.body.innerText || '');
      assert.ok(deText.length > 100, 'German page body text unexpectedly short');
      assert.ok(!ESZETT_RE.test(deText), 'German UI text contains forbidden sharp-s character');
      assert.ok(!EMOJI_RE.test(deText), 'German UI text contains forbidden emoji');

      // Switch to English and verify change
      await page.getByTestId('lang-toggle').click();
      await page.waitForFunction(() => document.documentElement.lang.toLowerCase().startsWith('en'));
      const enText = await page.evaluate(() => document.body.innerText || '');
      assert.notEqual(enText, deText, 'Switching DE -> EN did not change visible UI text');
      assert.ok(!EMOJI_RE.test(enText), 'English UI text contains forbidden emoji');
    });

    // 5. Full conversion (GitHub Actions -> GitLab CI using Golden Sample)
    await runCheck('Full conversion (GitHub Actions -> GitLab CI) produces YAML, readiness, diagnostics & download', async () => {
      await page.getByTestId('source-platform').selectOption('github-actions');
      await page.getByTestId('target-platform').selectOption('gitlab-ci');
      await page.getByTestId('load-sample-btn').click();

      const inputVal = await page.getByTestId('pipeline-input').inputValue();
      assert.ok(inputVal.trim().length > 50, 'Golden Sample did not populate pipeline input');

      await page.getByTestId('convert-btn').click();
      await page.waitForSelector('[data-testid="result-card"]', { timeout: 20_000 });

      const readinessBanner = page.getByTestId('readiness-banner');
      assert.ok(await readinessBanner.isVisible(), 'Readiness banner is not visible');
      const readinessVal = await readinessBanner.getAttribute('data-readiness');
      assert.ok(
        ['ready', 'review_required', 'blocked'].includes(readinessVal || ''),
        `Unexpected data-readiness value: '${readinessVal}'`
      );

      const outputYaml = (await page.getByTestId('output-yaml').textContent()) || '';
      assert.ok(outputYaml.trim().length > 50, 'Converted YAML output is empty');

      // Trigger YAML download action
      const downloadPromise = page.waitForEvent('download', { timeout: 10_000 });
      await page.getByTestId('download-yaml-btn').click();
      const download = await downloadPromise;
      const suggested = download.suggestedFilename();
      assert.ok(
        suggested.includes('gitlab-ci') || suggested.endsWith('.yml') || suggested.endsWith('.yaml'),
        `Unexpected download filename: '${suggested}'`
      );

      // Switch to Diagnostics tab and verify it renders
      await page.getByTestId('tab-diagnostics').click();
      const panelText = await page.locator('[role="tabpanel"]').innerText();
      assert.ok(panelText.trim().length > 10, 'Diagnostics tab panel rendered empty');

      // Re-verify zero runtime errors after conversion
      assert.deepEqual(consoleErrors, [], `Console errors after conversion: ${consoleErrors.join('; ')}`);
      assert.deepEqual(pageErrors, [], `Page errors after conversion: ${pageErrors.join('; ')}`);
    });

    await context.close();
  } finally {
    await browser.close();
  }

  const totalMs = Date.now() - startedAt;
  const failed = results.filter((r) => !r.ok);
  console.log(`\n=== Smoke Summary: ${results.length - failed.length}/${results.length} passed in ${(totalMs / 1000).toFixed(2)}s ===`);
  assert.ok(totalMs < 120_000, `Smoke suite exceeded 2-minute budget (${totalMs} ms)`);

  if (failed.length > 0) {
    process.exit(1);
  }
}

main().catch((err) => {
  console.error('Fatal smoke suite error:', err);
  process.exit(1);
});
