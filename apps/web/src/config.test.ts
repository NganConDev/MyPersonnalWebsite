// Audit M01: startup rejects invalid values, not only missing ones; messages never echo values.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { validateWebEnv } from './config.ts';

const good = { APP_ENV: 'production', API_INTERNAL_URL: 'http://api:8080' };

test('accepts every documented APP_ENV and an http(s) API origin', () => {
  for (const APP_ENV of ['development', 'test', 'production']) {
    assert.deepEqual(validateWebEnv({ ...good, APP_ENV }), []);
  }
  assert.deepEqual(validateWebEnv({ ...good, API_INTERNAL_URL: 'https://api.internal' }), []);
});

test('reports missing variables by name', () => {
  assert.deepEqual(validateWebEnv({}), ['missing required variables: APP_ENV, API_INTERNAL_URL']);
});

test('rejects a misspelled APP_ENV that would skip the production guard', () => {
  assert.deepEqual(validateWebEnv({ ...good, APP_ENV: 'prod' }), [
    'APP_ENV must be one of development|test|production',
  ]);
});

test('rejects an API_INTERNAL_URL that is not an http(s) origin, without echoing it', () => {
  for (const API_INTERNAL_URL of ['api:8080', 'ftp://api', 'http://u:secret@api:8080']) {
    const problems = validateWebEnv({ ...good, API_INTERNAL_URL });
    assert.deepEqual(problems, ['API_INTERNAL_URL must be an http(s) origin without credentials']);
    assert.ok(!problems.join().includes('secret'));
  }
});

test('SITE_URL is optional (no domain locally) but must be an https origin when set', () => {
  assert.deepEqual(validateWebEnv({ ...good, SITE_URL: 'https://portfolio.example' }), []);
  assert.deepEqual(validateWebEnv({ ...good, SITE_URL: 'https://portfolio.example/' }), []);
  for (const SITE_URL of ['http://x.example', 'https://x.example/a', 'x', 'https://u:p@x.example'])
    assert.deepEqual(validateWebEnv({ ...good, SITE_URL }), [
      'SITE_URL must be an https origin without a path or credentials',
    ]);
});
