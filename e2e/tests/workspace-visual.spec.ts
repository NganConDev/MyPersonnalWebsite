import { readFileSync } from 'node:fs';

import { expect, chromium, test as base } from '@playwright/test';

import {
  clearEvents,
  enroll,
  freshCode,
  freshOwner,
  pinTimes,
  resetThrottles,
  signInPassword,
} from './owner-support.ts';
import { isProd } from './support.ts';

// Feature 004 T087: visual references for every workspace page, in the Feature 002 screenshot
// profile (see design-system-visual.spec.ts-snapshots/README.md and this file's README).
// Two passes: `WORKSPACE_VISUAL_SETUP=1` on the host makes the e2e owner, a full session and pins
// its timestamps, saving the browser state; `WORKSPACE_VISUAL=1` in the pinned container only
// reads pages with that state.
// Capture: one forced full repaint just before each screenshot (D-087-5). The first raster after
// load anti-aliased rounded card borders differently between launches (1-3 levels); a repaint gave
// one render in 20 launches.
// Timing: start the container pass within 1 hour of the setup pass. The saved session ends after
// 1 hour idle (each pass renews it), and then every signed-in page redirects to sign-in. The
// pinned dates read "3 days ago" for 12 hours after setup.
const SCREENSHOT_CSS = readFileSync(new URL('./workspace-visual.css', import.meta.url), 'utf8');
const STATE = process.env.WORKSPACE_VISUAL_STATE ?? 'test-results/workspace-visual-state.json';
const setup = process.env.WORKSPACE_VISUAL_SETUP === '1';
const visual = process.env.WORKSPACE_VISUAL === '1';

const test = base.extend({
  context: async ({ baseURL }, use) => {
    const browser = await chromium.launch({
      args: ['--disable-dev-shm-usage', '--no-zygote', '--single-process'],
    });
    try {
      expect(browser.version()).toBe('161.0.8219.4');
      await use(
        await browser.newContext({
          baseURL,
          deviceScaleFactor: 1,
          locale: 'en-US',
          timezoneId: 'UTC',
          reducedMotion: 'reduce',
          storageState: STATE,
        }),
      );
    } finally {
      await browser.close();
    }
  },
});

base.describe('setup', () => {
  base.skip(!setup || isProd(process.env.E2E_BASE_URL), 'host setup pass only');
  base('owner, session and pinned times', async ({ page }) => {
    base.setTimeout(120_000);
    freshOwner();
    resetThrottles();
    // Only this setup's events, so pinning keeps their spacing (seconds) and order.
    clearEvents();
    await page.goto('/workspace/sign-in');
    await signInPassword(page);
    const key = await enroll(page);
    // A second, full sign-in, so Sessions shows another device besides this one.
    await page.context().clearCookies();
    await page.goto('/workspace/sign-in');
    await signInPassword(page);
    await page.getByLabel('Code').fill(await freshCode(key));
    await page.getByRole('button', { name: 'Verify' }).click();
    await expect(page).toHaveURL(/\/workspace$/);
    pinTimes();
    await page.context().storageState({ path: STATE });
  });
});

