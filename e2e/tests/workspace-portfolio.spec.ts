// T034 [V:H] (Feature 005 US2): the owner's portfolio editor end to end. UNRUN: authored against the
// UI copy and the contracts (cms-api.md), not yet executed on a stack; expect selector tuning.
// QA review against the shipped UI (PublishPanel, ValidationSummary, PreviewPage, actions.ts):
// new items are private by default, so publish and schedule choose "Public" first; schedule
// times are in the panel's stated zone (the workspace zone cookie, else UTC), not the browser's;
// the preview link opens in the same tab.
// Runs only on an isolated stack with E2E_OWNER_RESET=1 (resets the e2e owner; the owner's own
// stacks are never touched). The stack's public site must read the API (T038).
//
// Covered: create a bilingual project · publish refused with the problem list · preview ·
// publish · conflict in two tabs · slug redirect · unsaved guard · scheduled publish appears ·
// a published item set private is gone from its public page within 60 s (FR-005).
import { expect, test, type Browser, type Page } from '@playwright/test';

import {
  PASSWORD,
  enabled,
  enroll,
  freshCode,
  freshOwner,
  resetThrottles,
  signInPassword,
} from './owner-support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
test.describe.configure({ mode: 'serial', timeout: 240_000 });

let key = '';
const run = Date.now().toString(36);
const slug = `e2e-${run}`;
/**
 * "Update" on a published item with no state or visibility change saves in place: no redirect
 * notice, the action bar reads "Saved <time>" (actions.ts, statusText).
 */
const SAVED_IN_PLACE = /^Saved \d/;
const renamed = `e2e-${run}-renamed`;
const scheduledSlug = `e2e-${run}-later`;
const draftSlug = `e2e-${run}-draft`;
let projectId = '';
let draftId = '';

test.beforeAll(async ({ browser }) => {
  test.setTimeout(150_000);
  freshOwner();
  resetThrottles();
  const p = await browser.newPage();
  await p.goto('/workspace/sign-in');
  await signInPassword(p);
  key = await enroll(p);
  await p.close();
});
test.beforeEach(() => resetThrottles());

async function signedIn(browser: Browser): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page, PASSWORD);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
  return page;
}

/** Fills the project form: both languages, so it can publish. */
async function fillProject(page: Page, slugValue: string, over: { summaryVi?: string } = {}) {
  await page.getByLabel('Title, English').fill(`E2E project ${run}`);
  await page.getByLabel('Title, Tiếng Việt').fill(`Dự án E2E ${run}`);
  await page.getByLabel('Summary, English').fill('A fictional project made by the e2e test.');
  await page
    .getByLabel('Summary, Tiếng Việt')
    .fill(over.summaryVi ?? 'Một dự án hư cấu do bài kiểm thử e2e tạo ra.');
  await page.getByLabel('Role, English').fill('Engineer');
  await page.getByLabel('Role, Tiếng Việt').fill('Kỹ sư');
  await page.getByLabel('Start month').fill('2024-01');
  await page.getByLabel('Slug', { exact: true }).fill(slugValue);
  // A public project page needs a case study (003): one context paragraph per language.
  await page.getByLabel('Context, English').fill('Why the project exists.');
  await page.getByLabel('Context, Tiếng Việt').fill('Vì sao dự án tồn tại.');
}

/** New items are private (DB default): choose Public before publishing or scheduling. */
async function choosePublic(page: Page) {
  await page.getByRole('radio', { name: /^Public/ }).check();
}

/** `ms` from now as the panel's date and time fields, in the zone the panel says it uses. */
async function panelTime(page: Page, ms: number) {
  const note = (await page.getByText(/^Times are in /).textContent()) ?? '';
  const named = /^Times are in (.+)\.$/.exec(note.trim())?.[1] ?? 'UTC';
  let zone = 'UTC';
  try {
    new Intl.DateTimeFormat('en-CA', { timeZone: named });
    zone = named;
  } catch {
    throw new Error(`unexpected zone note: ${note}`);
  }
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat('en-CA', {
      timeZone: zone,
      year: 'numeric',
      month: '2-digit',
      day: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
      hourCycle: 'h23',
    })
      .formatToParts(new Date(Date.now() + ms))
      .map((x) => [x.type, x.value]),
  );
  return {
    date: `${parts.year}-${parts.month}-${parts.day}`,
    time: `${parts.hour}:${parts.minute}`,
  };
}

