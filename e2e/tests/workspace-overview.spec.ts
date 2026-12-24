// T064 [V:H] (Feature 004 US3): the Overview shows only what the health checks report, and the
// navigation lists only working modules at every width. Runs only on an isolated compose project
// started with e2e/compose.states.yaml (T063): it stops and starts that project's db and api.
import { execFileSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { expect, test, type Page } from '@playwright/test';

import { enabled, enroll, freshOwner, resetThrottles, signInPassword } from './owner-support.ts';

const project = process.env.COMPOSE_PROJECT_NAME ?? '';
const states = process.env.E2E_STATES === '1';
// The owner's own stacks are never stopped or reset.
const isolated = states && !!project && !['platform', 'personal002'].includes(project);
test.skip(!enabled || !isolated, 'needs E2E_OWNER_RESET=1, E2E_STATES=1 and an isolated project');
test.describe.configure({ mode: 'serial', timeout: 180_000 });
test.use({ timezoneId: 'Asia/Ho_Chi_Minh' });

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../..');
const statesPort = process.env.STATES_PORT ?? '8099';

function compose(...args: string[]) {
  execFileSync(
    'docker',
    [
      'compose',
      '--env-file',
      `${root}/.env`,
      '-f',
      `${root}/infra/compose.yaml`,
      '-f',
      `${root}/e2e/compose.states.yaml`,
      ...args,
    ],
    { stdio: 'pipe' },
  );
}

async function scripted(mode: string) {
  const r = await fetch(`http://127.0.0.1:${statesPort}/__state?mode=${mode}`, { method: 'POST' });
  expect(r.status).toBe(200);
}

async function ready(page: Page) {
  await expect
    .poll(async () => (await page.request.get('/api/v1/health/ready')).status(), {
      timeout: 90_000,
    })
    .toBe(200);
}

let page: Page;

test.beforeAll(async ({ browser }) => {
  test.setTimeout(120_000);
  freshOwner();
  resetThrottles();
  await scripted('pass');
  page = await browser.newPage({ timezoneId: 'Asia/Ho_Chi_Minh' });
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await enroll(page);
  await page.getByLabel('I have saved these codes').check();
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
});

test.afterAll(async () => {
  await scripted('pass');
  await page?.close();
});

const health = () => page.getByRole('region', { name: 'System health' });
const card = (name: string) => page.getByRole('region', { name, exact: true });

test('healthy: live values with the zone stated', async () => {
  await page.reload();
  await expect(card('API')).toContainText('Operational');
  await expect(card('API')).toContainText('Alive');
  await expect(card('Database')).toContainText('Ready');
  await expect(card('Database')).toContainText('Up to date');
  await expect(health()).toContainText(/Checked \d{2}:\d{2}:\d{2} GMT\+7/);
  await expect(page.getByRole('main').getByRole('alert')).toHaveCount(0);
});

for (const [mode, label] of [
  ['pending', 'Pending'],
  ['failed', 'Failed'],
  ['incompatible', 'Incompatible'],
] as const) {
  test(`degraded when migrations are ${mode}`, async () => {
    await scripted(mode);
    await page.reload();
    await expect(card('Database')).toContainText('Not ready');
    await expect(card('Database')).toContainText(label);
    await expect(card('API')).toContainText('Operational');
    await expect(page.getByRole('main').getByRole('alert')).toContainText('isn’t ready');
  });
}

test('an unparseable answer is unknown, never a value', async () => {
  await scripted('garbage');
  await page.reload();
  await expect(card('API')).toContainText('Unknown');
  await expect(card('Database')).toContainText('Unknown');
  await expect(card('API')).not.toContainText('Operational');
  await expect(page.getByRole('main').getByRole('alert')).toContainText('unexpected');
});

test('no health answer: API not responding, database unknown (not an outage)', async () => {
  await scripted('silent');
  await page.reload();
  await expect(card('API')).toContainText('Not responding');
  await expect(card('Database')).toContainText('Unknown');
  await expect(card('Database')).not.toContainText('Unavailable');
});

test('loading shows placeholders, then the live state', async () => {
  await scripted('slow');
  await page.goto('/workspace', { waitUntil: 'commit' });
  await expect(page.getByText('Checking…').first()).toBeVisible();
  await expect(card('API')).toContainText('Operational', { timeout: 10_000 });
});

test('navigation lists exactly the working modules at 320, 768 and 1,280 px', async () => {
  await scripted('pass');
  for (const width of [1280, 768, 320]) {
    await page.setViewportSize({ width, height: 800 });
    await page.goto('/workspace');
    // The modules whose page and API work (nav.ts); update as each story ships.
    // 005 adds Portfolio and Media (the Content group); they take bottom-bar slots 2 and 3.
    const modules = ['Overview', 'Portfolio', 'Media', 'Account', 'Sessions', 'Security activity'];
    const barred = ['Overview', 'Portfolio', 'Media'];
    const nav = page.getByRole('navigation', { name: 'Workspace navigation' });
    // Three or more working modules: the labelled bottom bar appears on phones only (W5), with
    // three slots (BAR_SLOTS); the rest are in the More sheet.
    const bottom = page.getByRole('navigation', { name: 'Quick navigation' });
    if (width === 320) {
      await expect(nav).toHaveCount(0);
      await expect(bottom.getByRole('link')).toHaveText(barred);
      // 005 (T033, C2): with a bottom bar the header Menu is hidden; the bar's More lists the rest.
      await expect(page.locator('.ws-sheet > summary')).toBeHidden();
      await bottom.locator('summary', { hasText: 'More' }).click();
      await expect(
        bottom
          .getByRole('group', { name: 'More navigation' })
          .getByRole('list')
          .first()
          .getByRole('link'),
      ).toHaveText(modules.filter((m) => !barred.includes(m)));
    } else {
      await expect(bottom).toHaveCount(0);
      await expect(nav.getByRole('link')).toHaveText(modules);
    }
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
      width,
    );
  }
  await page.setViewportSize({ width: 1280, height: 800 });
});

test('isolated stack: a stopped database, then a stopped API, show only the outage', async () => {
  test.setTimeout(240_000);
  await scripted('pass');
  compose('stop', 'db');
  try {
    await page.goto('/workspace');
    await expect(page.getByRole('main').getByRole('alert')).toContainText('can’t be reached');
    await expect(page.getByText('System health')).toHaveCount(0);
  } finally {
    compose('start', 'db');
  }
  await ready(page);
  compose('stop', 'api');
  try {
    await page.goto('/workspace');
    await expect(page.getByRole('main').getByRole('alert')).toContainText('can’t be reached');
    await expect(page.getByText('System health')).toHaveCount(0);
  } finally {
    compose('start', 'api');
  }
  await ready(page);
  await page.goto('/workspace');
  await expect(card('API')).toContainText('Operational');
});
