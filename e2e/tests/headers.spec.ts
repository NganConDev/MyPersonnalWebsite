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

  for (const path of ['/api/v1/health/live', '/']) {
    test(`headers on ${path}`, async ({ request }) => {
      const res = await request.get(path);
      const headers = res.headers();
      for (const [name, pattern] of Object.entries(EXPECTED)) {
        expect(headers[name], name).toMatch(pattern);
      }
      expect(headers['server'], 'server header must be removed').toBeUndefined();
      expect(headers['x-powered-by']).toBeUndefined();
    });
  }

  test('API CSP denies everything; HTML CSP uses a nonce', async ({ request }) => {
    const api = await request.get('/api/v1/health/live');
    expect(api.headers()['content-security-policy']).toContain("default-src 'none'");
    const html = await request.get('/');
    expect(html.status(), 'status page is not served in production').toBe(404);
    expect(html.headers()['content-security-policy']).toMatch(/script-src 'self' 'nonce-/);
    expect(html.headers()['content-security-policy']).not.toContain('unsafe-inline');
  });
});
