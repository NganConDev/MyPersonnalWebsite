// T068 [V:H] (Feature 004 US4): sessions are listed with the current one first; revoking one from
// another browser sends that browser to sign-in; revoke-others leaves only this session.
import { expect, test, type Browser, type Page } from '@playwright/test';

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

test.beforeAll(async ({ browser }) => {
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

/** A new browser context, signed in fully. */
async function signedIn(browser: Browser): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await expect(page).toHaveURL(/step=code/);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
  return page;
}

const rows = (page: Page) => page.getByRole('list', { name: 'Sessions' }).getByRole('listitem');

test('revoking a session from another browser sends it to sign-in', async ({ browser }) => {
  const a = await signedIn(browser);
  const b = await signedIn(browser);
  await a
    .getByRole('navigation', { name: 'Workspace navigation' })
    .getByRole('link', { name: 'Sessions' })
    .click();
  await expect(a.getByRole('heading', { name: 'Sessions', level: 1 })).toBeVisible();
  // Current first, labelled; times state their zone.
  await expect(rows(a).first()).toContainText('This session');
  await expect(rows(a)).toHaveCount(3); // the enrollment browser's session is still live too
  await expect(rows(a).first()).toContainText(/(GMT[+-]\d+|UTC)/);

  // B signed in last, so it is the most recently seen after the current one.
  const other = rows(a).nth(1);
  await other.locator('summary').click();
  await expect(other.getByRole('group', { name: 'Sign out this session?' })).toBeVisible();
  await other.getByRole('group').getByRole('button', { name: 'Sign out' }).click();
  await expect(a.getByText('That session was signed out.')).toBeVisible();
  await expect(rows(a)).toHaveCount(2);

  // B is refused on its next request; A keeps working.
  await b.goto('/workspace');
  await expect(b).toHaveURL(/\/workspace\/sign-in/);
  await a.goto('/workspace');
  await expect(a.getByRole('heading', { name: 'Overview' })).toBeVisible();
  await b.context().close();
  await a.context().close();
});

test('sign out all other sessions keeps only this one, and revoking this one signs out', async ({
  browser,
}) => {
  const a = await signedIn(browser);
  await a.goto('/workspace/settings/sessions');
  await a.locator('main > details.ws-confirm > summary').click();
  await a
    .getByRole('group', { name: 'Sign out every session except this one?' })
    .getByRole('button')
    .click();
  await expect(a.getByText(/Signed out \d+ other sessions\./)).toBeVisible();
  await expect(rows(a)).toHaveCount(1);
  await expect(a.getByText('No other sessions are signed in.')).toBeVisible();

  await rows(a).first().locator('summary').click();
  await rows(a)
    .first()
    .getByRole('group', { name: 'Sign out of this session?' })
    .getByRole('button')
    .click();
  await expect(a).toHaveURL(/\/workspace\/sign-in\?m=signedOut/);
  await a.goto('/workspace/settings/sessions');
  await expect(a).toHaveURL(/\/workspace\/sign-in/);
  await a.context().close();
});

test.describe('without JavaScript', () => {
  test.use({ javaScriptEnabled: false });
  test('the inline confirmation works', async ({ browser }) => {
    const ctx = await browser.newContext({ javaScriptEnabled: false });
    const a = await ctx.newPage();
    await a.goto('/workspace/sign-in');
    await signInPassword(a);
    await a.getByLabel('Code').fill(await freshCode(key));
    await a.getByRole('button', { name: 'Verify' }).click();
    await a.goto('/workspace/settings/sessions');
    await rows(a).first().locator('summary').click();
    await rows(a).first().getByRole('group').getByRole('button').click();
    await expect(a).toHaveURL(/\/workspace\/sign-in\?m=signedOut/);
    await ctx.close();
  });
});
