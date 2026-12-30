import { readFileSync } from 'node:fs';

import { expect, chromium, test as base, type Page } from '@playwright/test';

import { seedFixtures } from './content-support.ts';
import {
  clearEvents,
  enroll,
  freshOwner,
  pinContentTimes,
  pinTimes,
  resetThrottles,
  signInPassword,
} from './owner-support.ts';
import { forceRepaint, isProd } from './support.ts';

// Feature 005 T042: visual references for the new workspace pages and states (design §11):
// 16 pages + 7 states × EN/VI × Light/Dark × 320/768/1280. The 004 references keep their own
// 390/1440 profile (workspace-visual.spec.ts); this file follows the same screenshot profile
// (pinned amd64 image, Chromium 161.0.8219.4 r1260, fonts.conf, threshold 0, zero pixels).
// Two passes, as T087:
// 1. `CMS_VISUAL_SETUP=1` on the host: resets the e2e owner and the content, seeds the fixtures,
//    adds the three state projects, pins every time to 3 days ago, saves the browser state.
// 2. `CMS_VISUAL=1` in the pinned container: only reads pages; the states that need an action
//    (refused publish, conflict, refused upload, picker) never write anything.
// Start pass 2 within 1 hour of pass 1 (the session's idle limit); dates read "3 days ago" for
// 12 hours.
// The 004 screenshot-only style, plus one rule for this suite: the editor action bar is sticky to
// the viewport end, and stuck there its wrapped second line (320 px) sat on a fractional y that
// the layer snapped 1 px up or down between runs (T042 record). Captured in place, at the end of
// its form, it is stable and covers nothing. Its stuck placement is checked functionally instead
// (workspace-portfolio.spec.ts).
const SCREENSHOT_CSS =
  readFileSync(new URL('./workspace-visual.css', import.meta.url), 'utf8') +
  '\n.ds .adm-actionbar { position: static; }\n' +
  // At 320 px the picker dialog scrolls, and the edge of Chromium's composited scroller came out
  // at alpha 254 or 255 depending on the run (T042 note in acceptance.md). Scrolling is checked
  // functionally in workspace-media.spec.ts.
  '.ds .adm-dialog { overflow: clip; }\n';
const STATE = process.env.CMS_VISUAL_STATE ?? 'test-results/cms-visual-state.json';
const setup = process.env.CMS_VISUAL_SETUP === '1';
const visual = process.env.CMS_VISUAL === '1';
/** The state projects made by the setup pass (fixed slugs, so pass 2 finds them). */
const SLUG = { omitted: 'vis-omitted', draft: 'vis-draft', scheduled: 'vis-scheduled' };
/** A fixed future time, so the scheduled panel reads the same on every run. */
const SCHEDULED_AT = '2030-01-01T09:00:00.000Z';

const test = base.extend({
  context: async ({ baseURL }, use) => {
    const browser = await chromium.launch({
      args: ['--disable-dev-shm-usage', '--no-zygote', '--single-process'],
    });
    try {
      expect(browser.version()).toBe('161.0.8219.4');
      await use(
        await browser.newContext({
          baseURL,
          deviceScaleFactor: 1,
          locale: 'en-US',
          timezoneId: 'UTC',
          reducedMotion: 'reduce',
          storageState: STATE,
        }),
      );
    } finally {
      await browser.close();
    }
  },
});

async function ownerApi(page: Page) {
  const csrf = (
    (await (await page.request.get('/api/v1/auth/session')).json()) as {
      csrfToken: string;
    }
  ).csrfToken;
  const headers = { Origin: new URL(page.url()).origin, 'X-CSRF-Token': csrf };
  return {
    get: async <T>(path: string): Promise<T> => {
      const r = await page.request.get(`/api/v1${path}`);
      expect(r.status(), path).toBe(200);
      return (await r.json()) as T;
    },
    post: async (path: string, data: unknown) => {
      const r = await page.request.post(`/api/v1${path}`, { headers, data });
      expect(r.status(), `${path}: ${await r.text()}`).toBeLessThan(300);
      return (await r.json()) as { id: string; version: number };
    },
  };
}

