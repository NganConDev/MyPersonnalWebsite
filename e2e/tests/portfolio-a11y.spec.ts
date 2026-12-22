import { expect, test, type Page } from '@playwright/test';

import { checkAxe, isProd, noOverflow, stateContrast } from './support.ts';

// Feature 003 T032 (SC-002, SC-004): every template in both languages.
test.skip(({ baseURL }) => isProd(baseURL), 'public pages need content; production has none yet');

const TEMPLATES = [
  '',
  '/about',
  '/experience',
  '/projects',
  '/projects/sample-platform',
  '/resume',
  '/contact',
  '/nope',
];
const WIDTHS = [320, 390, 768, 1024, 1440];
const CONTROLS = 'header nav a,.identity a,.languages a,.appearance label,.action,.text-link';
// Rows' separator rules are decorative (no 3:1 requirement), so rows are checked by their text.
const TEXT = 'main :is(h1,h2,h3,p,dt,dd),main li:not(.entry),.when,.meta,.caption';

async function open(page: Page, path: string) {
  await page.goto(path);
  await page.evaluate(() => document.fonts.ready);
}

for (const locale of ['en', 'vi'])
  for (const template of TEMPLATES) {
    const path = `/${locale}${template}`;
    test(`reflow and axe on ${path}`, async ({ page }) => {
      test.setTimeout(90000);
      for (const scheme of ['light', 'dark'] as const) {
        await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' });
        for (const width of WIDTHS) {
          await page.setViewportSize({ width, height: 844 });
          await open(page, path);
          await noOverflow(page);
          if (width === 390 || width === 1440) await checkAxe(page);
        }
      }
    });
  }

for (const scheme of ['light', 'dark'] as const)
  test(`text and control contrast in every state, ${scheme}`, async ({ page }) => {
    test.setTimeout(180000);
    await page.emulateMedia({ colorScheme: scheme });
    await page.setViewportSize({ width: 1440, height: 900 });
    for (const template of TEMPLATES) {
      await open(page, `/vi${template}`);
      for (const text of await page.locator(TEXT).all()) await stateContrast(text);
      for (const control of await page.locator(CONTROLS).all()) {
        if (!(await control.isVisible())) continue;
        await stateContrast(control);
        await control.hover();
        await stateContrast(control);
        if (await control.evaluate((e) => e.tagName === 'LABEL'))
          await control.locator('input').focus();
        else await control.focus();
        await expect(control).toHaveCSS('outline-style', 'solid');
        await stateContrast(control);
      }
    }
  });

test('200% text, long strings, forced colors and reduced motion at 320 px', async ({ page }) => {
  test.setTimeout(90000);
  await page.emulateMedia({ forcedColors: 'active', reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 320, height: 800 });
  for (const template of TEMPLATES) {
    await open(page, `/vi${template}`);
    await page.evaluate(() => {
      document.documentElement.style.fontSize = '200%';
      for (const el of document.querySelectorAll('main :is(h1, h2, h3, p, dd, li)'))
        el.append(' ' + 'Nguyễnkỹthuật'.repeat(12));
    });
    await noOverflow(page);
    const motion = await page.evaluate(() =>
      [...document.querySelectorAll('*')].some((el) => {
        const s = getComputedStyle(el);
        return parseFloat(s.transitionDuration) > 0.01 || parseFloat(s.animationDuration) > 0.01;
      }),
    );
    expect(motion, template).toBe(false);
  }
});

test('keyboard: skip link, then every control in order with a visible focus ring', async ({
  page,
}) => {
  await open(page, '/en/projects/sample-platform');
  await page.keyboard.press('Tab');
  await expect(page.locator('.skip')).toBeFocused();
  await page.keyboard.press('Enter');
  await page.keyboard.press('Tab');
  const first = await page.evaluate(() => document.activeElement?.closest('main') !== null);
  expect(first).toBe(true);
  for (let i = 0; i < 40; i++) {
    await page.keyboard.press('Tab');
    const focused = page.locator(':focus');
    if ((await focused.count()) === 0) break;
    await expect(focused).toHaveCSS('outline-style', 'solid');
  }
});

for (const width of [390, 1440])
  test(`résumé in two activations and contact in one from every page at ${width} px`, async ({
    page,
  }) => {
    test.setTimeout(90000);
    await page.setViewportSize({ width, height: 844 });
    for (const template of TEMPLATES.filter((t) => t !== '/resume')) {
      await open(page, `/en${template}`);
      // One activation: a visible link to the résumé page, in the masthead or footer.
      const resume = page.locator('a[href="/en/resume"]:visible').first();
      await resume.focus();
      await page.keyboard.press('Enter');
      await expect(page).toHaveURL(/\/en\/resume$/);
      // Two: the download.
      const download = page.waitForEvent('download');
      await page.getByRole('link', { name: 'Download PDF' }).focus();
      await page.keyboard.press('Enter');
      expect((await download).suggestedFilename()).toBe('Alex-Example-Resume-en.pdf');
      await open(page, `/en${template}`);
      await page.locator('header a[href="/en/contact"]:visible').first().focus();
      await page.keyboard.press('Enter');
      await expect(page).toHaveURL(/\/en\/contact$/);
    }
  });

test('each probe rejects a broken state', async ({ page }) => {
  await open(page, '/en/about');
  const link = page.locator('main .text-link').first();
  await link.evaluate((el) => {
    el.style.color = 'var(--ds-canvas)';
    el.style.display = 'inline-block';
    el.style.minWidth = '200vw';
    el.style.outline = 'none';
    el.closest('main')?.insertAdjacentHTML('beforeend', '<img src="/x.png">');
  });
  await expect(stateContrast(link)).rejects.toThrow();
  await expect(noOverflow(page)).rejects.toThrow();
  await expect(checkAxe(page)).rejects.toThrow();
  await link.focus();
  await expect(link).not.toHaveCSS('outline-style', 'solid');
});
