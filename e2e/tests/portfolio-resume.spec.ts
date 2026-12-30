import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 T026 (US3): résumé page and file delivery, on fixture content (English only, D3).
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

// 005 T039 (from the T038 review, c58f121): the file is no longer a Next route. The page links
// to the API's PDF routes: View is `viewUrl` (/files/{id}/{sha8}/view/{name}.pdf, inline) and
// Download is `url` (/files/{id}/{sha8}/{name}.pdf, attachment). URLs carry the content hash, so
// the cache header is now `immutable` (003 had max-age=3600).
const VIEW = /^\/files\/[0-9a-f-]{36}\/[0-9a-f]{8}\/view\/[^/]+\.pdf$/;
const DOWNLOAD = /^\/files\/[0-9a-f-]{36}\/[0-9a-f]{8}\/[^/]+\.pdf$/;
const NAME = 'Alex-Example-Resume-en.pdf';

async function resumeLinks(page: Page, locale: 'en' | 'vi') {
  await page.goto(`/${locale}/resume`);
  const main = page.locator('main');
  const [view, download] = locale === 'en' ? ['View PDF', 'Download PDF'] : ['Xem PDF', 'Tải PDF'];
  return {
    view: (await main.getByRole('link', { name: view }).getAttribute('href'))!,
    download: (await main.getByRole('link', { name: download }).getAttribute('href'))!,
  };
}

test('View opens the file inline, Download is an attachment, both with safe headers', async ({
  page,
  request,
}) => {
  const links = await resumeLinks(page, 'en');
  expect(links.view).toMatch(VIEW);
  expect(links.download).toMatch(DOWNLOAD);
  const inline = await request.get(links.view);
  expect(inline.status()).toBe(200);
  const h = inline.headers();
  expect(h['content-type']).toBe('application/pdf');
  expect(h['x-content-type-options']).toBe('nosniff');
  expect(h['x-robots-tag']).toBe('noindex');
  // No sandbox (Chromium's PDF viewer fails under it), but nothing may frame the file.
  expect(h['content-security-policy']).toBe("default-src 'none'; frame-ancestors 'none'");
  expect(h['cache-control']).toBe('public, max-age=31536000, immutable');
  expect(h['content-disposition']).toBe(`inline; filename="${NAME}"; filename*=UTF-8''${NAME}`);
  expect((await inline.body()).subarray(0, 5).toString()).toBe('%PDF-');
  const attachment = await request.get(links.download);
  expect(attachment.status()).toBe(200);
  expect(attachment.headers()['content-disposition']).toBe(
    `attachment; filename="${NAME}"; filename*=UTF-8''${NAME}`,
  );
  expect(attachment.headers()['x-content-type-options']).toBe('nosniff');
  expect(Buffer.compare(await attachment.body(), await inline.body())).toBe(0);
});

test('Vietnamese uses the English file; the 003 file route is gone', async ({ page, request }) => {
  const en = await resumeLinks(page, 'en');
  const vi = await resumeLinks(page, 'vi');
  expect(vi).toEqual(en);
  for (const path of ['/en/resume/file', '/vi/resume/file', '/en/resume/file?download=1'])
    expect((await request.get(path)).status(), path).toBe(404);
  expect((await request.get('/fr/resume')).status()).toBe(404);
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
  const view = main.getByRole('link', { name: 'Xem PDF' });
  await expect(view).toHaveAttribute('href', VIEW);
  await expect(view).toHaveAttribute('hreflang', 'en');
  const download = main.getByRole('link', { name: 'Tải PDF' });
  await expect(download).toHaveAttribute('href', DOWNLOAD);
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
