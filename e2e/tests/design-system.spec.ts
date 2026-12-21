import AxeBuilder from '@axe-core/playwright';
import type { Page } from '@playwright/test';
import { test, expect } from '@playwright/test';
import { compose, isProd } from './support.ts';

test.skip(
  ({ baseURL }) => isProd(baseURL) || process.env.APP_ENV === 'test',
  'Positive journeys require APP_ENV=development',
);

test('locales render before script and follow explicit choices', async ({ browser, baseURL }) => {
  const context = await browser.newContext({ baseURL, locale: 'vi-VN', javaScriptEnabled: false });
  const page = await context.newPage();
  for (const [path, lang] of [
    ['/dev/design-system', 'en'],
    ['/vi/dev/design-system', 'vi'],
  ] as const) {
    const response = await page.goto(path);
    expect(response?.status()).toBe(200);
    await expect(page).toHaveURL(new RegExp('/' + lang + '/dev/design-system$'));
    await expect(page.locator('html')).toHaveAttribute('lang', lang);
    await expect(page).toHaveTitle(lang === 'en' ? /Design system/ : /Hệ thống thiết kế/);
    await expect(page.locator('meta[name=robots]').first()).toHaveAttribute('content', /noindex/);
    for (const l of ['en', 'vi'])
      await expect(page.locator('link[hreflang=' + l + ']')).toHaveAttribute(
        'href',
        new RegExp('/' + l + '/dev/design-system$'),
      );
  }
  await context.close();
});
test('choice persists without overriding direct routes or losing location', async ({
  page,
  context,
}) => {
  const suffix = '?x=1&x=%2F%20#color';
  await page.goto('/en/dev/design-system' + suffix);
  await page.getByRole('link', { name: 'Tiếng Việt' }).first().click();
  await expect(page).toHaveURL(
    (url) => url.pathname === '/vi/dev/design-system' && url.search + url.hash === suffix,
  );
  await expect(page.locator('#color')).toBeFocused();
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  await page.goBack();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await page.goto('/dev/design-system');
  await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  await page.goto('/en/dev/design-system');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  expect((await context.cookies()).find((c) => c.name === 'ds_language')?.value).toBe('vi');
});
test('language links survive unavailable storage', async ({ page }) => {
  await page.addInitScript(() =>
    Object.defineProperty(document, 'cookie', {
      set() {
        throw Error('blocked');
      },
      get() {
        return '';
      },
    }),
  );
  await page.goto('/en/dev/design-system');
  await page.getByRole('link', { name: 'Tiếng Việt' }).first().click();
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', 'vi');
  await page.goto('/dev/design-system');
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
});

