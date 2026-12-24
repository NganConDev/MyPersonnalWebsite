// T073 [V:H] (Feature 004 US5): changing the password asks "Confirm it's you" first, signs out
// the other browser, and the old password stops working. Recovery codes regenerate once, shown
// once.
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
test.describe.configure({ mode: 'serial', timeout: 180_000 });

const NEW_PASSWORD = 'cobalt-lantern-river-58'; // gitleaks:allow (e2e test owner)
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

async function signedIn(browser: Browser, password = PASSWORD): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page, password);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
  return page;
}

/** "Confirm it's you" inside a section. */
async function confirm(page: Page, password = PASSWORD) {
  await expect(page.getByText('Confirm it’s you')).toBeVisible();
  await page.getByLabel('Password', { exact: true }).fill(password);
  await page.getByLabel('Code from the app').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Confirm' }).click();
}

test('changing the password: confirm first, others signed out, old password refused', async ({
  browser,
}) => {
  const other = await signedIn(browser);
  const page = await signedIn(browser);
  await page
    .getByRole('navigation', { name: 'Workspace navigation' })
    .getByRole('link', { name: 'Account' })
    .click();
  await expect(page.getByRole('heading', { name: 'Account', level: 1 })).toBeVisible();
  await expect(page.getByText(/\d+ of 10 remaining/)).toBeVisible();

  const section = page.locator('#account-password');
  await section.getByRole('link', { name: 'Change password' }).click();
  // A wrong confirmation is the generic message and changes nothing.
  await expect(page.getByText('Confirm it’s you')).toBeVisible();
  await page.getByLabel('Password', { exact: true }).fill('not-the-password-123');
  await page.getByLabel('Code from the app').fill('000000');
  await page.getByRole('button', { name: 'Confirm' }).click();
  await expect(section.getByRole('alert')).toHaveText('Those details didn’t work. Try again.');
  resetThrottles();
  await confirm(page);

  // Recent now: the form shows; a too-short password names the rule.
  await page.getByLabel('New password', { exact: true }).fill('tiny-pw1');
  await page.getByLabel('Confirm new password').fill('tiny-pw1');
  // The browser's own minlength would stop the submit; the server's answer is what is tested.
  await page.locator('#newPassword').evaluate((el) => el.removeAttribute('minlength'));
  await section.getByRole('button', { name: 'Change password' }).click();
  await expect(page.getByText('Use at least 12 characters.')).toBeVisible();

  await page.getByLabel('New password', { exact: true }).fill(NEW_PASSWORD);
  await page.getByLabel('Confirm new password').fill(NEW_PASSWORD);
  await section.getByRole('button', { name: 'Change password' }).click();
  await expect(
    page.getByText(/Password changed\. [1-9]\d* other sessions were signed out\./),
  ).toBeVisible();

  // The other browser is signed out on its next request; this one is kept.
  await other.goto('/workspace');
  await expect(other).toHaveURL(/\/workspace\/sign-in/);
  await page.goto('/workspace');
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();

  // The old password is refused; the new one works.
  await other.goto('/workspace/sign-in');
  await signInPassword(other, PASSWORD);
  await expect(other.getByRole('main').getByRole('alert')).toBeVisible();
  resetThrottles();
  await other.context().close();
  const again = await signedIn(browser, NEW_PASSWORD);
  await again.context().close();
  await page.context().close();
});

test('new recovery codes are shown once and replace the old ones', async ({ browser }) => {
  const page = await signedIn(browser, NEW_PASSWORD);
  await page.goto('/workspace/settings/account');
  const section = page.locator('#account-codes');
  await section.getByRole('link', { name: 'Generate new codes' }).click();
  await confirm(page, NEW_PASSWORD);
  await section.getByRole('button', { name: 'Generate new codes' }).click();
  await expect(section.getByText('Your earlier codes no longer work.')).toBeVisible();
  const codes = await section.locator('.ws-codes code').allInnerTexts();
  expect(codes).toHaveLength(10);
  await section.getByRole('link', { name: 'Done' }).click();
  await expect(page).toHaveURL(/\/workspace\/settings\/account$/);
  await expect(section.getByRole('link', { name: 'Generate new codes' })).toBeVisible();
  await expect(page.getByText('10 of 10 remaining')).toBeVisible();
  // Reloading never shows them again.
  const text = await page.getByRole('main').innerText();
  for (const c of codes) expect(text).not.toContain(c);
  await page.context().close();
});

test('without JavaScript, "Confirm it’s you" opens the section’s form', async ({ browser }) => {
  const ctx = await browser.newContext({ javaScriptEnabled: false });
  const page = await ctx.newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page, NEW_PASSWORD);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await page.goto('/workspace/settings/account');
  await page.locator('#account-password').getByRole('link', { name: 'Change password' }).click();
  await confirm(page, NEW_PASSWORD);
  await expect(page).toHaveURL(/action=password/);
  await expect(page.getByLabel('New password', { exact: true })).toBeVisible();
  await ctx.close();
});
