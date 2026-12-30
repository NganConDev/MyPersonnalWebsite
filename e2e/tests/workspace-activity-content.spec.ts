// T040 (Feature 005 US5): the security activity "Content" filter. Content events name their item by
// its current title (looked up at display), and a deleted item reads "Deleted <kind>". Runs only on
// an isolated stack with E2E_OWNER_RESET=1 (resets the e2e owner; never the owner's stacks).
import { expect, test, type Page } from '@playwright/test';

import { enabled, enroll, freshOwner, resetThrottles, signInPassword } from './owner-support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
test.describe.configure({ mode: 'serial', timeout: 120_000 });

const run = Date.now().toString(36);
const TITLE = `E2E activity ${run}`;
const CONTENT = '/workspace/settings/security?group=content';

async function ownerApi(page: Page) {
  const origin = new URL(page.url()).origin;
  const csrf = (
    (await (await page.request.get('/api/v1/auth/session')).json()) as {
      csrfToken: string;
    }
  ).csrfToken;
  return (method: 'POST' | 'PUT' | 'DELETE', path: string, data?: unknown) =>
    page.request.fetch(`/api/v1${path}`, {
      method,
      headers: { Origin: origin, 'X-CSRF-Token': csrf },
      data,
    });
}

/** The event rows of the current page, with their name and subject line. */
const rows = (page: Page) =>
  page.getByRole('list', { name: 'Security activity' }).getByRole('listitem');

test('the Content filter lists content events by title, and deleted items by kind', async ({
  page,
}) => {
  freshOwner();
  resetThrottles();
  await page.goto('/workspace/sign-in');
  await signInPassword(page);
  await enroll(page);

  // The stack keeps earlier content events (seeding, other specs), so the empty state is not
  // asserted; the view must hold content events only, never this session's sign-in.
  await page.goto(CONTENT);
  const filters = page.getByRole('navigation', { name: 'Show' });
  await expect(filters.getByRole('link', { name: 'Content' })).toHaveAttribute(
    'aria-current',
    'true',
  );
  await expect(filters.getByRole('link', { name: 'All activity' })).not.toHaveAttribute(
    'aria-current',
    /.*/,
  );
  await expect(rows(page).filter({ hasText: 'Signed in' })).toHaveCount(0);

  const api = await ownerApi(page);
  const created = await api('POST', '/owner/projects', {
    version: 0,
    slug: `e2e-activity-${run}`,
    titleEn: TITLE,
    titleVi: `${TITLE} (vi)`,
    summaryEn: 'A synthetic project for the activity check.',
    summaryVi: 'Một dự án giả để kiểm tra hoạt động.',
    roleEn: 'Tester',
    roleVi: 'Kiểm thử',
    startMonth: '2025-06',
    omittedLocales: [],
    links: [],
    skillIds: [],
  });
  expect(created.status(), await created.text()).toBe(201);
  const project = (await created.json()) as { id: string; version: number };
  const published = await api('POST', `/owner/projects/${project.id}/publish`, {
    version: project.version,
    visibility: 'public',
  });
  expect(published.status(), await published.text()).toBe(200);

  await page.goto(CONTENT);
  const publishedRow = rows(page).filter({ hasText: 'Published' }).first();
  await expect(publishedRow).toContainText(`About project: ${TITLE}`);
  // Only content events: the sign-in that started this session is not in this view.
  await expect(rows(page).filter({ hasText: 'Signed in' })).toHaveCount(0);
  await page
    .getByRole('navigation', { name: 'Show' })
    .getByRole('link', { name: 'All activity' })
    .click();
  await expect(page).toHaveURL(/\/workspace\/settings\/security(\?(?!.*group=content).*)?$/);
  await expect(rows(page).filter({ hasText: 'Signed in' }).first()).toBeVisible();

  // Archive, then delete: the earlier rows now name the deleted kind, not a stale title.
  const archived = await api('POST', `/owner/projects/${project.id}/archive`, {
    version: ((await published.json()) as { version: number }).version,
  });
  expect(archived.status(), await archived.text()).toBe(200);
  const deleted = await api('DELETE', `/owner/projects/${project.id}`);
  expect(deleted.status(), await deleted.text()).toBe(204);

  await page.goto(CONTENT);
  for (const name of ['Published', 'Archived', 'Deleted']) {
    const row = rows(page)
      .filter({ has: page.getByText(name, { exact: true }) })
      .first();
    await expect(row, name).toContainText('Deleted project');
    await expect(row, name).not.toContainText(TITLE);
  }
});
