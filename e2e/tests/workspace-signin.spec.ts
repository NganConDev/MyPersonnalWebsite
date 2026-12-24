// T046 [V:F,H] (Feature 004 US1, negative): safe return paths, one generic message, no-JS
// sign-in, nothing visible after sign-out, and Rust refusing a cross-origin post.
import { expect, test, type Page } from '@playwright/test';

import {
  USERNAME,
  enabled,
  enroll,
  freshCode,
  freshOwner,
  resetThrottles,
  signInPassword,
  signOut,
} from './owner-support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
// Each sign-in needs a TOTP step not used before, so a test may wait up to 30 s per sign-in.
test.describe.configure({ timeout: 120_000 });

let key = '';
const GENERIC = 'Those details didn’t work. Try again.';

test.beforeAll(async ({ browser }) => {
  // Enrolling waits for an unused TOTP step, like every sign-in.
  test.setTimeout(120_000);
  freshOwner();
  resetThrottles();
  const page = await browser.newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  key = await enroll(page);
  await page.close();
});

test.beforeEach(() => resetThrottles());

async function signIn(page: Page) {
  await signInPassword(page);
  await expect(page).toHaveURL(/step=code/);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
}

test('only same-origin workspace return paths are honoured', async ({ page }) => {
  // One foreign target end to end; the full list is unit-tested (auth-flow.test.ts).
  await page.goto(`/workspace/sign-in?next=${encodeURIComponent('https://evil.example/x')}`);
  await expect(page.locator('input[name="next"]')).toHaveValue('/workspace');
  await signIn(page);
  await expect(page).toHaveURL(/\/workspace$/);
  // Let any background refresh finish first: one still in flight after the cookies are cleared
  // would load the sign-in page again and replace its pre-sign-in token.
  await page.waitForLoadState('networkidle');
  await page.context().clearCookies();
  await page.goto('/workspace/settings');
  await expect(page).toHaveURL(/next=%2Fworkspace%2Fsettings/);
  await signIn(page);
  await expect(page).toHaveURL(/\/workspace\/settings$/);
});

test('every failure shows the same generic message', async ({ page }) => {
  await page.goto('/workspace/sign-in');
  await signInPassword(page, 'not-the-password-123');
  await expect(page.getByRole('main').getByRole('alert')).toHaveText(GENERIC);
  resetThrottles();
  await signInPassword(page, 'whatever-password-123', 'nobody.here');
  await expect(page.getByRole('main').getByRole('alert')).toHaveText(GENERIC);
  resetThrottles();
  await signInPassword(page);
  await page.getByLabel('Code').fill('000000');
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('main').getByRole('alert')).toHaveText(GENERIC);
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('sign-in and sign-out work', async ({ page }) => {
    await page.goto('/workspace/sign-in');
    await signIn(page);
    await expect(page.getByText(USERNAME)).toBeVisible();
    await signOut(page);
    await expect(page.getByText('You signed out.')).toBeVisible();
  });
});

test('the back button after sign-out shows no workspace content', async ({ page }) => {
  await page.goto('/workspace/sign-in');
  await signIn(page);
  await expect(page.getByText(USERNAME)).toBeVisible();
  await signOut(page);
  await expect(page.getByText('You signed out.')).toBeVisible();
  await page.goBack();
  await expect(page).toHaveURL(/\/workspace\/sign-in/);
  await expect(page.getByText(USERNAME)).toHaveCount(0);
});

test('Rust refuses a cross-origin post', async ({ page }) => {
  const evil = { origin: 'https://evil.example', 'content-type': 'application/json' };
  const signInPost = await page.request.post('/api/v1/auth/sign-in', {
    headers: evil,
    data: { username: USERNAME, password: 'x' },
  });
  expect(signInPost.status()).toBe(403);
  // With a live session, a forged sign-out is refused and the session survives.
  await page.goto('/workspace/sign-in');
  await signIn(page);
  await expect(page.getByText(USERNAME)).toBeVisible();
  const signOut = await page.request.post('/api/v1/auth/sign-out', { headers: evil });
  expect(signOut.status()).toBe(403);
  expect((await page.request.get('/api/v1/auth/session')).status()).toBe(200);
});
