import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

import { isProd } from './support.ts';

test.skip(({ baseURL }) => isProd(baseURL), 'the status page is not served in production');

// AT-17: automated accessibility checks. Manual checks are recorded separately.
test('status page has no axe violations', async ({ page }) => {
  await page.goto('/status');
  const results = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze();
  expect(results.violations).toEqual([]);
});
