import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 T026 (US3): résumé page and file delivery, on fixture content (English only, D3).
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

test('the file is served inline, or as an attachment on request, with safe headers', async ({
  request,
}) => {
  const inline = await request.get('/en/resume/file');
  expect(inline.status()).toBe(200);
  const h = inline.headers();
  expect(h['content-type']).toBe('application/pdf');
  expect(h['x-content-type-options']).toBe('nosniff');
  expect(h['x-robots-tag']).toBe('noindex');
  expect(h['cache-control']).toBe('public, max-age=3600');
  expect(h['content-disposition']).toBe(
    `inline; filename="Alex-Example-Resume-en.pdf"; filename*=UTF-8''Alex-Example-Resume-en.pdf`,
  );
  expect((await inline.body()).subarray(0, 5).toString()).toBe('%PDF-');
  const attachment = await request.get('/en/resume/file?download=1');
  expect(attachment.headers()['content-disposition']).toMatch(/^attachment; /);
});

test('Vietnamese falls back to the English file; unknown locales are 404', async ({ request }) => {
  const vi = await request.get('/vi/resume/file');
  expect(vi.status()).toBe(200);
  expect(vi.headers()['content-disposition']).toContain('Alex-Example-Resume-en.pdf');
  expect((await request.get('/fr/resume/file')).status()).toBe(404);
});

test('the résumé page states language, format, size and date, and labels the fallback', async ({
  page,
}) => {
  await page.goto('/vi/resume');
  await expect(page).toHaveTitle('CV · Alex Example');
  const main = page.locator('main');
  await expect(main.getByRole('heading', { level: 1 })).toHaveText('CV');
  await expect(main).toContainText('CV hiện có bằng tiếng Anh.');
  await expect(main.locator('.facts-line')).toHaveText(
    /^Tiếng Anh · PDF · \d+ KB · cập nhật .*2026$/,
  );
  await expect(main.getByRole('link', { name: 'Xem PDF' })).toHaveAttribute(
    'href',
    '/vi/resume/file',
  );
  const download = main.getByRole('link', { name: 'Tải PDF' });
  await expect(download).toHaveAttribute('href', '/vi/resume/file?download=1');
  await expect(download).toHaveAttribute('hreflang', 'en');
  await page.goto('/en/resume');
  await expect(page.locator('main')).not.toContainText('available in English');
});

for (const path of ['/en/resume', '/vi/resume'])
  test(`no axe violations on ${path}`, async ({ page }) => {
    await page.goto(path);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  });
