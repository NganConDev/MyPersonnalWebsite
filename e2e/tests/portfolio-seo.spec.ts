import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 T030 (US6): metadata, robots and sitemap by environment.
const PUBLIC = [
  '/en',
  '/vi',
  '/en/about',
  '/en/experience',
  '/en/projects',
  '/en/projects/sample-platform',
  '/en/resume',
  '/en/contact',
];

test.describe('development and test', () => {
  test.skip(({ baseURL }) => isProd(baseURL), 'fixture content only outside production');

  test('pages carry canonical, alternates, Open Graph and noindex', async ({ page, baseURL }) => {
    await page.goto('/vi/about');
    const head = page.locator('head');
    await expect(head.locator('link[rel="canonical"]')).toHaveAttribute(
      'href',
      `${baseURL}/vi/about`,
    );
    await expect(head.locator('link[rel="alternate"][hreflang="en"]')).toHaveAttribute(
      'href',
      `${baseURL}/en/about`,
    );
    await expect(head.locator('link[rel="alternate"][hreflang="x-default"]')).toHaveAttribute(
      'href',
      `${baseURL}/en/about`,
    );
    await expect(head.locator('meta[property="og:locale"]')).toHaveAttribute('content', 'vi_VN');
    await expect(head.locator('meta[name="description"]')).toHaveAttribute('content', /hư cấu/);
    await expect(head.locator('meta[name="robots"]')).toHaveAttribute(
      'content',
      'noindex, nofollow',
    );
  });

  test('every public page has a unique title and description', async ({ page }) => {
    const seen = new Set<string>();
    for (const path of PUBLIC) {
      await page.goto(path);
      const description = await page.locator('meta[name="description"]').getAttribute('content');
      expect(description, path).toBeTruthy();
      const key = `${await page.title()}|${description}`;
      expect(seen.has(key), path).toBe(false);
      seen.add(key);
    }
  });

  test('JSON-LD blocks carry the CSP nonce and describe verified fields', async ({ page }) => {
    const response = await page.goto('/en/about');
    const nonce = /'nonce-([^']+)'/.exec(response!.headers()['content-security-policy'] ?? '')?.[1];
    const block = page.locator('script[type="application/ld+json"]');
    await expect(block).toHaveCount(1);
    expect(await block.evaluate((s: HTMLScriptElement) => s.nonce)).toBe(nonce);
    const data = JSON.parse((await block.textContent())!);
    expect(data['@type']).toBe('ProfilePage');
    expect(data.mainEntity.name).toBe('Alex Example');
    await page.goto('/vi/projects/sample-platform');
    expect(JSON.parse((await block.textContent())!)['@type']).toBe('CreativeWork');
  });

  test('robots disallows everything and the sitemap lists public routes only', async ({
    request,
    baseURL,
  }) => {
    expect(await (await request.get('/robots.txt')).text()).toMatch(
      /User-Agent: \*\s+Disallow: \//,
    );
    const xml = await (await request.get('/sitemap.xml')).text();
    expect(xml).toContain(`<loc>${baseURL}/en</loc>`);
    expect(xml).toContain(`<loc>${baseURL}/vi/projects/sample-platform</loc>`);
    expect(xml).toContain('hreflang="vi"');
    expect(xml).not.toMatch(/\/(dev|status|api|media)\b|resume\/file/);
  });

  test('the 404 page is localized and noindexed', async ({ page }) => {
    const response = await page.goto('/vi/khong-co');
    expect(response!.status()).toBe(404);
    await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
    await expect(page.locator('meta[name="robots"]').first()).toHaveAttribute('content', /noindex/);
  });
});

test.describe('production with nothing published', () => {
  test.skip(({ baseURL }) => !isProd(baseURL), 'production only');

  test('public pages are 404 and show no fixture text', async ({ request }) => {
    for (const path of [
      ...PUBLIC,
      '/vi/contact',
      // 005 T039: the 003 Next file routes are gone; the API's byte routes serve public media
      // only, and nothing is published here.
      '/en/resume/file',
      '/media/fixtures/assets/architecture.svg',
      '/media/00000000-0000-4000-8000-000000000000/00000000/original.png',
      '/files/00000000-0000-4000-8000-000000000000/00000000/resume.pdf',
      '/files/00000000-0000-4000-8000-000000000000/00000000/view/resume.pdf',
    ]) {
      const response = await request.get(path);
      expect(response.status(), path).toBe(404);
      expect(await response.text(), path).not.toMatch(
        /Alex Example|alex@example\.com|Sample platform/,
      );
    }
  });

  test('the sitemap is empty and robots disallows everything without SITE_URL', async ({
    request,
  }) => {
    const xml = await (await request.get('/sitemap.xml')).text();
    expect(xml).not.toContain('<url>');
    expect(await (await request.get('/robots.txt')).text()).toMatch(/Disallow: \//);
  });
});
