import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 T023 (US2): projects and case studies, on fixture content.
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

test('projects list featured work first, then newest, linking case studies only', async ({
  page,
}) => {
  await page.goto('/en/projects');
  await expect(page).toHaveTitle('Projects · Alex Example');
  const titles = page.locator('main .entry').getByRole('heading', { level: 2 });
  await expect(titles).toHaveCount(10);
  await expect(titles.nth(0)).toHaveText('Sample platform');
  await expect(titles.nth(1)).toHaveText('Sample reporting tool');
  await expect(titles.nth(3)).toHaveText('Sample minor project 7');
  const studies = page.getByRole('link', { name: 'Read the case study' });
  await expect(studies).toHaveCount(2);
  await expect(page.locator('#sample-long-vietnamese-title')).toBeVisible();
  await expect(page.locator('#sample-long-vietnamese-title')).not.toContainText(
    'Read the case study',
  );
});

test('a full case study shows every section, verified results and accessible media', async ({
  page,
}) => {
  await page.goto('/en/projects/sample-platform');
  await expect(page).toHaveTitle('Sample platform · Alex Example');
  const main = page.locator('main');
  await expect(main.getByRole('heading', { level: 1 })).toHaveText('Sample platform');
  await expect(main.getByRole('heading', { level: 2 })).toHaveText([
    'Overview',
    'Context and problem',
    'Architecture',
    'Challenges and solutions',
    'Screenshots',
    'Results',
    'Links',
  ]);
  await expect(main).toContainText('Three fictional engineers');
  await expect(main).toContainText('A sample verified result.');
  const diagram = main.getByRole('img', { name: /browser to web server/ });
  await expect(diagram).toHaveAttribute('src', '/media/fixtures/assets/architecture.svg');
  const shot = main.getByRole('img', { name: /Sample dashboard/ });
  await expect(shot).toHaveAttribute('src', /^\/_next\/image\?url=%2Fmedia%2F/);
  for (const img of await main.locator('img').all()) {
    await expect(img).toHaveAttribute('width', /\d+/);
    await expect(img).toHaveAttribute('height', /\d+/);
    await img.scrollIntoViewIfNeeded();
    await expect
      .poll(() => img.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0))
      .toBe(true);
  }
  await expect(main.getByRole('link', { name: 'TypeScript' })).toHaveAttribute(
    'href',
    '/en/about#skills',
  );
});

test('case study media does not shift the layout', async ({ page }) => {
  await page.addInitScript(() => {
    (window as unknown as { cls: number }).cls = 0;
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries() as unknown as {
        value: number;
        hadRecentInput: boolean;
      }[])
        if (!entry.hadRecentInput) (window as unknown as { cls: number }).cls += entry.value;
    }).observe({ type: 'layout-shift', buffered: true });
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/vi/projects/sample-platform', { waitUntil: 'networkidle' });
  await page.mouse.wheel(0, 4000);
  await page.waitForTimeout(500);
  expect(await page.evaluate(() => (window as unknown as { cls: number }).cls)).toBeLessThan(0.01);
});

test('a short case study omits empty sections; missing ones are 404', async ({ page, request }) => {
  await page.goto('/vi/projects/sample-reporting-tool');
  await expect(page.locator('main').getByRole('heading', { level: 2 })).toHaveText([
    'Tổng quan',
    'Bối cảnh và vấn đề',
    'Ảnh chụp màn hình',
  ]);
  for (const path of [
    '/en/projects/sample-long-vietnamese-title',
    '/en/projects/nope',
    '/fr/projects/sample-platform',
  ])
    expect((await request.get(path)).status(), path).toBe(404);
});

test('media is served only for files the loaded content references', async ({ request }) => {
  const svg = await request.get('/media/fixtures/assets/architecture.svg');
  expect(svg.status()).toBe(200);
  expect(svg.headers()['content-type']).toBe('image/svg+xml');
  expect(svg.headers()['content-security-policy']).toMatch(/default-src 'none'.*sandbox/);
  expect(svg.headers()['x-content-type-options']).toBe('nosniff');
  for (const path of [
    '/media/fixtures/assets/resume-en.pdf',
    '/media/fixtures/index.ts',
    '/media/fixtures/assets/..%2F..%2Fmodel.ts',
    '/media/local/anything.png',
    '/media/fixtures/assets/missing.png',
  ])
    expect((await request.get(path)).status(), path).toBe(404);
});

for (const path of [
  '/en/projects',
  '/vi/projects/sample-platform',
  '/en/projects/sample-reporting-tool',
])
  test(`no axe violations on ${path}`, async ({ page }) => {
    await page.goto(path);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  });
