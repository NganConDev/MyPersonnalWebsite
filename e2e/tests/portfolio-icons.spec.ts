import { expect, test, type Locator } from '@playwright/test';

import { checkAxe, isProd } from './support.ts';

// Feature 003A US2: one icon per concept, decorative icons hidden, icon-only controls named.
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

const icon = (scope: Locator) => scope.locator('svg.icon');

test('navigation, controls and the contact action carry their icons', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/en/about');
  const header = page.locator('header');
  for (const name of ['Projects', 'Experience', 'About', 'Résumé', 'Contact'])
    await expect(icon(header.getByRole('link', { name, exact: true }).first())).toHaveCount(1);
  // Wide nav links show text only; the compact menu list shows their icons.
  await expect(header.locator('nav svg.icon:visible')).toHaveCount(0);
  await expect(icon(header.locator('.languages'))).toHaveCount(1);
  await expect(icon(header.locator('.appearance'))).toHaveCount(3);
  for (const svg of await page.locator('svg.icon').all()) {
    await expect(svg).toHaveAttribute('aria-hidden', 'true');
    await expect(svg).toHaveAttribute('focusable', 'false');
  }
  const footer = page.locator('footer');
  await expect(icon(footer.getByRole('link', { name: 'Back to top' }))).toHaveCount(1);
  await checkAxe(page);
});

test('the compact menu swaps its icon and keeps its text', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 900 });
  await page.goto('/en');
  const menu = page.getByRole('button', { name: 'Menu' });
  await expect(menu).toHaveText('Menu');
  await expect(menu.locator('svg.icon:visible')).toHaveCount(1);
  await menu.click();
  await expect(menu).toHaveAttribute('aria-expanded', 'true');
  await expect(menu.locator('svg.icon:visible')).toHaveCount(1);
  await expect(page.locator('header nav svg.icon:visible')).toHaveCount(4);
});

test('profile links are marked as leading to another site', async ({ page }) => {
  await page.goto('/en/contact');
  const links = page.locator('main a[rel="me"]');
  expect(await links.count()).toBeGreaterThan(0);
  for (const link of await links.all()) {
    await expect(icon(link)).toHaveCount(1);
    expect(await link.evaluate((a) => a.textContent)).toContain('external site');
  }
});

test('copy is icon-only, named, with a tooltip on hover and focus that Escape hides', async ({
  page,
  context,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await page.goto('/en/contact');
  const copy = page.getByRole('button', { name: 'Copy address' });
  await expect(copy).toHaveAccessibleName('Copy address');
  await expect(icon(copy)).toHaveCount(1);
  const tip = page.locator('main .has-tip .tip');
  await expect(tip).toBeHidden();
  await copy.hover();
  await expect(tip).toBeVisible();
  await expect(tip).toHaveAttribute('aria-hidden', 'true');
  await page.mouse.move(0, 0);
  await expect(tip).toBeHidden();
  await copy.focus();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Shift+Tab');
  await expect(tip).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(tip).toBeHidden();
  await copy.click();
  const status = page.getByRole('status');
  await expect(status).toContainText('Address copied.');
  await expect(icon(status)).toHaveCount(1);
});

test('résumé actions and case-study facts carry their icons', async ({ page }) => {
  await page.goto('/en/resume');
  for (const name of [/View PDF/, /Download PDF/])
    await expect(icon(page.locator('main').getByRole('link', { name }))).toHaveCount(1);
  await page.goto('/en/projects/sample-platform');
  await expect(icon(page.locator('#overview dl dt'))).toHaveCount(
    await page.locator('#overview dl dt').count(),
  );
  await page.goto('/en/projects');
  const tech = page.locator('main .technologies').first();
  await expect(icon(tech)).toHaveCount(1);
  await expect(tech).toContainText('Technologies:');
  await checkAxe(page);
});

test('the not-found page marks its status and the way home', async ({ page }) => {
  await page.goto('/en/missing-page');
  await expect(icon(page.locator('main h1'))).toHaveCount(1);
  await expect(icon(page.getByRole('link', { name: 'Go to the home page' }))).toHaveCount(1);
});

for (const lang of ['en', 'vi'])
  test(`the wide masthead stays on one row, with named theme icons (${lang})`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`/${lang}/about`);
    const box = async (sel: string) => (await page.locator(sel).first().boundingBox())!;
    const header = page.locator('header');
    const nav = await box('header nav');
    const appearance = await box('header .appearance');
    expect(appearance.y).toBeLessThan(nav.y + nav.height);
    expect(nav.y).toBeLessThan(appearance.y + appearance.height);
    const light = header.getByRole('radio', {
      name: lang === 'en' ? 'Light' : 'Sáng',
      exact: true,
    });
    await expect(light).toBeVisible();
    const tip = header.locator('.appearance .has-tip').nth(1).locator('.tip');
    await expect(tip).toBeHidden();
    await light.hover();
    await expect(tip).toBeVisible();
    await light.focus();
    await page.keyboard.press('Escape');
    await expect(tip).toBeHidden();
  });

for (const lang of ['en', 'vi'])
  for (const width of [1200, 1280, 1439])
    test(`the masthead fits the owner's full name on one row at ${width} px (${lang})`, async ({
      page,
    }) => {
      await page.setViewportSize({ width, height: 900 });
      await page.goto(`/${lang}/about`);
      // The fixture name is shorter than the owner's; measure with the real one (DESIGN.md Masthead).
      await page.locator('.brand-name').evaluate((e) => (e.textContent = 'Nguyễn Nam Khánh'));
      const centres = await page
        .locator('.masthead > .identity, .index > :not(.menu)')
        .evaluateAll((els) =>
          els
            .filter((e) => getComputedStyle(e).display !== 'none')
            .map((e) => e.getBoundingClientRect().top + e.getBoundingClientRect().height / 2),
        );
      expect(Math.max(...centres) - Math.min(...centres)).toBeLessThan(12);
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBe(0);
      await expect(
        page.getByRole('group', { name: lang === 'en' ? 'Language' : 'Ngôn ngữ' }),
      ).toContainText(lang === 'en' ? 'English' : 'Tiếng Việt');
    });
