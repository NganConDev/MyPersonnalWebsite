// T053: the redirect after each form step. Generic messages only; return paths stay safe.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  afterCode,
  afterPassword,
  afterSignOut,
  message,
  signInUrl,
  waitMinutes,
} from './auth-flow.ts';
import type { Forwarded } from './forward-core.ts';

const r = (status: number, body: unknown = null, retryAfter: string | null = null): Forwarded => ({
  status,
  unavailable: status === 0,
  setCookies: [],
  retryAfter,
  csrfToken: null,
  body,
});

test('a correct password leads to the code step or enrollment', () => {
  assert.equal(
    afterPassword(r(200, { next: 'second_factor' }), null),
    '/workspace/sign-in?step=code',
  );
  assert.equal(
    afterPassword(r(200, { next: 'second_factor' }), '/workspace/settings/sessions'),
    '/workspace/sign-in?step=code&next=%2Fworkspace%2Fsettings%2Fsessions',
  );
  assert.equal(afterPassword(r(200, { next: 'enroll' }), null), '/workspace/enroll');
});

test('every refusal maps to one generic message', () => {
  for (const status of [400, 401, 403, 413]) {
    assert.equal(afterPassword(r(status), null), '/workspace/sign-in?m=failed');
    assert.equal(afterCode(r(status), null), '/workspace/sign-in?step=code&m=failed');
  }
  assert.equal(afterPassword(r(200, { next: 'other' }), null), '/workspace/sign-in?m=failed');
});

test('rate limits, saturation and outages are told apart without credential hints', () => {
  assert.equal(afterPassword(r(429, null, '601'), null), '/workspace/sign-in?m=rate&wait=11');
  assert.equal(afterPassword(r(503), null), '/workspace/sign-in?m=busy');
  assert.equal(afterPassword(r(0), null), '/workspace/sign-in?m=unavailable');
  assert.equal(afterPassword(r(500), null), '/workspace/sign-in?m=unavailable');
  assert.equal(waitMinutes(null), 1);
  assert.equal(waitMinutes('1'), 1);
  assert.equal(waitMinutes('nonsense'), 1);
});

test('a completed sign-in returns only to a safe workspace path', () => {
  const ok = r(200, { next: 'workspace' });
  assert.equal(afterCode(ok, null), '/workspace');
  assert.equal(afterCode(ok, '/workspace/settings/account'), '/workspace/settings/account');
  for (const bad of [
    'https://evil.example',
    '//evil.example',
    '/en',
    '/workspace/sign-in',
    '/workspace/sign-in/password',
    '/\\evil',
  ]) {
    assert.equal(afterCode(ok, bad), '/workspace', bad);
  }
  assert.equal(signInUrl({ m: 'failed', next: '//evil' }), '/workspace/sign-in?m=failed');
});

test('message codes are whitelisted', () => {
  assert.equal(message('failed'), 'failed');
  assert.equal(message('<script>'), null);
  assert.equal(message(['failed']), null);
  assert.equal(message(undefined), null);
});

test('sign-out always ends on the sign-in page unless the API refused the request', () => {
  assert.equal(afterSignOut(r(204)), '/workspace/sign-in?m=signedOut');
  assert.equal(afterSignOut(r(401)), '/workspace/sign-in?m=signedOut');
  assert.equal(afterSignOut(r(403)), '/workspace');
});

test('a recovery-code sign-in goes to enrollment; its failures stay on the recovery step', () => {
  const ok = {
    status: 200,
    body: { next: 'enroll' },
    setCookies: [],
    retryAfter: null,
    unavailable: false,
  };
  assert.equal(afterCode(ok as never, null, 'recovery'), '/workspace/enroll');
  const bad = { status: 401, body: null, setCookies: [], retryAfter: null, unavailable: false };
  assert.equal(
    afterCode(bad as never, null, 'recovery'),
    '/workspace/sign-in?step=recovery&m=failed',
  );
  assert.equal(afterCode(bad as never, null), '/workspace/sign-in?step=code&m=failed');
});
