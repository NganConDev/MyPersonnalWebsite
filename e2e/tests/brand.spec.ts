import { expect, test } from '@playwright/test';

import { checkAxe, isProd } from './support.ts';

// Feature 003A US1: the NNK mark in the masthead, the tab and app icons, and the manifest.

test('brand files are served with the right types', async ({ request }) => {
  for (const [path, type] of [
    ['/icon.png', 'image/png'],
    ['/apple-icon.png', 'image/png'],
    ['/brand/mark-28.png', 'image/png'],
    ['/brand/mark-56.png', 'image/png'],
    ['/brand/mark-84.png', 'image/png'],
    ['/brand/icon-192.png', 'image/png'],
    ['/brand/icon-512.png', 'image/png'],
    ['/brand/maskable-512.png', 'image/png'],
    ['/brand/lockup.png', 'image/png'],
    ['/brand/lockup-dark.png', 'image/png'],
    ['/manifest.webmanifest', 'application/manifest+json'],
  ]) {
    const res = await request.get(path);
    expect(res.status(), path).toBe(200);
    expect(res.headers()['content-type'], path).toContain(type);
  }
  expect((await request.get('/icon.svg')).status()).toBe(404);
  const manifest = await (await request.get('/manifest.webmanifest')).json();
  expect(manifest.short_name).toBe('NNK');
  expect(manifest.icons.map((i: { src: string; purpose?: string }) => i.purpose ?? 'any')).toEqual([
    'any',
    'any',
    'maskable',
  ]);
});

test.describe('masthead', () => {
  test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

  for (const [width, mode] of [
    [1440, 'light'],
    [1440, 'dark'],
    [390, 'light'],
    [390, 'dark'],
  ] as const)
    test(`shows the mark and names the owner at ${width}px, ${mode}`, async ({ page, baseURL }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.context().addCookies([{ name: 'ds_appearance', value: mode, url: baseURL! }]);
      const violations: string[] = [];
      page.on(
        'console',
        (m) => m.text().includes('Content Security Policy') && violations.push(m.text()),
      );
      await page.goto('/en/about');
      const home = page.locator('header .identity a');
      await expect(home).toHaveAttribute('href', '/en');
      await expect(home).toHaveAccessibleName('Alex Example');
      const mark = home.locator('img.mark');
      await expect(mark).toHaveAttribute('alt', '');
      expect(
        await mark.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0),
      ).toBe(true);
      const box = await mark.boundingBox();
      expect(box?.height).toBe(28);
      const name = home.locator('.brand-name');
      if (width >= 768) await expect(name).toBeVisible();
      else
        expect(await name.evaluate((el) => el.getBoundingClientRect().width)).toBeLessThanOrEqual(
          1,
        );
      expect(violations).toEqual([]);
      await checkAxe(page);
    });
});