const project = (slug: string, extra: Record<string, unknown> = {}) => ({
  version: 0,
  slug,
  titleEn: `Visual ${slug}`,
  titleVi: `Hình ${slug}`,
  summaryEn: 'A project for the visual references.',
  summaryVi: 'Một dự án cho ảnh tham chiếu.',
  roleEn: 'Engineer',
  roleVi: 'Kỹ sư',
  startMonth: '2024-01',
  omittedLocales: [],
  links: [],
  skillIds: [],
  ...extra,
});

base.describe('setup', () => {
  base.skip(!setup || isProd(process.env.E2E_BASE_URL), 'host setup pass only');
  base('owner, content, state projects and pinned times', async ({ page }) => {
    base.setTimeout(300_000);
    freshOwner();
    resetThrottles();
    clearEvents();
    seedFixtures();
    await page.goto('/workspace/sign-in');
    await signInPassword(page);
    await enroll(page);
    await page.goto('/workspace');
    const api = await ownerApi(page);
    // English only: the editor shows the omitted-language state.
    await api.post(
      '/owner/projects',
      project(SLUG.omitted, { titleVi: '', summaryVi: '', roleVi: '', omittedLocales: ['vi'] }),
    );
    // Missing its Vietnamese summary: publishing it is refused (validation summary).
    await api.post('/owner/projects', project(SLUG.draft, { summaryVi: '' }));
    // Complete, scheduled on a fixed future date (publish panel, scheduled).
    const s = await api.post('/owner/projects', project(SLUG.scheduled));
    await api.post(`/owner/projects/${s.id}/schedule`, {
      version: s.version,
      at: SCHEDULED_AT,
      visibility: 'public',
    });
    pinTimes();
    pinContentTimes();
    await page.context().storageState({ path: STATE });
  });
});

type Ids = Record<string, string>;
async function ids(page: Page): Promise<Ids> {
  const api = await ownerApi(page);
  const projects = await api.get<{ id: string; slug: string }[]>('/owner/projects');
  const bySlug = (s: string) => projects.find((p) => p.slug === s)!.id;
  const first = async (path: string) => (await api.get<{ id: string }[]>(path))[0]!.id;
  const media = (
    await api.get<{ items: { id: string; kind: string; usedBy?: unknown[] }[] }>('/owner/media')
  ).items;
  return {
    sample: bySlug('sample-platform'),
    omitted: bySlug(SLUG.omitted),
    draft: bySlug(SLUG.draft),
    scheduled: bySlug(SLUG.scheduled),
    experience: await first('/owner/experiences'),
    education: await first('/owner/education'),
    skills: await first('/owner/skill-groups'),
    image: media.find((m) => m.kind === 'image')!.id,
    pdf: media.find((m) => m.kind === 'document')!.id,
  };
}

/**
 * `crop`: the states are captured as the union of these elements' boxes (option B, T042 review),
 * each the whole region that differs plus its immediate context; pages are full-page captures.
 */
