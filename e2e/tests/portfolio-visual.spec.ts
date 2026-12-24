import { expect, chromium, test as base } from '@playwright/test';
// Dedicated process per case. This pinned LinuxKit host crashes at renderer fork.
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
        }),
      );
    } finally {
      await browser.close();
    }
  },
});
import { forceRepaint, isProd } from './support.ts';

// Capture: one forced full repaint (`forceRepaint`, shared with the workspace suite) just before
// each screenshot (D-087-5, D-092-1): the first raster after load anti-aliased rounded borders
// differently between launches.

// File-level condition so the host checks in beforeAll are skipped too on ordinary runs.
test.skip(
  isProd(process.env.E2E_BASE_URL) ||
    process.env.APP_ENV !== 'development' ||
    process.env.DESIGN_VISUAL !== '1',
  'Run in the pinned development visual environment',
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
// Feature 003 T033: 8 templates × en, vi × light, dark × 390, 1,440 = 64 references.
const TEMPLATES = {
  home: '',
  about: '/about',
  experience: '/experience',
  projects: '/projects',
  'case-study': '/projects/sample-platform',
  resume: '/resume',
  contact: '/contact',
  'not-found': '/nope',
};
for (const [name, path] of Object.entries(TEMPLATES))
  for (const lang of ['en', 'vi'])
    for (const mode of ['light', 'dark'] as const)
      for (const width of [390, 1440]) {
        const id = [name, lang, mode, width].join('-');
        test(id, async ({ page, context, baseURL }) => {
          await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
          await context.addCookies([{ url: baseURL ?? '', name: 'ds_appearance', value: mode }]);
          const response = await page.goto(`/${lang}${path}`, { waitUntil: 'networkidle' });
          expect(response?.status()).toBe(name === 'not-found' ? 404 : 200);
          await expect(page.locator('html')).toHaveAttribute('data-mode', mode);
          // Load lazy images before the full-page capture.
          await page.locator('img').evaluateAll((imgs: HTMLImageElement[]) => {
            for (const img of imgs) img.loading = 'eager';
          });
          await expect
            .poll(() =>
              page
                .locator('img')
                .evaluateAll((imgs: HTMLImageElement[]) =>
                  imgs.every((i) => i.complete && i.naturalWidth > 0),
                ),
            )
            .toBe(true);
          await page.evaluate(() => document.fonts.ready);
          await forceRepaint(page);
          await expect(page).toHaveScreenshot(id + '.png', { ...comparison, fullPage: true });
        });
      }
