import { test, expect } from '@playwright/test';
import { isProd } from './support.ts';

test.skip(
  ({ baseURL }) => isProd(baseURL) || process.env.APP_ENV === 'test',
  'Positive journeys require APP_ENV=development',
);

test('locales render before script and follow explicit choices', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, locale: 'vi-VN', javaScriptEnabled: false });
  const page = await context.newPage();
  for (const [path, lang] of [
    ['/dev/design-system', 'en'],
    ['/vi/dev/design-system', 'vi'],
  ] as const) {
    const response = await page.goto(path);
    expect(response?.status()).toBe(200);
    await expect(page).toHaveURL(new RegExp('/' + lang + '/dev/design-system$'));
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    await expect(page).toHaveTitle(lang === 'en' ? /Design system/ : /Hệ thống thiết kế/);
    await expect(page.locator('meta[name=robots]').first()).toHaveAttribute('content', /noindex/);
    for (const l of ['en', 'vi'])
      await expect(page.locator('link[hreflang=' + l + ']')).toHaveAttribute(
        'href',
        new RegExp('/' + l + '/dev/design-system$'),
      );
  }
  await context.close();
});
test('choice persists without overriding direct routes or losing location', async ({
  page,
  context,
}) => {
  const suffix = '?x=1&x=%2F%20#color';
  await page.goto('/en/dev/design-system' + suffix);
  await page.getByRole('link', { name: 'Tiếng Việt' }).first().click();
  await expect(page).toHaveURL(
    (url) => url.pathname === '/vi/dev/design-system' && url.search + url.hash === suffix,
  );
  await expect(page.locator('#color')).toBeFocused();
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  await page.goBack();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await page.goto('/dev/design-system');
  await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  await page.goto('/en/dev/design-system');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  expect((await context.cookies()).find((c) => c.name === 'ds_language')?.value).toBe('vi');
});
test('language links survive unavailable storage', async ({ page }) => {
  await page.addInitScript(() =>
    Object.defineProperty(document, 'cookie', {
      set() {
        throw Error('blocked');
      },
      get() {
        return '';
      },
    }),
  );
  await page.goto('/en/dev/design-system');
  await page.getByRole('link', { name: 'Tiếng Việt' }).first().click();
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  await page.goto('/dev/design-system');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
});

for (const os of ['light', 'dark'] as const) {
  test('first paint, hydration and live choices on ' + os, async ({ page, context, baseURL }) => {
    const colors = { light: 'rgb(250, 248, 242)', dark: 'rgb(24, 28, 25)' };
    const other = os === 'dark' ? 'light' : 'dark';
    await page.emulateMedia({ colorScheme: os });
    const violations: string[] = [];
    page.on('console', (msg) => {
      if (/hydration|content.security.policy|refused to/i.test(msg.text()))
        violations.push(msg.text());
    });
    for (const mode of ['system', 'light', 'dark'] as const) {
      await context.addCookies([{ url: baseURL ?? '', name: 'ds_appearance', value: mode }]);
      let release = () => {};
      const hold = new Promise<void>((resolve) => {
        release = resolve;
      });
      await page.route('**/*.js*', async (route) => {
        await hold;
        await route.continue();
      });
      await page.goto('/en/dev/design-system', { waitUntil: 'commit' });
      const root = page.locator('html');
      const initial = colors[mode === 'system' ? os : mode];
      try {
        await expect(root).toHaveAttribute('data-mode', mode);
        await expect(root).toHaveCSS('background-color', initial);
        await page.evaluate(() => {
          const frames: string[] = [];
          const read = () => {
            frames.push(getComputedStyle(document.documentElement).backgroundColor);
            if (frames.length < 180) requestAnimationFrame(read);
          };
          Object.assign(window, { frames002: frames });
          read();
        });
      } finally {
        release();
      }
      await page.waitForLoadState('networkidle');
      await page.unroute('**/*.js*');
      await expect(page.getByRole('radio', { name: new RegExp('^' + mode, 'i') })).toBeChecked();
      expect(
        await page.evaluate(() => Array.from(new Set(Reflect.get(window, 'frames002')))),
      ).toEqual([initial]);
      await page.emulateMedia({ colorScheme: other });
      await expect(root).toHaveCSS('background-color', colors[mode === 'system' ? other : mode]);
      await page.emulateMedia({ colorScheme: os });
      await expect(root).toHaveCSS('background-color', initial);
    }
    await page.getByRole('radio', { name: /Light/ }).check();
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'light');
    await page.getByRole('link', { name: 'Tiếng Việt' }).click();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'light');
    await page.getByRole('radio', { name: /Hệ thống/ }).check();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'system');
    expect(violations).toEqual([]);
  });
}
test('storage failure leaves appearance usable on the page', async ({ page }) => {
  await page.addInitScript(() =>
    Object.defineProperty(document, 'cookie', {
      set() {
        throw Error('blocked');
      },
    }),
  );
  await page.goto('/en/dev/design-system');
  await page.getByRole('radio', { name: 'Dark', exact: true }).check();
  await expect(page.locator('html')).toHaveAttribute('data-mode', 'dark');
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-mode', 'system');
});

test('primitives have usable states, actions and cues', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/en/dev/design-system#components');
  await expect(page.locator('.number')).toHaveText(['01', '02', '03']);
  const group = page.locator('[aria-labelledby="components"]');
  const action = group.getByRole('button', { name: 'Show example' });
  await expect(action).toBeVisible();
  await action.focus();
  await expect(action).toHaveCSS('outline-style', 'solid');
  await expect(action).toHaveCSS('transition-duration', '0s');
  expect((await action.boundingBox())?.height).toBeGreaterThanOrEqual(44);
  await page.keyboard.press('Enter');
  await expect(group.getByRole('status')).toContainText('Example shown');
  await group.getByRole('button', { name: 'Reset' }).click();
  await expect(group.getByRole('status')).toBeEmpty();
  await expect(group.getByRole('button', { name: 'Unavailable' })).toBeDisabled();
  for (const label of ['Error', 'Warning', 'Success'])
    await expect(group.getByText(label, { exact: true })).toBeVisible();
  await expect(page.getByRole('main')).toHaveCount(1);
});

test('skip, section, return, menu focus and resize', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/en/dev/design-system');
  const nav = page.getByRole('navigation', { name: 'Sections' });
  await page.keyboard.press('Tab');
  await expect(page.getByRole('link', { name: 'Skip to content' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('main')).toBeFocused();
  await nav.getByText('Components').click();
  await expect(page.locator('#components')).toBeFocused();
  await expect(nav.getByText('Components')).toHaveAttribute('aria-current', 'location');
  await page.getByRole('link', { name: 'Back to top' }).click();
  await expect(page.locator('#top')).toBeFocused();
  await page.setViewportSize({ width: 320, height: 760 });
  const menu = page.getByRole('button', { name: /menu/i });
  await menu.focus();
  await page.keyboard.press('Space');
  await expect(menu).toHaveAttribute('aria-expanded', 'true');
  await page.keyboard.press('Tab');
  await expect(nav.getByText('Typography')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(menu).toBeFocused();
  await expect(nav).toBeHidden();
  await menu.click();
  await nav.getByText('Color').click();
  await expect(nav).toBeHidden();
  await expect(page.locator('#color')).toBeFocused();
  await menu.click();
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(nav).toBeVisible();
  await expect(menu).toBeHidden();
  await expect(nav.getByText('Typography')).toBeFocused();
  await page.goto('/vi/dev/design-system#missing');
  await expect(page.getByRole('navigation', { name: 'Các mục' })).toBeVisible();
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
});