const publicStatus = async (page: Page, path: string) =>
  (await page.request.get(path, { maxRedirects: 0 })).status();

test('create a bilingual project as a draft', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto('/workspace/portfolio/projects/new');
  await expect(page.getByRole('heading', { name: 'New project' })).toBeVisible();
  await fillProject(page, slug);
  await page.getByRole('button', { name: 'Save draft' }).click();
  await expect(page.getByText('Created. You can publish it from the panel.')).toBeVisible();
  projectId = page.url().split('/').pop()!.split('?')[0]!;
  expect(projectId).toMatch(/^[0-9a-f-]{36}$/);
  // A draft is not public.
  expect(await publicStatus(page, `/en/projects/${slug}`)).toBe(404);
  // It is in the list, with both languages.
  await page.goto('/workspace/portfolio/projects');
  await expect(page.getByRole('link', { name: `E2E project ${run}` })).toBeVisible();
});

test('publishing an incomplete project is refused with a problem list', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto('/workspace/portfolio/projects/new');
  await fillProject(page, draftSlug, { summaryVi: '' });
  await page.getByRole('button', { name: 'Save draft' }).click();
  await expect(page.getByText('Created. You can publish it from the panel.')).toBeVisible();
  draftId = page.url().split('/').pop()!.split('?')[0]!;
  await page.getByRole('button', { name: 'Publish', exact: true }).click();
  const refused = page.getByRole('alert').filter({ hasText: /Publishing refused/ });
  await expect(refused).toBeVisible();
  // The problem names the field and links to it.
  const link = refused.getByRole('link', { name: /summary/i }).first();
  await expect(link).toBeVisible();
  await link.click();
  await expect(page.getByLabel('Summary, Tiếng Việt')).toBeFocused();
  // Nothing went public.
  expect(await publicStatus(page, `/en/projects/${draftSlug}`)).toBe(404);
});

// C9: the refusal is an Alert at the top of the publish panel, "focused and announced". Below
// 64rem the panel is a collapsed <details> (§5.3); the refusal must still be shown and focused.
for (const width of [320, 1280]) {
  test(`at ${width} px the refused publish shows its summary and focuses it (C9)`, async ({
    browser,
  }) => {
    const page = await signedIn(browser);
    await page.setViewportSize({ width, height: 900 });
    await page.goto(`/workspace/portfolio/projects/${draftId}`, { waitUntil: 'networkidle' });
    const panel = page.locator('details.adm-panel-details');
    await expect
      .poll(async () => panel.evaluate((d: HTMLDetailsElement) => d.open))
      .toBe(width >= 1024);
    if (width < 1024) await panel.locator('> summary').click();
    await page.getByRole('button', { name: 'Publish', exact: true }).click();
    const refused = page.getByRole('alert').filter({ hasText: /Publishing refused/ });
    await expect(refused).toBeVisible();
    await expect(refused).toBeFocused();
  });
}

// The editor action bar is sticky to the viewport end (§5.3); the visual references capture it in
// place (T042), so its stuck placement is checked here.
test('at 320 px the action bar stays at the bottom of the screen mid-form', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.setViewportSize({ width: 320, height: 900 });
  await page.goto(`/workspace/portfolio/projects/${draftId}`, { waitUntil: 'networkidle' });
  const scroll = await page.evaluate(() => {
    const form = document.querySelector('form#pf-form, main form')!.getBoundingClientRect();
    const mid = window.scrollY + form.top + form.height / 2 - window.innerHeight / 2;
    window.scrollTo(0, mid);
    return { mid, max: document.documentElement.scrollHeight - window.innerHeight };
  });
  // Mid-form, well away from the end where the bar would rest in flow anyway.
  expect(scroll.mid).toBeGreaterThan(900);
  expect(scroll.max - scroll.mid).toBeGreaterThan(900);
  const bar = page.locator('.adm-actionbar');
  await expect(bar).toBeInViewport({ ratio: 1 });
  const box = (await bar.boundingBox())!;
  expect(Math.abs(box.y + box.height - 900)).toBeLessThanOrEqual(1);
  const save = bar.locator('button[name="intent"][value="save"]');
  await expect(save).toBeVisible();
  await save.click({ trial: true });
});

