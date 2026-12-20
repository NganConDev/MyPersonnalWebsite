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
