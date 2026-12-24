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
for (const lang of ['en', 'vi'])
  for (const mode of ['light', 'dark', 'system'] as const)
    for (const os of ['light', 'dark'] as const)
      for (const width of [390, 1440]) {
        const id = [lang, mode, os, width].join('-');
        test(id, async ({ page, context, baseURL }) => {
          await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
          await page.emulateMedia({ colorScheme: os });
          await context.addCookies([{ url: baseURL ?? '', name: 'ds_appearance', value: mode }]);
          const response = await page.goto('/' + lang + '/dev/design-system', {
            waitUntil: 'networkidle',
          });
          expect(response?.status()).toBe(200);
          await expect(page.locator('html')).toHaveAttribute('data-mode', mode);
          await expect(page.locator('html')).toHaveCSS(
            'background-color',
            (mode === 'system' ? os : mode) === 'dark' ? 'rgb(15, 23, 42)' : 'rgb(247, 250, 252)',
          );
          await page.evaluate(() => document.fonts.ready);
          await expect(page.locator('.palette code').first()).toHaveText(/^#[A-F0-9]{6}$/);
          await forceRepaint(page);
          await expect(page).toHaveScreenshot(id + '.png', { ...comparison, fullPage: true });
        });
      }
test('narrow, keyboard and open menu', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/vi/dev/design-system', { waitUntil: 'networkidle' });
  await page.evaluate(() => document.fonts.ready);
  await forceRepaint(page);
  await expect(page).toHaveScreenshot('stress-320.png', comparison);
  await page.keyboard.press('Tab');
  await expect(page.locator('.skip')).toBeFocused();
  await forceRepaint(page);
  await expect(page).toHaveScreenshot('skip-focus.png', comparison);
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(page.getByRole('navigation')).toBeVisible();
  await forceRepaint(page);
  await expect(page).toHaveScreenshot('menu-open.png', comparison);
});
