// T081 [V:H] (Feature 004 US6): a recovery code signs in to enrollment only; once a new
// authenticator is verified that code (and the old authenticator) fail. There is no sign-up,
// provisioning or reset route over HTTP.
import { expect, test } from '@playwright/test';

import {
  enabled,
  enroll,
  freshCode,
  freshOwner,
  resetThrottles,
  signInPassword,
} from './owner-support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
test.describe.configure({ mode: 'serial', timeout: 180_000 });

let key = '';
let newKey = '';
let codes: string[] = [];

test.beforeAll(async ({ browser }) => {
  test.setTimeout(150_000);
  freshOwner();
  resetThrottles();
  const p = await browser.newPage();
  await p.goto('/workspace/sign-in');
  await signInPassword(p);
  key = await enroll(p);
  codes = await p.locator('.ws-codes code').allInnerTexts();
  expect(codes).toHaveLength(10);
  await p.close();
});

test.beforeEach(() => resetThrottles());

test('a recovery code leads to enrollment; afterwards it and the old app fail', async ({
  browser,
}) => {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await expect(page).toHaveURL(/step=code/);
  await page.getByRole('link', { name: 'Use a recovery code' }).click();
  await expect(page).toHaveURL(/step=recovery/);
  await page.getByLabel('Recovery code').fill(codes[0].toLowerCase());
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page).toHaveURL(/\/workspace\/enroll$/);
  // Enrollment only: the workspace is not open yet.
  await page.goto('/workspace/settings/sessions');
  await expect(page).toHaveURL(/\/workspace\/enroll$/);
  newKey = await enroll(page);
  expect(newKey).not.toBe(key);
  await page.context().close();

  // The used code fails with the generic message; so does the old app.
  const again = await (await browser.newContext()).newPage();
  await again.goto('/workspace/sign-in');
  await signInPassword(again);
  await again.getByRole('link', { name: 'Use a recovery code' }).click();
  await again.getByLabel('Recovery code').fill(codes[0]);
  await again.getByRole('button', { name: 'Verify' }).click();
  await expect(again).toHaveURL(/step=recovery&m=failed/);
  await expect(again.getByRole('main').getByRole('alert')).toHaveText(
    'Those details didn’t work. Try again.',
  );
  resetThrottles();
  await again.goto('/workspace/sign-in');
  await signInPassword(again);
  await again.getByLabel('Code').fill(await freshCode(key));
  await again.getByRole('button', { name: 'Verify' }).click();
  await expect(again).toHaveURL(/step=code&m=failed/);
  await again.context().close();
});

test('there is no sign-up, provisioning or reset route', async ({ request, browser }) => {
  for (const [method, path] of [
    ['POST', '/api/v1/auth/sign-up'],
    ['POST', '/api/v1/auth/register'],
    ['POST', '/api/v1/owner'],
    ['POST', '/api/v1/owner/create'],
    ['POST', '/api/v1/owner/reset'],
    ['POST', '/api/v1/auth/reset'],
    ['POST', '/api/v1/auth/password-reset'],
  ] as const) {
    const r = await request.fetch(path, { method, data: {}, maxRedirects: 0 });
    expect(r.status(), `${method} ${path}`).toBe(404);
  }
  // Web: even for the signed-in owner these pages do not exist (anonymous visitors are sent to
  // sign-in first, so they never learn which pages exist: FR-016).
  const page = await (await browser.newContext()).newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await page.getByLabel('Code').fill(await freshCode(newKey));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
  for (const path of [
    '/workspace/sign-up',
    '/workspace/register',
    '/workspace/reset',
    '/workspace/settings/reset',
  ]) {
    const r = await page.goto(path);
    expect(r?.status(), path).toBe(404);
  }
  await page.context().close();
});