for (const os of ['light', 'dark'] as const) {
  test('first paint, hydration and live choices on ' + os, async ({ page, context, baseURL }) => {
    const colors = { light: 'rgb(247, 250, 252)', dark: 'rgb(15, 23, 42)' };
    const other = os === 'dark' ? 'light' : 'dark';
    await page.emulateMedia({ colorScheme: os });
    const violations: string[] = [];
    page.on('console', (msg) => {
      if (/hydration|content.security.policy|refused to/i.test(msg.text()))
        violations.push(msg.text());
    });
    for (const mode of ['system', 'light', 'dark'] as const) {
      await context.addCookies([{ url: baseURL ?? '', name: 'ds_appearance', value: mode }]);
      let release = () => {};
      const hold = new Promise<void>((resolve) => {
        release = resolve;
      });
      await page.route('**/*.js*', async (route) => {
        await hold;
        await route.continue();
      });
      await page.goto('/en/dev/design-system', { waitUntil: 'commit' });
      const root = page.locator('html');
      const initial = colors[mode === 'system' ? os : mode];
      try {
        await expect(root).toHaveAttribute('data-mode', mode);
        await expect(root).toHaveCSS('background-color', initial);
        await page.evaluate(() => {
          const frames: string[] = [];
          const read = () => {
            frames.push(getComputedStyle(document.documentElement).backgroundColor);
            if (frames.length < 180) requestAnimationFrame(read);
          };
          Object.assign(window, { frames002: frames });
          read();
        });
      } finally {
        release();
      }
      await page.waitForLoadState('networkidle');
      await page.unroute('**/*.js*');
      await expect(
        page.locator('header').getByRole('radio', { name: new RegExp('^' + mode, 'i') }),
      ).toBeChecked();
      expect(
        await page.evaluate(() => Array.from(new Set(Reflect.get(window, 'frames002')))),
      ).toEqual([initial]);
      await page.emulateMedia({ colorScheme: other });
      await expect(root).toHaveCSS('background-color', colors[mode === 'system' ? other : mode]);
      await page.emulateMedia({ colorScheme: os });
      await expect(root).toHaveCSS('background-color', initial);
    }
    await page.locator('header').getByRole('radio', { name: /Light/ }).check();
    await page.reload();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'light');
    await page.getByRole('link', { name: 'Tiếng Việt' }).click();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'light');
    await page
      .locator('header')
      .getByRole('radio', { name: /Hệ thống/ })
      .check();
    await expect(page.locator('html')).toHaveAttribute('data-mode', 'system');
    expect(violations).toEqual([]);
  });
}
test('history and cookie expiry keep the current appearance', async ({
  page,
  context,
  baseURL,
}) => {
  const light = 'rgb(247, 250, 252)';
  const dark = 'rgb(15, 23, 42)';
  const root = page.locator('html');
  const header = page.locator('header');
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/en/dev/design-system');
  await header.getByRole('radio', { name: 'Dark', exact: true }).check();
  await page.getByRole('link', { name: 'Tiếng Việt' }).click();
  await expect(page).toHaveURL(/\/vi\/dev\/design-system/);
  await expect(root).toHaveCSS('background-color', dark);
  await header.getByRole('radio', { name: 'Sáng', exact: true }).check();
  // The newest choice wins over the earlier page's history entry in both directions.
  await page.goBack();
  await expect(page).toHaveURL(/\/en\/dev\/design-system/);
  await expect(root).toHaveCSS('background-color', light);
  await expect(header.getByRole('radio', { name: 'Light', exact: true })).toBeChecked();
  await page.goForward();
  await expect(root).toHaveCSS('background-color', light);
  await expect(header.getByRole('radio', { name: 'Sáng', exact: true })).toBeChecked();
  // An expired preference falls back to System on the next server render.
  await context.clearCookies({ name: 'ds_appearance' });
  await context.addCookies([
    {
      url: baseURL ?? '',
      name: 'ds_appearance',
      value: 'dark',
      expires: Math.floor(Date.now() / 1000) + 2,
    },
  ]);
  await page.reload();
  await expect(root).toHaveAttribute('data-mode', 'dark');
  await page.waitForTimeout(2500);
  await page.reload();
  await expect(root).toHaveAttribute('data-mode', 'system');
  await expect(root).toHaveCSS('background-color', light);
});
test('storage failure leaves appearance usable on the page', async ({ page }) => {
  await page.addInitScript(() =>
    Object.defineProperty(document, 'cookie', {
      set() {
        throw Error('blocked');
      },
    }),
  );
  await page.goto('/en/dev/design-system');
  await page.locator('header').getByRole('radio', { name: 'Dark', exact: true }).check();
  await expect(page.locator('html')).toHaveAttribute('data-mode', 'dark');
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-mode', 'system');
});

