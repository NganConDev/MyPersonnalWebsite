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
  // Each dropdown button: its icon and the chevron; the appearance panel: one icon per mode.
  await expect(icon(header.locator('.dropdown.language > .dropdown-button'))).toHaveCount(2);
  await expect(icon(header.locator('.dropdown.appearance > .dropdown-button'))).toHaveCount(2);
  await expect(icon(header.locator('.dropdown.appearance .options'))).toHaveCount(3);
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

// US4 (FR-016 to FR-018): compact language and appearance dropdowns.
for (const lang of ['en', 'vi'])
  for (const width of [390, 1440])
    test(`language and appearance dropdowns at ${width} px (${lang})`, async ({ page }) => {
      const t =
        lang === 'en'
          ? {
              language: 'Language',
              mode: 'Appearance',
              other: 'Tiếng Việt',
              dark: 'Dark',
              code: 'EN',
            }
          : { language: 'Ngôn ngữ', mode: 'Giao diện', other: 'English', dark: 'Tối', code: 'VI' };
      await page.setViewportSize({ width, height: 900 });
      await page.goto(`/${lang}/about`);
      const header = page.locator('header');
      const menu = header.locator('button.menu');
      if (await menu.isVisible()) await menu.click();
      const language = header.getByRole('button', { name: new RegExp('^' + t.language) });
      const appearance = header.getByRole('button', { name: new RegExp('^' + t.mode) });
      // Named with purpose and current value, collapsed until opened.
      await expect(language).toHaveAccessibleName(new RegExp(`^${t.language}: .+, ${t.code}$`));
      await expect(language).toHaveAttribute('aria-expanded', 'false');
      await expect(appearance).toHaveAccessibleName(new RegExp(`^${t.mode}: `));

      // Keyboard: Enter opens, Tab reaches the options, Escape closes and restores focus.
      await language.focus();
      await page.keyboard.press('Enter');
      await expect(language).toHaveAttribute('aria-expanded', 'true');
      await expect(header.getByRole('link', { name: t.other })).toBeVisible();
      await page.keyboard.press('Tab');
      await expect(header.locator('.languages a').first()).toBeFocused();
      await page.keyboard.press('Escape');
      await expect(language).toHaveAttribute('aria-expanded', 'false');
      await expect(language).toBeFocused();
      if (width < 1200) await expect(menu).toHaveAttribute('aria-expanded', 'true');

      // One open at a time; a pointer press outside closes.
      await language.click();
      await appearance.click();
      await expect(language).toHaveAttribute('aria-expanded', 'false');
      await expect(appearance).toHaveAttribute('aria-expanded', 'true');
      await page.mouse.click(5, 880);
      await expect(appearance).toHaveAttribute('aria-expanded', 'false');

      // Keyboard choice keeps the panel open; a pointer choice closes it and returns focus.
      await appearance.click();
      await header.getByRole('radio', { name: t.dark, exact: true }).click();
      await expect(page.locator('html')).toHaveAttribute('data-mode', 'dark');
      await expect(appearance).toHaveAttribute('aria-expanded', 'false');
      await expect(appearance).toBeFocused();
      await expect(appearance).toContainText(t.dark);
      // Focus moving out closes it.
      await appearance.click();
      await page.keyboard.press('Shift+Tab');
      await expect(appearance).toHaveAttribute('aria-expanded', 'false');
      expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBe(0);
      await checkAxe(page);
    });

test('language links work without JavaScript', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, javaScriptEnabled: false });
  const page = await context.newPage();
  await page.goto('/en/about');
  const link = page.locator('header').getByRole('link', { name: 'Tiếng Việt' });
  await expect(link).toBeVisible();
  await link.click();
  await expect(page).toHaveURL(/\/vi\/about$/);
  await context.close();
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
      await expect(page.locator('header .dropdown.language > .dropdown-button')).toContainText(
        lang.toUpperCase(),
      );
    });
