// T059 [V:H] (Feature 004 US2): first sign-in leads to enrollment, with and without JavaScript,
// and every workspace URL sends an unenrolled owner back to it.
import { expect, test } from '@playwright/test';

import { enabled, enroll, freshOwner, resetThrottles, signInPassword } from './owner-support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
// Each verification needs a TOTP step not used before, so a test may wait up to 30 s.
test.describe.configure({ timeout: 120_000 });

for (const js of [true, false]) {
  test.describe(js ? 'with JavaScript' : 'without JavaScript', () => {
    test.use({ javaScriptEnabled: js });

    test('sign-in, enrollment, recovery codes, then the workspace', async ({ page }) => {
      freshOwner();
      resetThrottles();
      await page.goto('/workspace');
      await expect(page).toHaveURL(/\/workspace\/sign-in/);
      await signInPassword(page);
      await expect(page).toHaveURL(/\/workspace\/enroll$/);

      for (const path of ['/workspace', '/workspace/settings']) {
        await page.goto(path);
        await expect(page, path).toHaveURL(/\/workspace\/enroll$/);
      }

      await enroll(page);
      const codes = page.locator('.ws-codes li');
      await expect(codes).toHaveCount(10);
      await expect(codes.first()).toHaveText(/^[0-9A-Z]{4}(-[0-9A-Z]{4}){4}$/);

      // The codes are never shown again.
      await page.goto('/workspace/enroll');
      await expect(page.locator('.ws-codes')).toHaveCount(0);
      await page.goBack();
      await page.goto('/workspace/enroll');
      await expect(page.getByText('Your authenticator is set up.')).toBeVisible();

      await page.goto('/workspace');
      await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
      await expect(page.getByText('e2e.owner')).toBeVisible();
    });
  });
}

test('Continue needs the saved-codes confirmation', async ({ page }) => {
  freshOwner();
  resetThrottles();
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await enroll(page);
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page).toHaveURL(/\/workspace\/enroll$/);
  await page.getByLabel('I have saved these codes').check();
  await page.getByRole('button', { name: 'Continue' }).click();
  await expect(page).toHaveURL(/\/workspace$/);
});
