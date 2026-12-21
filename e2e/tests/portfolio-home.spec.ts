import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 T017 (US1): the first screen and About, on fixture content.
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

const main = (page: Page) => page.locator('main');
const PLACEHOLDER = /\b(TODO|TBD|Lorem)\b|\[…\]/;

test('home answers who, what and how to get in touch in the first screen', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/en');
  await expect(page).toHaveTitle('Alex Example');
  await expect(main(page).getByRole('heading', { level: 1 })).toHaveText('Alex Example');
  const opening = main(page).locator('.opening');
  await expect(opening).toContainText('Fictional software engineer');
  await expect(opening).toContainText('Sample content for development and tests');
  const contact = opening.getByRole('link', { name: 'Contact', exact: true });
  await expect(contact).toBeInViewport();
  await expect(opening.getByRole('link', { name: 'Résumé' })).toHaveAttribute('href', '/en/resume');
});

test('home blocks follow the proposal order and omit nothing silently', async ({ page }) => {
  await page.goto('/en');
  await expect(main(page).getByRole('heading', { level: 2 })).toHaveText([
    'Selected work',
    'Recent roles',
    'About',
  ]);
  const work = main(page).locator('section', {
    has: page.getByRole('heading', { name: 'Selected work' }),
  });
  await expect(work.getByRole('heading', { level: 3 })).toHaveText([
    'Sample platform',
    'Sample reporting tool',
    'Sample project with an intentionally long title to test wrapping',
  ]);
  await expect(work.getByRole('link', { name: 'Read the case study' })).toHaveCount(2);
  await expect(work.getByRole('link', { name: 'Read the case study' }).first()).toHaveAttribute(
    'href',
    '/en/projects/sample-platform',
  );
  await expect(work.getByRole('link', { name: 'All projects' })).toHaveAttribute(
    'href',
    '/en/projects',
  );
  const roles = main(page).locator('section', {
    has: page.getByRole('heading', { name: 'Recent roles' }),
  });
  await expect(roles.getByRole('heading', { level: 3 })).toHaveText([
    'Fictional senior engineer',
    'Fictional developer',
  ]);
  await expect(roles).toContainText('Mar 2025 – Present');
  await expect(roles.getByRole('link', { name: 'Full experience' })).toHaveAttribute(
    'href',
    '/en/experience',
  );
  const closing = main(page).getByRole('region', { name: 'Next step' });
  await expect(closing.getByRole('link', { name: 'Contact', exact: true })).toBeVisible();
  for (const section of await main(page).locator('section').all())
    expect((await section.innerText()).trim().split('\n').length).toBeGreaterThan(1);
  expect(await main(page).innerText()).not.toMatch(PLACEHOLDER);
});

test('Vietnamese home uses Vietnamese content and dates', async ({ page }) => {
  await page.goto('/vi');
  await expect(main(page).getByRole('heading', { level: 2 })).toHaveText([
    'Dự án tiêu biểu',
    'Vị trí gần đây',
    'Giới thiệu',
  ]);
  await expect(main(page)).toContainText('Kỹ sư phần mềm (hư cấu)');
  await expect(main(page)).toContainText('Hiện tại');
});

test('About tells the longer story and links every skill to its evidence', async ({ page }) => {
  await page.goto('/en/about');
  await expect(page).toHaveTitle('About · Alex Example');
  await expect(
    page.getByRole('navigation', { name: 'Primary' }).getByRole('link', { name: 'About' }),
  ).toHaveAttribute('aria-current', 'page');
  await expect(main(page).getByRole('heading', { level: 1 })).toHaveText('About');
  await expect(main(page)).toContainText('A second paragraph checks spacing');
  const skills = main(page).locator('#skills');
  await expect(skills).toHaveRole('heading');
  const section = main(page).locator('section', { has: page.locator('#skills') });
  await expect(section.getByRole('heading', { level: 3 })).toHaveText(['Languages', 'Platform']);
  const typescript = section.getByRole('listitem').filter({ hasText: 'TypeScript' });
  await expect(typescript.getByRole('link', { name: 'Sample platform' })).toHaveAttribute(
    'href',
    '/en/projects/sample-platform',
  );
  await expect(typescript.getByRole('link', { name: /Example Corp/ })).toHaveAttribute(
    'href',
    /^\/en\/experience#role-/,
  );
  expect(await main(page).innerText()).not.toMatch(/\b\d+\s*%|★|years? of/i);
});

for (const path of ['/en', '/vi', '/en/about', '/vi/about'])
  test(`no axe violations on ${path}`, async ({ page }) => {
    await page.goto(path);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  });
