import { type APIRequestContext, expect, test } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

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

// Waits for the existing db container's health check. `compose up` would compare the service
// with infra/compose.yaml alone and recreate a db created with more compose files (for example
// without the port that infra/compose.deps.yaml publishes), so the test only stops and starts it.
async function waitForDbHealthy(budgetMs: number) {
  const root = fileURLToPath(new URL('../../', import.meta.url));
  const run = (args: string[]) => execFileSync('docker', args, { cwd: root }).toString().trim();
  const id = run(['compose', '--env-file', '.env', '-f', 'infra/compose.yaml', 'ps', '-aq', 'db']);
  const started = Date.now();
  while (Date.now() - started < budgetMs) {
    if (run(['inspect', '--format', '{{.State.Health.Status}}', id]) === 'healthy') return;
    await new Promise((r) => setTimeout(r, 250));
  }
  throw new Error(`the database was not healthy within ${budgetMs} ms`);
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
  await waitForDbHealthy(60_000);
  const upMs = await waitForReadiness(request, 200, 10_000);
  console.log(`readiness recovered ${upMs} ms after the database became healthy`);
});
