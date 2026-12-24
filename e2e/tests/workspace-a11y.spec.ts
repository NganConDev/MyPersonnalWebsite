// T086 [V:H] (Feature 004, SC-009, SC-010): axe (WCAG 2.2 AA) and reflow on every workspace page
// and state, in EN and VI, Light and Dark, at 320, 768 and 1,280 px.
import { expect, test, type BrowserContext, type Page } from '@playwright/test';

import {
  enabled,
  freshCode,
  freshOwner,
  PASSWORD,
  resetThrottles,
  USERNAME,
} from './owner-support.ts';
import { checkAxe, noOverflow } from './support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
test.describe.configure({ mode: 'serial', timeout: 300_000 });

const WIDTHS = [320, 768, 1280];
const SCHEMES = ['light', 'dark'] as const;
const LANGS = ['en', 'vi'] as const;

async function language(ctx: BrowserContext, base: string, lang: 'en' | 'vi') {
  await ctx.addCookies([{ name: 'ws_language', value: lang, url: `${base}/workspace` }]);
}

/** Every width and scheme of the page as it stands (no reload: client state is kept). */
async function sweep(page: Page, label: string) {
  for (const scheme of SCHEMES) {
    await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' });
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 800 });
      await test.step(`${label} ${scheme} ${width}`, async () => {
        await noOverflow(page);
        // The phone bar is sticky: at the end of the page it sits in flow and covers nothing,
        // so target-size measures the targets themselves (focus stops above it through
        // scroll-padding; the rendered position elsewhere is a scroll artefact).
        await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
        await checkAxe(page);
      });
    }
  }
}

async function visit(page: Page, path: string, label = path) {
  await page.goto(path);
  await page.evaluate(() => document.fonts.ready);
  await sweep(page, label);
}

let key = '';

/** The password step by field id, so it works in either language. */
async function signInPassword(page: Page) {
  await page.locator('#username').fill(USERNAME);
  await page.locator('#password').fill(PASSWORD);
  await page.locator('main form button[type=submit]').click();
}

for (const lang of LANGS) {
  test(`${lang}: sign-in and enrollment states`, async ({ browser, baseURL }) => {
    freshOwner();
    resetThrottles();
    const ctx = await browser.newContext();
    await language(ctx, baseURL!, lang);
    const page = await ctx.newPage();
    await visit(page, '/workspace/sign-in', 'sign-in');
    await visit(page, '/workspace/sign-in?m=failed', 'sign-in failed');
    await visit(page, '/workspace/sign-in?m=rate&wait=2', 'sign-in rate');
    await page.goto('/workspace/sign-in');
    await signInPassword(page);
    await expect(page).toHaveURL(/\/workspace\/enroll$/);
    await sweep(page, 'enroll start');
    await page.locator('main form button[type=submit]').first().click();
    await expect(page.locator('.ws-key-value')).toBeVisible();
    key = (await page.locator('.ws-key-value').textContent())!.trim();
    await sweep(page, 'enroll key');
    await page.locator('#code').fill(await freshCode(key));
    await page.locator('main form button[type=submit]').last().click();
    await expect(page.locator('.ws-codes')).toBeVisible();
    await sweep(page, 'enroll codes');
    await ctx.close();

    // The code and recovery steps need a live challenge.
    const c2 = await browser.newContext();
    await language(c2, baseURL!, lang);
    const p2 = await c2.newPage();
    await p2.goto('/workspace/sign-in');
    await signInPassword(p2);
    await expect(p2).toHaveURL(/step=code/);
    await sweep(p2, 'code step');
    await visit(p2, '/workspace/sign-in?step=recovery', 'recovery step');
    await visit(p2, '/workspace/sign-in?step=code&m=failed', 'code failed');
    await c2.close();
  });

  test(`${lang}: workspace pages`, async ({ browser, baseURL }) => {
    resetThrottles();
    const ctx = await browser.newContext();
    await language(ctx, baseURL!, lang);
    const page = await ctx.newPage();
    await page.goto('/workspace/sign-in');
    await signInPassword(page);
    await page.locator('#code').fill(await freshCode(key));
    await page.locator('main form button[type=submit]').click();
    await expect(page).toHaveURL(/\/workspace$/);
    for (const path of [
      '/workspace',
      '/workspace/settings/account',
      '/workspace/settings/account?action=password',
      '/workspace/settings/account?m=passwordChanged&n=2',
      '/workspace/settings/sessions',
      '/workspace/settings/sessions?m=revokedOthers&n=1',
      '/workspace/settings/security',
      '/workspace/no-such-page',
    ]) {
      await visit(page, path);
    }
    // The open account menu and phone sheet are states too.
    await page.goto('/workspace');
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.locator('.ws-account > summary').click();
    await checkAxe(page);
    await page.setViewportSize({ width: 320, height: 800 });
    await page.goto('/workspace');
    await page.locator('.ws-sheet > summary').click();
    await checkAxe(page);
    await ctx.close();
  });
}
