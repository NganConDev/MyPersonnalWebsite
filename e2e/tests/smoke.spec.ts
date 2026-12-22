import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

test.skip(({ baseURL }) => isProd(baseURL), 'the status page is not served in production');

// AT-02: the page shows readiness fetched server-side through the generated client.
test('status page shows the API as ready through the proxy', async ({ page, request }) => {
  const ready = await request.get('/api/v1/health/ready');
  expect(ready.status()).toBe(200);
  expect(ready.headers()['x-request-id']).toMatch(/^[0-9a-f-]{36}$/);

  await page.goto('/status');
  await expect(page.getByRole('heading', { level: 1, name: 'Platform status' })).toBeVisible();
  await expect(page.getByTestId('readiness')).toHaveText('Ready');
});
