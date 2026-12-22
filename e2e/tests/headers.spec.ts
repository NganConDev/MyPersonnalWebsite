import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

// AT-11 / SC-006: deterministic security-header assertions (production mode only).
const EXPECTED: Record<string, RegExp> = {
  'strict-transport-security': /^max-age=31536000; includeSubDomains$/,
  'x-content-type-options': /^nosniff$/,
  'referrer-policy': /^strict-origin-when-cross-origin$/,
  'permissions-policy': /camera=\(\)/,
  'x-frame-options': /^DENY$/,
  'content-security-policy': /frame-ancestors 'none'/,
};

test.describe('production security headers', () => {
  test.skip(({ baseURL }) => !isProd(baseURL), 'run with make e2e-prod');

  test('plain HTTP redirects to HTTPS', async ({ request }) => {
    const res = await request.get('http://localhost:8080/api/v1/health/live', {
      maxRedirects: 0,
    });
    expect(res.status()).toBe(308);
    expect(res.headers()['location']).toBe('https://localhost:8443/api/v1/health/live');
  });

  for (const path of ['/api/v1/health/live', '/', '/status', '/en']) {
    test(`headers on ${path}`, async ({ request }) => {
      const res = await request.get(path, { maxRedirects: 0 });
      const headers = res.headers();
      for (const [name, pattern] of Object.entries(EXPECTED)) {
        expect(headers[name], name).toMatch(pattern);
      }
      expect(headers['server'], 'server header must be removed').toBeUndefined();
      expect(headers['x-powered-by']).toBeUndefined();
    });
  }

  // Audit M09: correct headers on a failing API must not pass; the production images serve.
  test('production API is live and ready through Caddy', async ({ request }) => {
    const live = await request.get('/api/v1/health/live');
    expect(live.status()).toBe(200);
    expect(await live.json()).toMatchObject({ status: 'alive', version: expect.any(String) });
    const ready = await request.get('/api/v1/health/ready');
    expect(ready.status()).toBe(200);
    expect(await ready.json()).toMatchObject({
      status: 'ready',
      checks: { database: 'ok', migrations: 'ok' },
    });
    expect(ready.headers()['x-request-id']).toMatch(/^[0-9a-f-]{36}$/);
  });

  test('API CSP denies everything; HTML CSP uses a nonce', async ({ request }) => {
    const api = await request.get('/api/v1/health/live');
    expect(api.headers()['content-security-policy']).toContain("default-src 'none'");
    const html = await request.get('/status');
    expect(html.status(), 'status page is not served in production').toBe(404);
    const root = await request.get('/', { maxRedirects: 0 });
    expect(root.status(), 'the root redirects to the localized home').toBe(307);
    expect(root.headers()['cache-control']).toBe('private, no-store');
    expect(html.headers()['content-security-policy']).toMatch(/script-src 'self' 'nonce-/);
    expect(html.headers()['content-security-policy']).not.toContain('unsafe-inline');
  });
});
