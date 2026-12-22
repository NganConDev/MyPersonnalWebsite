// T058: the verify step applies the rotated session cookie exactly as the API set it.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { parseSetCookie } from './set-cookie.ts';

test('a session cookie keeps every attribute', () => {
  assert.deepEqual(
    parseSetCookie('__Host-nnk_session=abc_DEF-123; Path=/; HttpOnly; Secure; SameSite=Lax'),
    {
      name: '__Host-nnk_session',
      value: 'abc_DEF-123',
      options: { path: '/', httpOnly: true, secure: true, sameSite: 'lax' },
    },
  );
});

test('a clearing cookie keeps Max-Age=0', () => {
  assert.deepEqual(parseSetCookie('nnk_challenge=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0'), {
    name: 'nnk_challenge',
    value: '',
    options: { path: '/', httpOnly: true, sameSite: 'strict', maxAge: 0 },
  });
});

test('anything unexpected is refused rather than weakened', () => {
  for (const bad of [
    '',
    '=x',
    'a b=c',
    'n=v; Domain=evil.example',
    'n=v; SameSite=Whatever',
    'n=v; Max-Age=soon',
    'n=v;x; Path=/',
    'n="quoted"',
  ]) {
    assert.equal(parseSetCookie(bad), null, bad);
  }
});
