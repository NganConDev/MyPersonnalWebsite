// T072 (US5): only known sections and messages come from the URL; recent lasts 5 minutes.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { accountMessage, accountUrl, count, isRecent, section } from './account-flow.ts';

test('sections and messages are closed lists', () => {
  assert.equal(section('password'), 'password');
  assert.equal(section('codes'), 'codes');
  for (const bad of ['', 'admin', '../x', undefined, ['password']])
    assert.equal(section(bad), null);
  assert.equal(accountMessage('passwordChanged'), 'passwordChanged');
  assert.equal(accountMessage('<script>'), null);
  assert.equal(count('2'), 2);
  for (const bad of ['-1', '1e3', '9999', 'x', undefined]) assert.equal(count(bad), 0);
});

test('URLs name the section and its anchor', () => {
  assert.equal(accountUrl({}), '/workspace/settings/account');
  assert.equal(
    accountUrl({ action: 'codes' }),
    '/workspace/settings/account?action=codes#account-codes',
  );
  assert.equal(
    accountUrl({ m: 'passwordChanged', n: 2 }),
    '/workspace/settings/account?m=passwordChanged&n=2',
  );
});

test('recent: within 5 minutes of reauthentication, never in the future', () => {
  const now = Date.parse('2026-12-23T07:10:00Z');
  assert.equal(isRecent(undefined, now), false);
  assert.equal(isRecent('2026-12-23T07:06:00Z', now), true);
  assert.equal(isRecent('2026-12-23T07:05:00Z', now), false);
  assert.equal(isRecent('2026-12-23T07:20:00Z', now), false);
  assert.equal(isRecent('soon', now), false);
});
