import { expect, test, type APIRequestContext } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 route contract (specs/003-public-portfolio/contracts/routes.md), FR-014, FR-018.
const root = (request: APIRequestContext, cookie?: string) =>
  request.get('/', { maxRedirects: 0, headers: cookie ? { cookie } : {} });
// Page-only fixture text: the home positioning line never appears in the layout.
const HOME_ONLY = 'Sample content for development and tests';
const target = (location: string | undefined) => new URL(location ?? '', 'http://x').pathname;

test('the root redirects by saved language, privately and never cached', async ({ request }) => {
  for (const [cookie, path] of [
    [undefined, '/en'],
    ['site_language=vi', '/vi'],
    ['site_language=en', '/en'],
    ['site_language=fr', '/en'],
    ['site_language=vi; site_language=en', '/en'],
    ['ds_language=vi', '/en'],
  ] as const) {
    const response = await root(request, cookie);
    expect(response.status(), String(cookie)).toBe(307);
    expect(target(response.headers()['location']), String(cookie)).toBe(path);
    expect(response.headers()['cache-control']).toBe('private, no-store');
    expect(response.headers()['vary'] ?? '').toMatch(/\bCookie\b/i);
    expect(response.headers()['set-cookie']).toBeUndefined();
  }
});

test('two visitors never receive each other’s redirect', async ({ playwright, baseURL }) => {
  const options = { baseURL, ignoreHTTPSErrors: false };
  const english = await playwright.request.newContext(options);
  const vietnamese = await playwright.request.newContext({
    ...options,
    extraHTTPHeaders: { cookie: 'site_language=vi' },
  });
  for (let i = 0; i < 4; i++) {
    const [a, b] = await Promise.all([
      english.get('/', { maxRedirects: 0 }),
      vietnamese.get('/', { maxRedirects: 0 }),
    ]);
    expect(target(a.headers()['location'])).toBe('/en');
    expect(target(b.headers()['location'])).toBe('/vi');
  }
  await english.dispose();
  await vietnamese.dispose();
});

test('an explicit locale wins over the saved preference', async ({ request, baseURL }) => {
  test.skip(isProd(baseURL), 'public pages are 404 until owner content is published');
  const response = await request.get('/en', { headers: { cookie: 'site_language=vi' } });
  expect(response.status()).toBe(200);
  expect(await response.text()).toMatch(/<html[^>]*lang="en"/);
  const vi = await request.get('/vi', { headers: { cookie: 'site_language=en' } });
  expect(await vi.text()).toMatch(/<html[^>]*lang="vi"/);
});

test('unknown locales and paths are 404; flight requests get the not-found payload', async ({
  request,
  baseURL,
}) => {
  const home = isProd(baseURL) ? 404 : 200;
  for (const [path, status] of [
    ['/en', home],
    ['/vi', home],
    ['/fr', 404],
    ['/en/nope', 404],
    ['/fr/projects', 404],
    ['/en/dev', 404],
  ] as const) {
    const document = await request.get(path, { maxRedirects: 0 });
    expect(document.status(), path).toBe(status);
    const variants: Record<string, string>[] = [
      { rsc: '1' },
      { rsc: '1', 'next-router-prefetch': '1' },
    ];
    for (const headers of variants) {
      // Next first normalizes the cache key with a same-path redirect, then answers flight
      // requests with 200 and, for a missing page, the not-found payload instead of content.
      let flight = await request.get(path, { headers, maxRedirects: 0 });
      if (flight.status() === 307) {
        const location = new URL(flight.headers().location ?? '', baseURL);
        expect(location.pathname, path).toBe(path);
        flight = await request.get(location.href, { headers, maxRedirects: 0 });
      }
      expect(flight.status(), `${path} ${JSON.stringify(headers)}`).toBe(200);
      const body = await flight.text();
      const label = `${path} ${JSON.stringify(headers)}`;
      // Navigations carry the not-found tree; prefetches stop at the layout. Neither may carry
      // page-only content (the home positioning line) for a missing route.
      if (!headers['next-router-prefetch' as keyof typeof headers])
        expect(body.includes('NEXT_HTTP_ERROR_FALLBACK;404'), label).toBe(status === 404);
      if (status === 404) expect(body, label).not.toContain(HOME_ONLY);
    }
    for (const response of [document]) {
      expect(response.headers()['set-cookie'], path).toBeUndefined();
      expect(response.headers()['cache-control'] ?? '', path).not.toMatch(/public|s-maxage/);
    }
  }
});

test('the foundation status page moved to /status', async ({ request, baseURL }) => {
  expect((await request.get('/status')).status()).toBe(isProd(baseURL) ? 404 : 200);
  expect((await request.get('/api/v1/health/live')).status()).toBe(200);
});