test('primitives have usable states, actions and cues', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/en/dev/design-system#components');
  await expect(page.locator('.number')).toHaveText(['01', '02', '03']);
  const group = page.locator('[aria-labelledby="components"]');
  const action = group.getByRole('button', { name: 'Show status message' });
  await expect(action).toBeVisible();
  await action.focus();
  await expect(action).toHaveCSS('outline-style', 'solid');
  await expect(action).toHaveCSS('transition-duration', '0s');
  expect((await action.boundingBox())?.height).toBeGreaterThanOrEqual(44);
  await page.keyboard.press('Enter');
  await expect(group.getByRole('status')).toContainText('Message shown');
  await group.getByRole('button', { name: 'Reset' }).click();
  await expect(group.getByRole('status')).toBeEmpty();
  await expect(group.getByRole('button', { name: 'Unavailable' })).toBeDisabled();
  for (const label of ['Error', 'Warning', 'Success'])
    await expect(group.getByText(label, { exact: true })).toBeVisible();
  await expect(page.getByRole('main')).toHaveCount(1);
});

test('skip, section, return, menu focus and resize', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/en/dev/design-system');
  const nav = page.getByRole('navigation', { name: 'Sections' });
  await page.keyboard.press('Tab');
  await expect(page.getByRole('link', { name: 'Skip to content' })).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('main')).toBeFocused();
  await nav.getByText('Components').click();
  await expect(page.locator('#components')).toBeFocused();
  await expect(nav.getByText('Components')).toHaveAttribute('aria-current', 'location');
  await page.getByRole('link', { name: 'Back to top' }).click();
  await expect(page.locator('#top')).toBeFocused();
  await page.setViewportSize({ width: 320, height: 760 });
  const menu = page.getByRole('button', { name: /menu/i });
  await menu.focus();
  await page.keyboard.press('Space');
  await expect(menu).toHaveAttribute('aria-expanded', 'true');
  await page.keyboard.press('Tab');
  await expect(nav.getByText('Typography')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(menu).toBeFocused();
  await expect(nav).toBeHidden();
  await menu.click();
  await nav.getByText('Color').click();
  await expect(nav).toBeHidden();
  await expect(page.locator('#color')).toBeFocused();
  await menu.click();
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(nav).toBeVisible();
  await expect(menu).toBeHidden();
  await expect(nav.getByText('Typography')).toBeFocused();
  await page.goto('/vi/dev/design-system#missing');
  await expect(page.getByRole('navigation', { name: 'Các mục' })).toBeVisible();
  expect(await page.evaluate(() => window.scrollY)).toBe(0);
});

test('showcase inventory tracks real roles and survives an API outage', async ({
  page,
  request,
}) => {
  test.setTimeout(90000);
  await page.goto('/en/dev/design-system');
  await expect(page.locator('[data-swatch]')).toHaveCount(18);
  for (const mode of ['Dark', 'Light']) {
    await page.locator('header').getByRole('radio', { name: mode, exact: true }).check();
    for (const swatch of await page.locator('[data-swatch]').all()) {
      const color = await swatch.evaluate((el) => getComputedStyle(el).backgroundColor);
      const hex =
        '#' +
        (color.match(/\d+/g) ?? []).map((n) => Number(n).toString(16).padStart(2, '0')).join('');
      await expect(swatch.locator('..').locator('code')).toHaveText(hex.toUpperCase());
    }
  }
  await expect(page.locator('[data-type]')).toHaveCount(8);
  await expect(page.getByText(/Escape/)).toBeVisible();
  await expect(page.getByText(/reduced motion/i)).toBeVisible();
  expect((await request.get('/api/v1/health/ready')).status()).toBe(200);
  try {
    compose('stop', 'api');
    expect((await request.get('/api/v1/health/ready')).ok()).toBe(false);
    for (const lang of ['vi', 'en']) {
      const res = await page.goto('/' + lang + '/dev/design-system');
      expect(res?.status()).toBe(200);
      await expect(page.locator('meta[name="robots"]').first()).toHaveAttribute(
        'content',
        /noindex/,
      );
      await expect(page.locator('[data-type]')).toHaveCount(8);
      await page.getByRole('button', { name: /Show status message|Hiện thông báo/ }).click();
      await expect(page.getByRole('status')).not.toBeEmpty();
    }
  } finally {
    compose('start', 'api');
    await expect
      .poll(async () => (await request.get('/api/v1/health/ready')).status(), { timeout: 30000 })
      .toBe(200);
  }
});

