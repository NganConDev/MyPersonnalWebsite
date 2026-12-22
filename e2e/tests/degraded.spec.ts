import { type APIRequestContext, expect, test } from '@playwright/test';

import { compose, isProd } from './support.ts';

test.skip(({ baseURL }) => isProd(baseURL), 'mutates the dev stack only');

// AT-03 / SC-005: readiness follows the database within 10 s; liveness never does.
test.describe.configure({ mode: 'serial' });

async function waitForReadiness(request: APIRequestContext, status: number, budgetMs: number) {
  const started = Date.now();
  while (Date.now() - started < budgetMs) {
    const res = await request.get('/api/v1/health/ready');
    if (res.status() === status) return Date.now() - started;
    await new Promise((r) => setTimeout(r, 250));
  }
  throw new Error(`readiness did not become ${status} within ${budgetMs} ms`);
}

test('database outage and recovery', async ({ page, request }) => {
  test.setTimeout(90_000);

  await waitForReadiness(request, 200, 10_000);
  try {
    compose('stop', 'db');
    const downMs = await waitForReadiness(request, 503, 10_000);
    console.log(`readiness reported outage after ${downMs} ms`);
    expect((await request.get('/api/v1/health/live')).status()).toBe(200);

    await page.goto('/status');
    await expect(page.getByTestId('readiness')).toHaveText('Not ready');
    await expect(page.getByText(/Degraded/)).toBeVisible();
  } finally {
    compose('start', 'db');
  }
  // Recovery is measured from when the database is accepting connections again.
  compose('up', '-d', '--wait', 'db');
  const upMs = await waitForReadiness(request, 200, 10_000);
  console.log(`readiness recovered ${upMs} ms after the database became healthy`);
});
