// T086 [V:H] (Feature 004, SC-009, SC-010): axe (WCAG 2.2 AA) and reflow on every workspace page
// and state, in EN and VI, Light and Dark, at 320, 768 and 1,280 px. T041 (Feature 005, SC-006)
// adds the content pages and states.
import { readFileSync } from 'node:fs';

import AxeBuilder from '@axe-core/playwright';
import { expect, test, type BrowserContext, type Page } from '@playwright/test';

import {
  enabled,
  freshCode,
  freshOwner,
  PASSWORD,
  resetThrottles,
  USERNAME,
} from './owner-support.ts';
import { noOverflow } from './support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
test.describe.configure({ mode: 'serial', timeout: 300_000 });

const WIDTHS = [320, 768, 1280];
const SCHEMES = ['light', 'dark'] as const;
const LANGS = ['en', 'vi'] as const;

const TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

/**
 * checkAxe (support.ts) at the sweep's scroll position, with one exception for target-size: a
 * target that the viewport edge cuts off is scrolled fully into view and measured again, and it
 * counts only if it still fails there. axe reads the cut-off part as obscured, which is an artefact
 * of where the page happens to be scrolled, not of the layout. A target too small or crowded by a
 * neighbour fails in full view too. Every other rule is unchanged.
 */
async function checkAxe(page: Page) {
  const scan = await new AxeBuilder({ page }).withTags(TAGS).analyze();
  const violations: [string, unknown[]][] = [];
  for (const v of scan.violations) {
    const nodes: unknown[] = [];
    for (const n of v.nodes) {
      const selector = n.target.join(' ');
      const cut =
        v.id === 'target-size' &&
        (await page.locator(selector).evaluate((el) => {
          const r = el.getBoundingClientRect();
          return r.top < 0 || r.bottom > window.innerHeight;
        }));
      if (!cut) {
        nodes.push(n.target);
        continue;
      }
      const y = await page.evaluate(() => window.scrollY);
      await page.locator(selector).evaluate((el) => el.scrollIntoView({ block: 'center' }));
      const again = await new AxeBuilder({ page })
        .withRules(['target-size'])
        .include(selector)
        .analyze();
      await page.evaluate((top) => window.scrollTo(0, top), y);
      if (again.violations.length) nodes.push(n.target);
      else {
        // Every node the exception clears is listed, for the acceptance record.
        const box = await page.locator(selector).evaluate((el) => {
          const r = el.getBoundingClientRect();
          return `${r.width.toFixed(1)}x${r.height.toFixed(1)}`;
        });
        const cut = n.any
          .concat(n.all, n.none)
          .map((c) => JSON.stringify(c.data))
          .join(' ');
        console.log(
          `T041-CLEARED ${JSON.stringify({ selector, url: page.url(), lang: await page.locator('html').getAttribute('lang'), width: page.viewportSize()?.width, inView: box, before: cut })}`,
        );
      }
    }
    if (nodes.length) violations.push([v.id, nodes]);
  }
  expect(violations).toEqual([]);
}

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
    // 005 (T033, C2): with the bottom bar, the header Menu is hidden; the bar's More is the sheet.
    await page.locator('.ws-bottombar .ws-more > summary').click();
    await checkAxe(page);
    await ctx.close();
  });

  // T041 (Feature 005, SC-006): every new content page and state, same sweep. Reads the seeded
  // fixtures (E2E_SEED_FIXTURES=1 or a prior seed) for item and media ids.
  test(`${lang}: content pages (005)`, async ({ browser, baseURL }) => {
    test.setTimeout(1_200_000);
    resetThrottles();
    const ctx = await browser.newContext();
    await language(ctx, baseURL!, lang);
    const page = await ctx.newPage();
    await page.goto('/workspace/sign-in');
    await signInPassword(page);
    await page.locator('#code').fill(await freshCode(key));
    await page.locator('main form button[type=submit]').click();
    await expect(page).toHaveURL(/\/workspace$/);

    const first = async (api: string) => {
      const r = await page.request.get(`/api/v1/owner/${api}`);
      expect(r.status(), api).toBe(200);
      const body = (await r.json()) as
        { id: string }[] | { items: { id: string; kind?: string }[] };
      const list = Array.isArray(body) ? body : body.items;
      expect(list.length, `${api} has items (seed the fixtures first)`).toBeGreaterThan(0);
      return list;
    };
    const project = (await first('projects'))[0]!.id;
    const ids = {
      experience: (await first('experiences'))[0]!.id,
      education: (await first('education'))[0]!.id,
      skills: (await first('skill-groups'))[0]!.id,
      social: (await first('social-profiles'))[0]!.id,
    };
    const media = (await first('media')) as { id: string; kind?: string }[];
    const image = media.find((m) => m.kind === 'image')!.id;
    const pdf = media.find((m) => m.kind === 'document')!.id;

    for (const path of [
      '/workspace/portfolio',
      '/workspace/portfolio/projects',
      '/workspace/portfolio/projects/new',
      `/workspace/portfolio/projects/${project}`,
      `/workspace/portfolio/projects/${project}?m=published`,
      '/workspace/portfolio/experience',
      `/workspace/portfolio/experience/${ids.experience}`,
      '/workspace/portfolio/education',
      `/workspace/portfolio/education/${ids.education}`,
      '/workspace/portfolio/skills',
      `/workspace/portfolio/skills/${ids.skills}`,
      // The social list lives on Contact (`/portfolio/social` redirects there), swept below.
      `/workspace/portfolio/social/${ids.social}`,
      '/workspace/portfolio/profile',
      '/workspace/portfolio/contact',
      '/workspace/portfolio/resume',
      `/workspace/preview/projects/${project}`,
      '/workspace/preview/profile',
      '/workspace/media',
      '/workspace/media?m=deleted',
      '/workspace/media?pick=portraitId&return=%2Fworkspace%2Fportfolio%2Fprofile',
      `/workspace/media/${image}`,
      `/workspace/media/${image}?m=in-use#delete`,
      `/workspace/media/${pdf}`,
      '/workspace/settings/security?group=content',
    ]) {
      await visit(page, path);
    }

    // Open states: the picker dialog, a refused publish with its problem list, the delete confirm.
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.emulateMedia({ colorScheme: 'light', reducedMotion: 'reduce' });
    await page.goto('/workspace/portfolio/profile');
    const choose = page.locator('a[href*="pick=portraitId"]').first();
    await choose.click();
    await expect(page.getByRole('dialog')).toBeVisible();
    await sweep(page, 'picker dialog');
    await page.keyboard.press('Escape');

    // A draft missing its Vietnamese summary, made through the API (same in either UI language).
    const csrf = (
      (await (await page.request.get('/api/v1/auth/session')).json()) as {
        csrfToken: string;
      }
    ).csrfToken;
    const headers = { Origin: new URL(page.url()).origin, 'X-CSRF-Token': csrf };
    const made = await page.request.post('/api/v1/owner/projects', {
      headers,
      data: {
        version: 0,
        slug: `a11y-${lang}-${Date.now().toString(36)}`,
        titleEn: 'A11y draft',
        titleVi: 'Bản nháp a11y',
        summaryEn: 'Incomplete on purpose.',
        roleEn: 'Tester',
        roleVi: 'Kiểm thử',
        startMonth: '2025-01',
        omittedLocales: [],
        links: [],
        skillIds: [],
      },
    });
    expect(made.status(), await made.text()).toBe(201);
    const draft = ((await made.json()) as { id: string }).id;
    await page.goto(`/workspace/portfolio/projects/${draft}`);
    await page.locator('input[type=radio][name="visibility"][value="public"]').check();
    await page.locator('.adm-publish-primary').click();
    await expect(page.locator('.adm-summary[role=alert]')).toBeVisible();
    await sweep(page, 'publish refused');

    // The delete confirm needs a file nothing uses; the fixtures are all in use, so one is uploaded.
    const upload = await page.request.post('/api/v1/owner/media', {
      headers,
      multipart: {
        rights: 'E2E fixture (synthetic)',
        file: {
          name: `a11y-${lang}.webp`,
          mimeType: 'image/webp',
          buffer: readFileSync(
            new URL('../../apps/api/tests/fixtures/media/accepted/pixel.webp', import.meta.url),
          ),
        },
      },
    });
    expect(upload.status(), await upload.text()).toBe(201);
    const unused = ((await upload.json()) as { id: string }).id;
    await page.goto(`/workspace/media/${unused}`);
    await page.locator('details.ws-confirm > summary').last().click();
    await sweep(page, 'delete confirm');
    await ctx.close();
  });

  // WCAG 2.5.3: a picker tile's accessible name is its visible text with the action word
  // ("Use"/"Dùng") in front, separated by spaces: never "Usea11y.webp" or "a11y.webpNo alt text".
  test(`${lang}: picker tiles are named by their visible text`, async ({ browser, baseURL }) => {
    test.setTimeout(300_000);
    resetThrottles();
    const ctx = await browser.newContext();
    await language(ctx, baseURL!, lang);
    const page = await ctx.newPage();
    await page.goto('/workspace/sign-in');
    await signInPassword(page);
    await page.locator('#code').fill(await freshCode(key));
    await page.locator('main form button[type=submit]').click();
    await expect(page).toHaveURL(/\/workspace$/);

    const use = lang === 'en' ? 'Use' : 'Dùng';
    const noAlt = lang === 'en' ? 'No alt text' : 'Chưa có văn bản thay thế';
    const withAlt = 'screenshot-dashboard.png'; // a fixture image with alt text in both languages
    const bare = `names-${lang}-${Date.now().toString(36)}.webp`; // uploaded without alt text
    const csrf = (
      (await (await page.request.get('/api/v1/auth/session')).json()) as { csrfToken: string }
    ).csrfToken;
    const headers = { Origin: new URL(page.url()).origin, 'X-CSRF-Token': csrf };
    const upload = await page.request.post('/api/v1/owner/media', {
      headers,
      multipart: {
        rights: 'E2E fixture (synthetic)',
        file: {
          name: bare,
          mimeType: 'image/webp',
          buffer: readFileSync(
            new URL('../../apps/api/tests/fixtures/media/accepted/pixel.webp', import.meta.url),
          ),
        },
      },
    });
    expect(upload.status(), await upload.text()).toBe(201);
    const bareId = ((await upload.json()) as { id: string }).id;

    // The library in pick mode (the no-JavaScript picker): tiles are links.
    await page.goto(
      `/workspace/media?pick=portraitId&return=${encodeURIComponent('/workspace/portfolio/profile')}`,
    );
    await expect(page.locator('a.med-tile', { hasText: bare })).toHaveAccessibleName(
      `${use} ${bare} ${noAlt}`,
    );
    await expect(page.locator('a.med-tile', { hasText: withAlt })).toHaveAccessibleName(
      `${use} ${withAlt}`,
    );

    // The picker dialog in the profile editor: tiles are buttons.
    await page.goto('/workspace/portfolio/profile');
    await page.locator('a[href*="pick=portraitId"]').first().click();
    const dialog = page.getByRole('dialog');
    await expect(dialog).toBeVisible();
    await expect(dialog.locator('button', { hasText: bare })).toHaveAccessibleName(
      `${use} ${bare} ${noAlt}`,
    );
    await expect(dialog.locator('button', { hasText: withAlt })).toHaveAccessibleName(
      `${use} ${withAlt}`,
    );
    await page.keyboard.press('Escape');

    // Leave nothing behind: the upload is an unused draft.
    expect((await page.request.delete(`/api/v1/owner/media/${bareId}`, { headers })).status()).toBe(
      204,
    );
    await ctx.close();
  });
}
