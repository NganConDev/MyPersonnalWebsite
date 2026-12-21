import { test, expect } from '@playwright/test';
import { isProd } from './support.ts';
const paths = ['/dev/design-system', '/en/dev/design-system', '/vi/dev/design-system'];
test('preview eligibility and prefetch gates', async ({ request, baseURL }) => {
  const dev = !isProd(baseURL) && (process.env.APP_ENV ?? 'development') === 'development';
  for (const path of paths) {
    for (const headers of [
      {},
      { purpose: 'prefetch' },
      { 'next-router-prefetch': '1' },
      { RSC: '1' },
      { RSC: '1', 'next-router-prefetch': '1' },
    ] as Record<string, string>[]) {
      let response = await request.get(path + '?q=1&q=2', { headers, maxRedirects: 0 });
      const expected = dev ? (path === paths[0] ? 307 : 200) : 404;
      // Next normalizes the RSC cache key before rendering. Never follow a denial.
      if (expected === 200 && headers.RSC && response.status() === 307) {
        const location = new URL(response.headers().location ?? '', baseURL);
        expect(location.origin).toBe(baseURL);
        expect(location.pathname).toBe(path);
        expect(location.searchParams.getAll('q')).toEqual(['1', '2']);
        expect(location.searchParams.has('_rsc')).toBe(true);
        response = await request.get(location.href, { headers, maxRedirects: 0 });
      }
      expect(response.status(), path + JSON.stringify(headers)).toBe(expected);
      if (expected === 307)
        expect(response.headers().location).toMatch(/\/en\/dev\/design-system\?q=1&q=2$/);
      if (!dev) {
        expect(response.headers().location).toBeUndefined();
        expect(await response.text()).not.toMatch(
          /Reading in two languages|Đọc bằng hai ngôn ngữ|Hệ thống thiết kế/,
        );
      }
    }
    const head = await request.head(path, { maxRedirects: 0 });
    expect(head.status()).toBe(dev ? (path === paths[0] ? 307 : 200) : 404);
  }
  expect((await request.get('/fr/dev/design-system')).status()).toBe(404);
  expect((await request.get('/')).status()).toBe(isProd(baseURL) ? 404 : 200);
});
test('client-initiated navigation follows the same access rule', async ({ page, baseURL }) => {
  test.skip(
    isProd(baseURL) && !process.env.DS_TRUSTED_BROWSER,
    'Run with the isolated HTTPS profile',
  );
  const dev = !isProd(baseURL) && (process.env.APP_ENV ?? 'development') === 'development';
  await page.goto('/');
  await page.evaluate(() => {
    const a = document.createElement('a');
    a.href = '/vi/dev/design-system';
    a.textContent = 'Visit specimen';
    document.body.append(a);
  });
  const [response] = await Promise.all([
    // Chromium can replace an empty 404 document with a browser error page.
    page.waitForResponse(
      (r) => r.request().isNavigationRequest() && r.url().endsWith('/vi/dev/design-system'),
    ),
    page.getByText('Visit specimen').click(),
  ]);
  expect(response?.status()).toBe(dev ? 200 : 404);
  if (dev) await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  else {
    expect(response.headers()['location']).toBeUndefined();
    await expect(page.getByText('Hệ thống thiết kế')).toHaveCount(0);
  }
});