type Entry = {
  path: (i: Ids) => string;
  act?: (page: Page) => Promise<void>;
  crop?: string[];
  /** Masks for this entry when the page-wide one does not fit (see the picker). */
  mask?: string;
};
/** Below 64rem the publish panel is a collapsed <details> (§5.3): open it. */
async function openPanel(page: Page) {
  const panel = page.locator('details.adm-panel-details');
  // The panel is server-rendered open, and below 64rem PanelDetails closes it once hydrated.
  // Checking `open` before that effect ran saw "open", skipped the click, and the effect then
  // closed it before the screenshot (T042 final run). Wait for the settled state first.
  const wide = (page.viewportSize()?.width ?? 0) >= 1024;
  if (!wide) {
    await expect(panel).not.toHaveAttribute('open');
    await panel.locator('> summary').click();
  }
  await expect(panel).toHaveAttribute('open', '');
}
const editor = (key: string) => (i: Ids) => `/workspace/portfolio/projects/${i[key]}`;
const ENTRIES: Record<string, Entry> = {
  hub: { path: () => '/workspace/portfolio' },
  projects: { path: () => '/workspace/portfolio/projects' },
  'project-editor': { path: editor('sample') },
  'project-new': { path: () => '/workspace/portfolio/projects/new' },
  experience: { path: () => '/workspace/portfolio/experience' },
  'experience-editor': { path: (i) => `/workspace/portfolio/experience/${i.experience}` },
  education: { path: () => '/workspace/portfolio/education' },
  'education-editor': { path: (i) => `/workspace/portfolio/education/${i.education}` },
  skills: { path: () => '/workspace/portfolio/skills' },
  'skills-editor': { path: (i) => `/workspace/portfolio/skills/${i.skills}` },
  profile: { path: () => '/workspace/portfolio/profile' },
  contact: { path: () => '/workspace/portfolio/contact' },
  resume: { path: () => '/workspace/portfolio/resume' },
  preview: { path: (i) => `/workspace/preview/projects/${i.sample}` },
  'profile-preview': { path: () => '/workspace/preview/profile' },
  media: { path: () => '/workspace/media' },
  'media-image': { path: (i) => `/workspace/media/${i.image}` },
  'media-pdf': { path: (i) => `/workspace/media/${i.pdf}` },
  // Title, the language choice and the first field showing "Omitted in Vietnamese".
  'state-omitted-language': {
    path: editor('omitted'),
    crop: ['main h1', 'fieldset.pf-langs', '.adm-omitted'],
  },
  'state-validation-summary': {
    path: editor('draft'),
    // The whole publish panel, which holds the validation summary.
    crop: ['aside.adm-panel'],
    act: async (page) => {
      await openPanel(page);
      await page.locator('input[type=radio][name="visibility"][value="public"]').check();
      await page.locator('.adm-publish-primary').click();
      await expect(page.locator('.adm-summary[role=alert]')).toBeVisible();
    },
  },
  'state-changed-elsewhere': {
    path: editor('sample'),
    // Title, the conflict banner and the start of the form (the language choice).
    crop: ['main h1', '.adm-conflict', 'fieldset.pf-langs'],
    // A stale version on save: the API answers 409 and nothing is written.
    act: async (page) => {
      const version = page.locator('input[type=hidden][name="version"]').first();
      // `version` is a controlled field of a client form. Lowered before React hydrated the form,
      // hydration put the real version back (or the click landed before the form action
      // existed), the save succeeded and no conflict showed (T042 final run, under load). Wait
      // until React owns the field, lower it, and check it stuck.
      await expect
        .poll(() =>
          version.evaluate((el) => Object.keys(el).some((k) => k.startsWith('__reactFiber'))),
        )
        .toBe(true);
      const stale = await version.evaluate((el) => {
        const input = el as HTMLInputElement;
        input.value = String(Number(input.value) - 1);
        return input.value;
      });
      await expect(version).toHaveValue(stale);
      await page.locator('button[name="intent"][value="save"]:visible').first().click();
      await expect(page.locator('.adm-conflict[role=alert]')).toBeVisible();
    },
  },
  'state-upload-refused': {
    path: () => '/workspace/media',
    // The upload form (rights and drop zone) and the list with the refused row.
    crop: ['form:has(input[type=file])', '.adm-uploads'],
    // Not an image at all: refused before anything is stored.
    act: async (page) => {
      await page.locator('input[id$="-rights"]').first().fill('Visual reference (synthetic)');
      await page
        .locator('input[type=file]')
        .first()
        .setInputFiles({
          name: 'not-an-image.jpg',
          mimeType: 'image/jpeg',
          buffer: Buffer.from('x'),
        });
      await expect(page.locator('.adm-upload-row .adm-upload-bad')).toBeVisible();
    },
  },
  // The whole delete section, with its refusal and the list of uses.
  'state-delete-refused': {
    path: (i) => `/workspace/media/${i.image}?m=in-use#delete`,
    crop: ['section#delete'],
  },
  'state-picker-dialog': {
    path: editor('sample'),
    // The whole picker dialog.
    crop: ['dialog[open]'],
    // The modal covers the editor; the editor's masked times behind it would paint their boxes
    // over the dialog. The dialog itself shows no times.
    mask: 'dialog[open] time.ws-time',
    act: async (page) => {
      await page.locator('a[href*="pick="]').first().click();
      await expect(page.getByRole('dialog')).toBeVisible();
    },
  },
  // The whole publish panel, opened, showing the scheduled time.
  'state-scheduled': { path: editor('scheduled'), crop: ['aside.adm-panel'], act: openPanel },
};

