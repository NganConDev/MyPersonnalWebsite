// Review F2 (Feature 004): account and enrollment forms carry their own CSRF token. A form
// posted with the token missing or replaced by a foreign one is refused by the API (403
// `#csrf`) and shows the existing error state; the session is not changed.
import { expect, test, type Page } from '@playwright/test';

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
test.describe.configure({ mode: 'serial', timeout: 180_000 });

let key = '';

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

async function signedIn(page: Page) {
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
}

for (const tamper of ['missing', 'foreign'] as const) {
  test(`"Confirm it's you" with a ${tamper} csrf token is refused`, async ({ page }) => {
    await signedIn(page);
    await page.goto('/workspace/settings/account?action=password');
    await expect(page.getByText('Confirm it’s you')).toBeVisible();

    const csrf = page.locator('main form input[name="csrf"]');
    await expect(csrf).toHaveCount(1);
    await csrf.evaluate((el, how) => {
      const input = el as HTMLInputElement;
      if (how === 'missing') input.remove();
      else input.value = 'f'.repeat(43);
    }, tamper);

    await page.getByLabel('Password', { exact: true }).fill(PASSWORD);
    await page.getByLabel('Code from the app').fill(await freshCode(key));
    await page.getByRole('button', { name: 'Confirm' }).click();

    // The API answers 403 `#csrf`; the action surfaces the generic error and stays put.
    await expect(
      page.getByRole('alert').filter({ hasText: /unavailable|try again/i }),
    ).toBeVisible();
    await expect(page).toHaveURL(/action=password/);
    await expect(page.getByText('Confirm it’s you')).toBeVisible();
  });
}

test('an untampered form still works (the hidden token is rendered)', async ({ page }) => {
  await signedIn(page);
  await page.goto('/workspace/settings/account?action=codes');
  await expect(page.locator('main form input[name="csrf"]')).toHaveCount(1);
  await expect(page.locator('main form input[name="csrf"]')).toHaveAttribute('value', /.{20,}/);
});

// FU-6 (security review): a password change rotates the session; the next form on the same page,
// reached without a reload, must still carry a token the API accepts. Last: it changes the password.
test('change password, then generate recovery codes without reloading', async ({ page }) => {
  const NEW_PASSWORD = 'amber-signal-harbor-31'; // gitleaks:allow (e2e test owner)
  await signedIn(page);
  await page.goto('/workspace/settings/account');
  const password = page.locator('#account-password');
  await password.getByRole('link', { name: 'Change password' }).click();
  await expect(page.getByText('Confirm it’s you')).toBeVisible();
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD);
  await page.getByLabel('Code from the app').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Confirm' }).click();
  await page.getByLabel('New password', { exact: true }).fill(NEW_PASSWORD);
  await page.getByLabel('Confirm new password').fill(NEW_PASSWORD);
  await password.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByText(/Password changed\./)).toBeVisible();

  // No reload: in-page navigation only, so the forms keep whatever token the page holds.
  const codes = page.locator('#account-codes');
  await codes.getByRole('link', { name: 'Generate new codes' }).click();
  // Just confirmed, so the step is recent: the generate form shows without a second confirm.
  await codes.getByRole('button', { name: 'Generate new codes' }).click();
  await expect(codes.getByText('Your earlier codes no longer work.')).toBeVisible();
  await expect(codes.locator('.ws-codes code')).toHaveCount(10);
});