test('preview shows the draft under a "not public" bar', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto(`/workspace/portfolio/projects/${projectId}`);
  // The panel's Preview link opens in the same tab.
  await page.getByRole('link', { name: 'Preview', exact: true }).click();
  const view = page;
  await expect(view).toHaveURL(new RegExp(`/workspace/preview/projects/${projectId}`));
  await expect(view.getByText('Preview — not public')).toBeVisible();
  await expect(view.getByRole('heading', { level: 1, name: `E2E project ${run}` })).toBeVisible();
  await expect(view.getByText('Why the project exists.')).toBeVisible();
  // The other language, from the bar.
  await view.getByRole('link', { name: 'VI', exact: true }).click();
  await expect(view.getByRole('heading', { level: 1, name: `Dự án E2E ${run}` })).toBeVisible();
  // Never indexable, never public.
  expect(await publicStatus(page, `/en/projects/${slug}`)).toBe(404);
});

test('publish: the project appears on the public site', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto(`/workspace/portfolio/projects/${projectId}`);
  await choosePublic(page);
  await page.getByRole('button', { name: 'Publish', exact: true }).click();
  await expect(
    page.getByText('Published. It appears on the website within a minute.'),
  ).toBeVisible();
  // Cache 30 s plus the sweep: visible within 60 s.
  await expect
    .poll(() => publicStatus(page, `/en/projects/${slug}`), { timeout: 70_000, intervals: [3000] })
    .toBe(200);
  await page.goto(`/en/projects/${slug}`);
  await expect(page.getByRole('heading', { level: 1, name: `E2E project ${run}` })).toBeVisible();
  await page.goto(`/vi/projects/${slug}`);
  await expect(page.getByRole('heading', { level: 1, name: `Dự án E2E ${run}` })).toBeVisible();
});

test('two tabs: the second save is a conflict and keeps what was typed', async ({ browser }) => {
  const a = await signedIn(browser);
  const b = await a.context().newPage();
  await a.goto(`/workspace/portfolio/projects/${projectId}`);
  await b.goto(`/workspace/portfolio/projects/${projectId}`);
  await a.getByLabel('Role, English').fill('Tech lead');
  await a.getByRole('button', { name: 'Update' }).click();
  await expect(a.getByText(SAVED_IN_PLACE)).toBeVisible();
  await b.getByLabel('Role, English').fill('My unsaved role');
  await b.getByRole('button', { name: 'Update' }).click();
  await expect(b.getByText(/This was changed elsewhere at/)).toBeVisible();
  // Nothing typed is lost; reloading is the owner's choice.
  await expect(b.getByLabel('Role, English')).toHaveValue('My unsaved role');
  // "Reload latest" is an InlineConfirm (a <details> disclosure), not a plain button.
  const conflict = b.getByRole('alert').filter({ hasText: /This was changed elsewhere at/ });
  await expect(conflict.locator('summary', { hasText: 'Reload latest' })).toBeVisible();
  await expect(conflict.getByRole('link', { name: 'Keep editing' })).toBeVisible();
});