test.describe('references', () => {
  test.skip(
    !visual || isProd(process.env.E2E_BASE_URL) || process.env.APP_ENV !== 'development',
    'Run in the pinned development visual environment after the setup pass',
  );
  const comparison = {
    animations: 'disabled',
    caret: 'hide',
    maxDiffPixels: 0,
    threshold: 0,
  } as const;
  let found: Ids | null = null;
  test.beforeAll(async () => {
    expect(process.platform).toBe('linux');
    expect(process.arch).toBe('x64');
    expect(process.env.PW_CHANNEL).toBeUndefined();
    expect(chromium.executablePath()).toContain('1260');
  });
  for (const [name, entry] of Object.entries(ENTRIES))
    for (const lang of ['en', 'vi'])
      for (const mode of ['light', 'dark'] as const)
        for (const width of [320, 768, 1280]) {
          const id = [name, lang, mode, width].join('-');
          test(id, async ({ page, context, baseURL }) => {
            await page.setViewportSize({ width, height: 900 });
            const url = `${baseURL}/workspace`;
            await context.addCookies([
              { url, name: 'ws_language', value: lang },
              { url, name: 'ds_appearance', value: mode },
            ]);
            if (!found) {
              await page.goto('/workspace');
              found = await ids(page);
            }
            const path = entry.path(found);
            const response = await page.goto(path, { waitUntil: 'networkidle' });
            expect(response?.status()).toBe(200);
            expect(new URL(page.url()).pathname).toBe(path.split(/[?#]/)[0]);
            // Screenshot-only style as a constructed sheet (the CSP refuses inline <style>).
            await page.evaluate((css) => {
              const sheet = new CSSStyleSheet();
              sheet.replaceSync(css);
              document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
            }, SCREENSHOT_CSS);
            await expect(page.locator('html')).toHaveAttribute('data-mode', mode);
            await expect(page.locator('html')).toHaveAttribute('lang', lang);
            if (entry.act) await entry.act(page);
            await expect
              .poll(() =>
                page
                  .locator('img')
                  .evaluateAll((imgs: HTMLImageElement[]) =>
                    imgs.every((i) => i.loading === 'lazy' || (i.complete && i.naturalWidth > 0)),
                  ),
              )
              .toBe(true);
            await page
              .locator('img')
              .evaluateAll((imgs: HTMLImageElement[]) =>
                Promise.all(imgs.filter((i) => i.complete).map((i) => i.decode())),
              );
            await page.evaluate(() => document.fonts.ready);
            await forceRepaint(page);
            // Top-of-page capture, as in 004 (an anchor such as #delete scrolls on load, and
            // sticky elements paint relative to the scroll position).
            await page.evaluate(() => window.scrollTo(0, 0));
            await forceRepaint(page);
            const clip = entry.crop
              ? await page.evaluate((selectors) => {
                  const boxes = selectors.map((sel) => {
                    const el = document.querySelector(sel);
                    if (!el) throw new Error(`crop: nothing matches ${sel}`);
                    return el.getBoundingClientRect();
                  });
                  const x = Math.floor(Math.min(...boxes.map((b) => b.left)) + window.scrollX);
                  const y = Math.floor(Math.min(...boxes.map((b) => b.top)) + window.scrollY);
                  const right = Math.ceil(Math.max(...boxes.map((b) => b.right)) + window.scrollX);
                  const bottom = Math.ceil(
                    Math.max(...boxes.map((b) => b.bottom)) + window.scrollY,
                  );
                  return { x, y, width: right - x, height: bottom - y };
                }, entry.crop)
              : undefined;
            await expect(page).toHaveScreenshot(id + '.png', {
              ...comparison,
              fullPage: true,
              ...(clip ? { clip } : {}),
              mask: [page.locator(entry.mask ?? 'time.ws-time')],
            });
          });
        }
});