test.describe('references', () => {
  test.skip(
    !visual || isProd(process.env.E2E_BASE_URL) || process.env.APP_ENV !== 'development',
    'Run in the pinned development visual environment after the setup pass',
  );
  const comparison = {
    animations: 'disabled',
    caret: 'hide',
    maxDiffPixels: 0,
    threshold: 0,
  } as const;
  test.beforeAll(async () => {
    expect(process.platform).toBe('linux');
    expect(process.arch).toBe('x64');
    expect(process.env.PW_CHANNEL).toBeUndefined();
    expect(chromium.executablePath()).toContain('1260');
  });
  // Rendered sizes come from the CSS (rem-based: the root is 16 px at 390 and 17 px at 1440).
  const MARK = {
    card: {
      selector: 'img.ws-mark',
      natural: [79, 32],
      files: /\/brand\/mark-32\.png$/,
      box: { 390: [79, 32], 1440: [83.9375, 34] } as Record<number, [number, number]>,
    },
    shell: {
      selector: '.ws-brand img',
      natural: [59, 24],
      files: /\/brand\/mark-24\.png$/,
      box: { 390: [54.078125, 22], 1440: [62.6875, 25.5] } as Record<number, [number, number]>,
    },
  };
  const PAGES = {
    'sign-in': '/workspace/sign-in',
    'sign-in-failed': '/workspace/sign-in?m=failed',
    overview: '/workspace',
    account: '/workspace/settings/account',
    sessions: '/workspace/settings/sessions',
    security: '/workspace/settings/security',
    'not-found': '/workspace/no-such-page',
  };
  for (const [name, path] of Object.entries(PAGES))
    for (const lang of ['en', 'vi'])
      for (const mode of ['light', 'dark'] as const)
        for (const width of [390, 1440]) {
          const id = [name, lang, mode, width].join('-');
          test(id, async ({ page, context, baseURL }) => {
            await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
            const url = `${baseURL}/workspace`;
            await context.addCookies([
              { url, name: 'ws_language', value: lang },
              { url, name: 'ds_appearance', value: mode },
            ]);
            // Sign-in pages are for visitors: the stored session would send them onwards.
            if (name.startsWith('sign-in')) await context.clearCookies({ name: /session/ });
            const response = await page.goto(path, { waitUntil: 'networkidle' });
            expect(response?.status()).toBe(name === 'not-found' ? 404 : 200);
            expect(new URL(page.url()).pathname).toBe(path.split('?')[0]);
            // The screenshot-only style goes in here, before the waits, as a constructed sheet
            // (CSSOM). `stylePath` injects an inline <style>, which the page's CSP refuses (silently),
            // and the attempt at capture time made the brand image repaint differently.
            await page.evaluate((css) => {
              const sheet = new CSSStyleSheet();
              sheet.replaceSync(css);
              document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
            }, SCREENSHOT_CSS);
            await expect(page.locator('html')).toHaveAttribute('data-mode', mode);
            await expect(page.locator('html')).toHaveAttribute('lang', lang);
            // The brand image must be decoded before the capture.
            await expect
              .poll(() =>
                page
                  .locator('img')
                  .evaluateAll((imgs: HTMLImageElement[]) =>
                    imgs.every((i) => i.complete && i.naturalWidth > 0),
                  ),
              )
              .toBe(true);
            await page
              .locator('img')
              .evaluateAll((imgs: HTMLImageElement[]) => Promise.all(imgs.map((i) => i.decode())));
            await page.evaluate(() => document.fonts.ready);
            // Session and health times move with every request: each is masked inside a box of
            // fixed width (screenshot-only style), so the digits never change the layout. Event
            // and account dates are pinned by setup.
            // The brand mark must be the 1x file at its native size in every launch (D-087-4: a
            // preload without a 1x candidate made ~10% of launches show the 2x file downscaled).
            const mark = name.startsWith('sign-in') ? MARK.card : MARK.shell;
            const shown = await page
              .locator(mark.selector)
              .evaluateAll((imgs: HTMLImageElement[]) =>
                imgs
                  .filter((i) => i.checkVisibility())
                  .map((i) => {
                    const r = i.getBoundingClientRect();
                    return {
                      complete: i.complete,
                      natural: [i.naturalWidth, i.naturalHeight],
                      src: i.currentSrc,
                      box: [r.width, r.height],
                    };
                  }),
              );
            expect(shown).toHaveLength(1);
            const [m] = shown;
            expect(m!.complete).toBe(true);
            expect(m!.natural).toEqual(mark.natural);
            expect(m!.src).toMatch(mark.files);
            expect(m!.box[0]).toBeCloseTo(mark.box[width]![0], 0);
            expect(m!.box[1]).toBeCloseTo(mark.box[width]![1], 0);
            // D-087-5: a no-op layout toggle, then two frames, so the capture is a full repaint.
            await page.evaluate(async () => {
              const sheet = new CSSStyleSheet();
              sheet.replaceSync('html { padding-bottom: 1px; }');
              document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
              document.documentElement.getBoundingClientRect();
              document.adoptedStyleSheets = document.adoptedStyleSheets.filter((x) => x !== sheet);
              document.documentElement.getBoundingClientRect();
              await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
            });
            await expect(page).toHaveScreenshot(id + '.png', {
              ...comparison,
              fullPage: true,
              mask: [page.locator('time.ws-time')],
            });
          });
        }
});