test('changing the slug keeps the old address redirecting', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto(`/workspace/portfolio/projects/${projectId}`);
  await page.getByLabel('Slug', { exact: true }).fill(renamed);
  await expect(page.getByText(/will redirect here permanently/)).toBeVisible();
  await page.getByRole('button', { name: 'Update' }).click();
  await expect(page.getByText(SAVED_IN_PLACE)).toBeVisible();
  await expect
    .poll(() => publicStatus(page, `/en/projects/${renamed}`), {
      timeout: 70_000,
      intervals: [3000],
    })
    .toBe(200);
  // The old address answers a permanent redirect to the new one, in both languages. The public
  // pages are cached for 30 s, so the first answer after a rename can still be the old page: the
  // redirect must hold within FR-005's 60 s window (exact status and Location).
  for (const locale of ['en', 'vi']) {
    await expect
      .poll(
        async () => {
          const r = await page.request.get(`/${locale}/projects/${slug}`, { maxRedirects: 0 });
          return `${r.status()} ${r.headers()['location'] ?? ''}`;
        },
        { timeout: 60_000, intervals: [3000] },
      )
      .toMatch(new RegExp(`^308 (https?://[^/]+)?/${locale}/projects/${renamed}$`));
  }
});

test('unsaved changes: leaving asks first, Stay keeps the page', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto(`/workspace/portfolio/projects/${projectId}`);
  await page.getByLabel('Summary, English').fill('Changed, not saved.');
  await expect(page.getByText('Unsaved changes')).toBeVisible();
  await page
    .getByRole('navigation', { name: 'Workspace navigation' })
    .getByRole('link', { name: 'Overview' })
    .click();
  await expect(page.getByText('You have unsaved changes.')).toBeVisible();
  await page.getByRole('button', { name: 'Stay' }).click();
  await expect(page).toHaveURL(new RegExp(`/projects/${projectId}`));
  await expect(page.getByLabel('Summary, English')).toHaveValue('Changed, not saved.');
  // Leaving without saving goes on.
  await page
    .getByRole('navigation', { name: 'Workspace navigation' })
    .getByRole('link', { name: 'Overview' })
    .click();
  await page.getByRole('button', { name: 'Leave without saving' }).click();
  await expect(page).toHaveURL(/\/workspace$/);
});

test('a scheduled project is public only after its time', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto('/workspace/portfolio/projects/new');
  await fillProject(page, scheduledSlug);
  await page.getByRole('button', { name: 'Save draft' }).click();
  await expect(page.getByText('Created. You can publish it from the panel.')).toBeVisible();
  await choosePublic(page);
  await page.getByRole('radio', { name: 'Schedule' }).check();
  // About 100 seconds ahead (the time field has minute steps, so 40-100 s after truncation), in
  // the zone the panel's note names.
  const when = await panelTime(page, 100_000);
  await page.getByLabel('Date').fill(when.date);
  await page.getByLabel('Time').fill(when.time);
  await page.getByRole('button', { name: 'Schedule', exact: true }).click();
  await expect(page.getByText('Scheduled.')).toBeVisible();
  expect(await publicStatus(page, `/en/projects/${scheduledSlug}`)).toBe(404);
  // The minute passes, the job (every 20 s) publishes, the cache (30 s) lets it through.
  await expect
    .poll(() => publicStatus(page, `/en/projects/${scheduledSlug}`), {
      timeout: 150_000,
      intervals: [5000],
    })
    .toBe(200);
  await page.goto('/workspace/portfolio/projects');
  await expect(page.getByText('Published').first()).toBeVisible();
});

test('setting a published project private removes it from the site within 60 s (FR-005)', async ({
  browser,
}) => {
  const page = await signedIn(browser);
  await page.goto(`/workspace/portfolio/projects/${projectId}`);
  await page.getByRole('radio', { name: /^Private/ }).check();
  await page.getByRole('button', { name: 'Update' }).click();
  // The publish panel's visible hint (each badge also carries hidden ", not on the website").
  await expect(
    page.getByText('Published but private: this item is not on the website.', { exact: true }),
  ).toBeVisible();
  const started = Date.now();
  await expect
    .poll(() => publicStatus(page, `/en/projects/${renamed}`), {
      timeout: 60_000,
      intervals: [2000],
    })
    .toBe(404);
  expect(Date.now() - started).toBeLessThan(60_000);
  // Its sitemap entry is gone as well.
  const sitemap = await (await page.request.get('/sitemap.xml')).text();
  expect(sitemap).not.toContain(renamed);
});