async function checkAxe(page: Page) {
  const scan = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze();
  expect(scan.violations.map((v) => [v.id, v.nodes.map((n) => n.target)])).toEqual([]);
}
async function noOverflow(page: Page) {
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    ),
  ).toBe(0);
}
test.describe('bilingual reflow', () => {
  test.use({ hasTouch: true });
  for (const locale of ['en', 'vi'])
    for (const scheme of ['light', 'dark'] as const) {
      test(locale + ' ' + scheme, async ({ page }) => {
        test.setTimeout(90000);
        await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' });
        for (const width of [320, 390, 768, 1024, 1440]) {
          await page.setViewportSize({ width, height: 844 });
          await page.goto('/' + locale + '/dev/design-system');
          await page.evaluate(() => document.fonts.ready);
          await noOverflow(page);
          if (width === 390 || width === 1440) await checkAxe(page);
          const menu = page.locator('.menu');
          if (await menu.isVisible()) {
            await menu.tap();
            await noOverflow(page);
            if (width === 390) await checkAxe(page);
          }
          await page.locator('nav [href="#components"]').tap();
          await expect(page.locator('#components')).toBeFocused();
          if (await menu.isVisible()) await menu.tap();
          await page.locator('.languages a:not([aria-current])').tap();
          await expect(page.locator('html')).toHaveAttribute('lang', locale === 'vi' ? 'en' : 'vi');
          await expect(page.locator('#components')).toBeFocused();
          await noOverflow(page);
        }
      });
    }
});

test('forced colors, long content, enlarged text and blocked fonts', async ({ page }) => {
  const fontRequests: string[] = [];
  await page.route('**/*.{woff,woff2,ttf,otf}*', (r) => {
    fontRequests.push(r.request().url());
    return r.abort();
  });
  await page.emulateMedia({ forcedColors: 'active', reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 320, height: 800 });
  await page.goto('/vi/dev/design-system');
  await page.evaluate(() => {
    document.documentElement.style.fontSize = '200%';
    const code = document.querySelector('main [data-type=code]');
    if (code) code.textContent = 'Nguyễn'.repeat(60);
  });
  await page.keyboard.press('Tab');
  await expect(page.locator('.skip')).toBeFocused();
  await page.keyboard.press('Tab');
  const menu = page.locator('.menu');
  await expect(menu).toBeFocused();
  await expect(menu).toHaveCSS('outline-style', 'solid');
  await menu.click();
  await noOverflow(page);
  await page.keyboard.press('Escape');
  await noOverflow(page);
  await expect(page.locator('.palette code').first()).toHaveText('#F7FAFC');
  const menuMotion = await menu
    .locator('span')
    .evaluate((el) => getComputedStyle(el).transitionDuration);
  expect(menuMotion).toBe('0s');
  expect(fontRequests).toEqual([]);
});

test('target size, stable menu and synchronized palette controls', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await page.goto('/vi/dev/design-system');
  await page.evaluate(() => document.fonts.ready);
  const menu = page.locator('.menu');
  const initial = await menu.boundingBox();
  await menu.click();
  expect.soft((await menu.boundingBox())?.y).toBe(initial?.y);
  expect
    .soft((await page.locator('.examples .text-link').boundingBox())?.height)
    .toBeGreaterThanOrEqual(44);
  await menu.click();
  await expect(menu).toHaveAttribute('aria-expanded', 'false');
  await page.setViewportSize({ width: 1056, height: 800 });
  expect.soft((await page.locator('header').boundingBox())?.height).toBeLessThan(110);
  const palette = page.locator('[aria-labelledby=color]');
  await palette.getByRole('radio', { name: 'Tối', exact: true }).check({ timeout: 2500 });
  if (await menu.isVisible()) await menu.click();
  await expect(
    page.locator('header').getByRole('radio', { name: 'Tối', exact: true }),
  ).toBeChecked();
});

