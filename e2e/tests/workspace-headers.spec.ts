// T032 [V:C] (Feature 004 R19): workspace responses are private, uncacheable and unindexed, and
// the sitemap never lists them.
import { expect, test } from '@playwright/test';

const paths = ['/workspace', '/workspace/sign-in', '/workspace/enroll', '/workspace/settings'];

for (const path of paths) {
  test(`${path} is private, no-store and noindex`, async ({ request }) => {
    const res = await request.get(path, { maxRedirects: 0 });
    expect(res.headers()['cache-control']).toBe('private, no-store');
    expect(res.headers()['vary']?.toLowerCase()).toContain('cookie');
    expect(res.headers()['x-robots-tag']).toBe('noindex, nofollow');
  });
}

test('a missing session cookie redirects to sign-in with a safe next', async ({ request }) => {
  const res = await request.get('/workspace/settings', { maxRedirects: 0 });
  expect(res.status()).toBe(303);
  expect(res.headers()['location']).toMatch(/\/workspace\/sign-in\?next=%2Fworkspace%2Fsettings$/);
});

test('the sitemap lists no workspace URL and robots disallows it', async ({ request }) => {
  const sitemap = await (await request.get('/sitemap.xml')).text();
  expect(sitemap).not.toContain('/workspace');
  const robots = await (await request.get('/robots.txt')).text();
  expect(robots).toMatch(/Disallow: \/(\n|$)|Disallow: \/workspace/);
});
