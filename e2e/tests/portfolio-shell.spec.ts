import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

import { isProd, openDropdown } from './support.ts';

// Feature 003 T014: the public shell (FR-003, FR-009, FR-012, US5), on fixture content.
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

const header = (page: Page) => page.locator('header');
const nav = (page: Page) => page.getByRole('navigation', { name: /Primary|Chính/ });

test('masthead, primary navigation, contact action and footer', async ({ page }) => {
  await page.goto('/en');
  await page.keyboard.press('Tab');
  const skip = page.getByRole('link', { name: 'Skip to content' });
  await expect(skip).toBeFocused();
  await expect(skip).toHaveAttribute('href', '#main');
  await expect(header(page).getByRole('link', { name: 'Alex Example' })).toHaveAttribute(
    'href',
    '/en',
  );
  await expect(nav(page).getByRole('link')).toHaveText([
    'Projects',
    'Experience',
    'About',
    'Résumé',
  ]);
  await expect(nav(page).locator('[aria-current]')).toHaveCount(0);
  const contact = header(page).getByRole('link', { name: 'Contact', exact: true });
  await expect(contact).toBeVisible();
  await expect(contact).toHaveAttribute('href', '/en/contact');
  await expect(contact).toHaveClass(/primary/);
  const footer = page.locator('footer');
  await expect(footer.getByRole('link', { name: 'alex@example.com' })).toHaveAttribute(
    'href',
    'mailto:alex@example.com',
  );
  await expect(footer.getByRole('link', { name: 'GitHub' })).toBeVisible();
  await expect(footer).toContainText('Sample content');
  await expect(footer).toContainText('Updated 2026');
});

test('Vietnamese shell and localized 404 pages', async ({ page }) => {
  const vi = await page.goto('/vi/khong-co');
  expect(vi?.status()).toBe(404);
  await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Không tìm thấy trang');
  await expect(nav(page).getByRole('link')).toHaveText([
    'Dự án',
    'Kinh nghiệm',
    'Giới thiệu',
    'CV',
  ]);
  await expect(page.getByRole('link', { name: 'Về trang chủ' })).toHaveAttribute('href', '/vi');
  const fr = await page.goto('/fr');
  expect(fr?.status()).toBe(404);
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Page not found');
});

test('compact menu keeps Contact visible and closes with Escape', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/en');
  const menu = page.getByRole('button', { name: 'Menu' });
  await expect(menu).toHaveAttribute('aria-expanded', 'false');
  await expect(header(page).getByRole('link', { name: 'Contact', exact: true })).toBeVisible();
  await expect(nav(page)).toBeHidden();
  await menu.click();
  await expect(nav(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(menu).toHaveAttribute('aria-expanded', 'false');
  await expect(menu).toBeFocused();
});

test('without JavaScript every link is reachable', async ({ browser, baseURL }) => {
  const context = await browser.newContext({
    javaScriptEnabled: false,
    baseURL,
    viewport: { width: 390, height: 844 },
  });
  const page = await context.newPage();
  await page.goto('/en');
  await expect(nav(page)).toBeVisible();
  await expect(header(page).getByRole('link', { name: 'Contact', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Menu' })).toBeHidden();
  await context.close();
});

test('language switch keeps the route, query and fragment and saves the choice', async ({
  page,
  context,
}) => {
  await page.goto('/en/nope?q=1#part');
  await openDropdown(header(page), 'language');
  await header(page).getByRole('link', { name: 'Tiếng Việt' }).first().click();
  await expect(page).toHaveURL(/\/vi\/nope\?q=1#part$/);
  const cookie = (await context.cookies()).find((c) => c.name === 'site_language');
  expect(cookie).toMatchObject({ value: 'vi', path: '/', sameSite: 'Lax' });
  const root = await page.goto('/');
  expect(new URL(root!.url()).pathname).toBe('/vi');
});

test('appearance is applied at first paint from the saved choice', async ({
  page,
  context,
  baseURL,
}) => {
  await context.addCookies([{ name: 'ds_appearance', value: 'dark', url: baseURL! }]);
  const response = await page.goto('/en');
  expect(await response!.text()).toMatch(/<html[^>]*data-mode="dark"/);
  await openDropdown(page, 'appearance');
  await page.getByRole('radio', { name: 'Light' }).first().check();
  await expect(page.locator('html')).toHaveAttribute('data-mode', 'light');
});

for (const [path, width] of [
  ['/en', 1440],
  ['/vi', 390],
  ['/en/nope', 390],
] as const) {
  test(`no axe violations on the shell at ${path} ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto(path);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  });
}