async function stateContrast(locator: import('@playwright/test').Locator) {
  const values = await locator.evaluate((el) => {
    function luminance(rgb: string) {
      const channels = (rgb.match(/[\d.]+/g) ?? [])
        .map((s) => Number(s) / 255)
        .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
      return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
    }
    function ratio(a: string, b: string) {
      const x = luminance(a),
        y = luminance(b);
      return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
    }
    function bg(node: Element | null): string {
      if (!node) throw Error('No opaque background');
      const color = getComputedStyle(node).backgroundColor;
      return color === 'rgba(0, 0, 0, 0)' ? bg(node.parentElement) : color;
    }
    const style = getComputedStyle(el);
    const outer = bg(el.parentElement);
    return {
      text: ratio(style.color, bg(el)),
      edge: style.borderTopStyle === 'none' ? null : ratio(style.borderTopColor, outer),
      ring: style.outlineStyle === 'none' ? null : ratio(style.outlineColor, outer),
    };
  });
  expect(values.text).toBeGreaterThanOrEqual(4.5);
  if (values.edge !== null) expect(values.edge).toBeGreaterThanOrEqual(3);
  if (values.ring !== null) expect(values.ring).toBeGreaterThanOrEqual(3);
}
for (const scheme of ['light', 'dark'] as const) {
  test('interactive pairs and Vietnamese glyphs in ' + scheme, async ({ page }) => {
    test.setTimeout(90000);
    await page.emulateMedia({ colorScheme: scheme });
    await page.goto('/vi/dev/design-system#typography');
    await page.evaluate(() => document.fonts.ready);
    for (const control of await page
      .locator(
        'header nav a,.languages a,.appearance label,.action,.text-link,summary,.feedback strong',
      )
      .all()) {
      await stateContrast(control);
      if ((await control.isDisabled()) || (await control.evaluate((e) => e.tagName === 'STRONG')))
        continue;
      await control.hover();
      await stateContrast(control);
      await page.mouse.down();
      await stateContrast(control);
      await page.mouse.move(0, 0);
      await page.mouse.up();
      await page.keyboard.press('Tab');
      if (await control.evaluate((e) => e.tagName === 'LABEL'))
        await control.locator('input').focus();
      else await control.focus();
      await expect(control).toHaveCSS('outline-style', 'solid');
      await stateContrast(control);
    }
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('DOM.enable');
    await cdp.send('CSS.enable');
    await page.locator('[data-type]').evaluateAll((els) => {
      for (const el of els)
        el.textContent = ['NFC', 'NFD']
          .map((form) => 'Tiếng Việt · Nguyễn · kỹ thuật · HƯỚNG DẪN'.normalize(form))
          .join(' ');
    });
    await page.evaluate(() => document.fonts.ready);
    const { root } = await cdp.send('DOM.getDocument');
    const { nodeIds } = await cdp.send('DOM.querySelectorAll', {
      nodeId: root.nodeId,
      selector: '[data-type]',
    });
    expect(nodeIds).toHaveLength(8);
    for (const nodeId of nodeIds) {
      const { fonts } = await cdp.send('CSS.getPlatformFontsForNode', { nodeId });
      // One platform face per specimen: no web fonts and no per-glyph fallback.
      expect(fonts).toHaveLength(1);
      expect(fonts[0].isCustomFont).toBe(false);
    }
    await cdp.detach();
  });
}

test('contrast and overflow probes reject a broken state', async ({ page }) => {
  await page.goto('/en/dev/design-system');
  const link = page.locator('.examples .text-link');
  await link.evaluate((el) => {
    el.style.color = 'var(--ds-canvas)';
    el.style.minWidth = '200vw';
  });
  await expect(stateContrast(link)).rejects.toThrow();
  await expect(noOverflow(page)).rejects.toThrow();
});
