import { test, expect } from '@playwright/test';
import { isProd, openDropdown } from './support.ts';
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
  expect((await request.get('/status')).status()).toBe(isProd(baseURL) ? 404 : 200);
  expect((await request.get('/', { maxRedirects: 0 })).status()).toBe(307);
});
test('client-initiated navigation follows the same access rule', async ({ page, baseURL }) => {
  test.skip(
    isProd(baseURL) && !process.env.DS_TRUSTED_BROWSER,
    'Run with the isolated HTTPS profile',
  );
  const dev = !isProd(baseURL) && (process.env.APP_ENV ?? 'development') === 'development';
  await page.goto('/status');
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
  // History must land on the same outcome in both directions.
  await page.goBack();
  await expect(page).toHaveURL(/\/status$/);
  const [again] = await Promise.all([
    page.waitForResponse(
      (r) => r.request().isNavigationRequest() && r.url().endsWith('/vi/dev/design-system'),
    ),
    // Chromium rejects history navigation that lands on an empty 404 document.
    page.goForward().catch(() => null),
  ]);
  expect(again.status()).toBe(dev ? 200 : 404);
  if (!dev) await expect(page.getByText('Hệ thống thiết kế')).toHaveCount(0);
});

test('discovery files never reveal the preview', async ({ request }) => {
  for (const file of [
    '/robots.txt',
    '/sitemap.xml',
    '/manifest.webmanifest',
    '/.well-known/security.txt',
  ]) {
    const response = await request.get(file, { maxRedirects: 0 });
    expect([200, 404], file).toContain(response.status());
    expect(await response.text(), file).not.toMatch(
      /dev\/design-system|Hệ thống thiết kế|Design system/,
    );
  }
});

const isDev = (baseURL: string | undefined) =>
  !isProd(baseURL) && (process.env.APP_ENV ?? 'development') === 'development';
const policyHeaders = [
  'content-security-policy',
  'x-frame-options',
  'x-content-type-options',
  'referrer-policy',
  'permissions-policy',
];
const policy = (headers: Record<string, string>) =>
  Object.fromEntries(
    policyHeaders.map((h) => [h, (headers[h] ?? '').replace(/'nonce-[^']+'/g, "'nonce'")]),
  );
const nonce = (headers: Record<string, string>) =>
  headers['content-security-policy']?.match(/'nonce-([^']+)'/)?.[1];

test('preview keeps the root security policy and is never cached', async ({ request }) => {
  const root = (await request.get('/status', { maxRedirects: 0 })).headers();
  expect(policy(root)['content-security-policy']).toContain("'nonce'");
  for (const path of paths.slice(1)) {
    const response = await request.get(path, { maxRedirects: 0 });
    const headers = response.headers();
    expect(policy(headers), path).toEqual(policy(root));
    expect(nonce(headers)).not.toBe(nonce(root));
    expect(headers['set-cookie']).toBeUndefined();
    expect(headers['cache-control'] ?? '').not.toMatch(/public|s-maxage/);
    if (response.status() === 200) expect(headers['cache-control']).toMatch(/private.*no-store/);
  }
  // Controlled probe: a weakened policy or a missing header must register as a delta.
  const weakened = { ...root };
  weakened['content-security-policy'] = root['content-security-policy'].replace(
    "script-src 'self'",
    "script-src 'self' 'unsafe-inline'",
  );
  expect(policy(weakened)).not.toEqual(policy(root));
  const { ['x-frame-options']: _dropped, ...missing } = root;
  expect(policy(missing)).not.toEqual(policy(root));
});

test('preference cookies are validated, scoped and renewed', async ({ page, context, baseURL }) => {
  test.skip(!isDev(baseURL), 'Preferences are only reachable on the development preview');
  const origin = baseURL ?? '';
  await context.addCookies([{ url: origin, name: 'ds_appearance', value: 'evil' }]);
  await page.goto('/en/dev/design-system');
  await expect(page.locator('html')).toHaveAttribute('data-mode', 'system');
  const read = async (name: string) =>
    (await context.cookies()).find((c) => c.name === name && c.value !== 'evil');
  const year = 365 * 24 * 3600;
  const header = page.locator('header');
  await openDropdown(header, 'appearance');
  await header.getByRole('radio', { name: 'Dark', exact: true }).check();
  await expect.poll(async () => (await read('ds_appearance'))?.value).toBe('dark');
  const first = (await read('ds_appearance'))!;
  expect(first).toMatchObject({ path: '/', sameSite: 'Lax', secure: false, httpOnly: false });
  expect(first.expires - Date.now() / 1000).toBeGreaterThan(year - 60);
  expect(first.expires - Date.now() / 1000).toBeLessThanOrEqual(year + 1);
  await page.waitForTimeout(1100);
  await openDropdown(header, 'appearance');
  await header.getByRole('radio', { name: 'Light', exact: true }).check();
  await expect.poll(async () => (await read('ds_appearance'))?.value).toBe('light');
  expect((await read('ds_appearance'))!.expires).toBeGreaterThan(first.expires);

  await openDropdown(header, 'language');
  await header.getByRole('link', { name: 'Tiếng Việt' }).click();
  await expect(page).toHaveURL(/\/vi\/dev\/design-system/);
  const language = (await read('ds_language'))!;
  expect(language).toMatchObject({ value: 'vi', path: '/dev/design-system', sameSite: 'Lax' });
  // Scope: the language choice never travels with the foundation or API requests.
  expect((await context.cookies(origin + '/')).map((c) => c.name)).not.toContain('ds_language');
  expect((await context.cookies(origin + '/api/v1/health')).map((c) => c.name)).not.toContain(
    'ds_language',
  );
  const names = (await context.cookies()).map((c) => c.name).filter((n) => n.startsWith('ds_'));
  expect(new Set(names)).toEqual(new Set(['ds_appearance', 'ds_language']));
});

test('an incorrect environment cannot silently pass', async ({ request, baseURL }) => {
  // The suite's expectation must match what the server actually serves.
  const served = (await request.get(paths[1], { maxRedirects: 0 })).status();
  expect(served, 'APP_ENV for the tests does not match the running stack').toBe(
    isDev(baseURL) ? 200 : 404,
  );
});
