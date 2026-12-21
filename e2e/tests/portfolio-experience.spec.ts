import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 T021 (US3): experience, education and skill evidence, on fixture content.
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

test('roles read newest first with type, place, contributions and evidence', async ({ page }) => {
  await page.goto('/en/experience');
  await expect(page).toHaveTitle('Experience · Alex Example');
  const main = page.locator('main');
  await expect(main.getByRole('heading', { level: 1 })).toHaveText('Experience');
  const roles = main.locator('.roles .entry');
  await expect(roles.getByRole('heading', { level: 2 })).toHaveText([
    'Fictional senior engineer',
    'Fictional developer',
  ]);
  const first = roles.first();
  await expect(first).toHaveAttribute('id', 'role-example-corp-2025-03');
  await expect(first).toContainText('Example Corp · Full-time · Example City · Remote');
  await expect(first).toContainText('Mar 2025 – Present');
  await expect(first.getByRole('listitem')).toHaveCount(2);
  await expect(first.getByRole('link', { name: 'Sample platform' })).toHaveAttribute(
    'href',
    '/en/projects/sample-platform',
  );
  await expect(first).toContainText('TypeScript, Rust, PostgreSQL');
});

test('education is a section of Experience', async ({ page }) => {
  await page.goto('/vi/experience#education');
  const heading = page.locator('#education');
  await expect(heading).toHaveText('Học vấn');
  const section = page.locator('section', { has: page.locator('#education') });
  await expect(section.getByRole('heading', { level: 3 })).toHaveText('Bằng cấp hư cấu');
  await expect(section).toContainText('Đại học Mẫu');
  await expect(section).toContainText('Khoa học máy tính');
});

test('skill evidence on About lands on the role', async ({ page }) => {
  await page.goto('/en/about');
  await page
    .locator('section:has(#skills)')
    .getByRole('link', { name: 'Example Corp' })
    .first()
    .click();
  await expect(page).toHaveURL(/\/en\/experience#role-example-corp-2025-03$/);
  await expect(page.locator('#role-example-corp-2025-03')).toBeVisible();
});

for (const path of ['/en/experience', '/vi/experience'])
  test(`no axe violations on ${path}`, async ({ page }) => {
    await page.goto(path);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  });
