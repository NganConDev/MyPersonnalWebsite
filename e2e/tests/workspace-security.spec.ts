// T085 [V:H] (Feature 004 US7): the security activity page lists events newest first with a type
// and an outcome, pages through Older and Newer without gaps, and shows no secret.
import { expect, test, type Page } from '@playwright/test';

import {
  PASSWORD,
  addEvents,
  clearEvents,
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
let page: Page;

test.beforeAll(async ({ browser }) => {
  test.setTimeout(150_000);
  freshOwner();
  resetThrottles();
  const p = await browser.newPage();
  await p.goto('/workspace/sign-in');
  await signInPassword(p);
  key = await enroll(p);
  await p.close();
  page = await (await browser.newContext()).newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
});

test.afterAll(async () => page?.context().close());

const rows = () => page.getByRole('list', { name: 'Security activity' }).getByRole('listitem');

test('with no events, the empty state', async () => {
  clearEvents();
  await page.goto('/workspace/settings/security');
  await expect(page.getByText('No security events yet.')).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Security activity pages' })).toHaveCount(0);
});

test('events appear newest first, each with a type and an outcome', async ({ browser }) => {
  // A failed sign-in from another browser, then a revocation here.
  const other = await (await browser.newContext()).newPage();
  await other.goto('/workspace/sign-in');
  await signInPassword(other, 'not-the-password-123');
  await expect(other.getByRole('main').getByRole('alert')).toBeVisible();
  await other.context().close();
  resetThrottles();
  await page.goto('/workspace/settings/sessions');
  await page.locator('main > details.ws-confirm > summary').click();
  await page
    .getByRole('group', { name: 'Sign out every session except this one?' })
    .getByRole('button')
    .click();
  await expect(page.getByText(/Signed out \d+ other sessions\./)).toBeVisible();

  await page
    .getByRole('navigation', { name: 'Workspace navigation' })
    .getByRole('link', { name: 'Security activity' })
    .click();
  await expect(rows()).toHaveCount(2);
  await expect(rows().nth(0)).toContainText('Other sessions signed out');
  await expect(rows().nth(0)).toContainText('Success');
  await expect(rows().nth(1)).toContainText('Sign-in failed: wrong details');
  await expect(rows().nth(1)).toContainText('Refused');
  await expect(rows().nth(0)).toContainText(/(GMT[+-]\d+|UTC)/);
  const text = await page.getByRole('main').innerText();
  for (const secret of [PASSWORD, key, key.replace(/\s+/g, ''), 'not-the-password-123']) {
    expect(text).not.toContain(secret);
  }
});

test('more than 25 events page through Older and Newer with no gaps', async () => {
  addEvents(40); // 42 in all
  await page.goto('/workspace/settings/security');
  const pager = page.getByRole('navigation', { name: 'Security activity pages' });
  const ids = () =>
    rows().evaluateAll((els) => els.map((el) => el.getAttribute('data-event-id') ?? ''));
  const seen: string[][] = [];
  for (;;) {
    seen.push(await ids());
    const older = pager.getByRole('link', { name: 'Older' });
    if ((await older.count()) === 0) break;
    const href = (await older.getAttribute('href')) ?? '';
    await older.click();
    await page.waitForURL((u) => u.pathname + u.search === href);
  }
  expect(seen.map((p) => p.length)).toEqual([25, 17]);
  // No duplicates or gaps: 42 distinct ids, strictly decreasing (newest first).
  const all = seen.flat().map(Number);
  expect(new Set(all).size).toBe(42);
  expect(all.every((id, i) => i === 0 || id < all[i - 1])).toBe(true);
  // The oldest is the failed sign-in from the previous test.
  await expect(rows().last()).toContainText('Sign-in failed: wrong details');
  const newer = pager.getByRole('link', { name: 'Newer' });
  const href = (await newer.getAttribute('href')) ?? '';
  await newer.click();
  await page.waitForURL((u) => u.pathname + u.search === href);
  expect(await ids()).toEqual(seen[0]);
  await expect(pager.getByRole('link', { name: 'Newer' })).toHaveCount(0);
});
