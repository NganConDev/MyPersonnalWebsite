import assert from 'node:assert/strict';
import { test } from 'node:test';

import { showSample } from './env.ts';

test('the "Sample content" marker follows the content origin and never shows in production', () => {
  assert.equal(showSample('development', true), true);
  assert.equal(showSample('test', true), true);
  // Real content on a non-production stack (the owner's own) is not labelled.
  assert.equal(showSample('development', false), false);
  assert.equal(showSample('test', undefined), false);
  assert.equal(showSample('production', true), false);
});
