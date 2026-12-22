import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

// Feature 003 T028 (US4): contact on every page, the contact page and profile links.
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

for (const path of [
  '/en',
  '/en/about',
  '/en/experience',
  '/en/projects',
  '/en/projects/sample-platform',
  '/en/resume',
])
  test(`the contact action is in the masthead on ${path}`, async ({ page }) => {
    await page.goto(path);
    await expect(
      page.locator('header').getByRole('link', { name: 'Contact' }).first(),
    ).toHaveAttribute('href', '/en/contact');
  });

test('the contact page gives the address, response time and verified profiles', async ({
  page,
}) => {
  await page.goto('/en/contact');
  await expect(page).toHaveTitle('Contact · Alex Example');
  const main = page.locator('main');
  await expect(main.getByRole('heading', { level: 1 })).toHaveText('Contact');
  await expect(main).toContainText('Email is the best way to reach me.');
  await expect(main.getByRole('link', { name: 'alex@example.com' })).toHaveAttribute(
    'href',
    'mailto:alex@example.com',
  );
  await expect(main).toContainText('Fictional: usually within a week.');
  const profiles = main.locator('section', {
    has: page.getByRole('heading', { name: 'Profiles' }),
  });
  await expect(profiles.getByRole('link')).toHaveCount(1);
  await expect(profiles.getByRole('link', { name: 'GitHub' })).toHaveAttribute('rel', 'me');
});

test('the address can be copied, with confirmation', async ({ page, context, browserName }) => {
  test.skip(browserName !== 'chromium', 'clipboard permissions are Chromium-only');
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/vi/contact');
  await page.getByRole('button', { name: 'Sao chép địa chỉ' }).click();
  await expect(page.getByRole('status')).toContainText('Đã sao chép địa chỉ.');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('alex@example.com');
});

test('without JavaScript the address is still a link and selectable text', async ({ browser }) => {
  const context = await browser.newContext({ javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto('/en/contact');
  await expect(page.locator('main').getByRole('link', { name: 'alex@example.com' })).toBeVisible();
  await context.close();
});

for (const path of ['/en/contact', '/vi/contact'])
  test(`no axe violations on ${path}`, async ({ page }) => {
    await page.goto(path);
    const results = await new AxeBuilder({ page }).analyze();
    expect(results.violations.map((v) => `${v.id}: ${v.nodes.length}`)).toEqual([]);
  });
