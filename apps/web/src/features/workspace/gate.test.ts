import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  missingCookieRedirect,
  preferenceReturn,
  safeReturnPath,
  sessionCookieName,
} from './gate.ts';

test('only same-origin /workspace return paths are honoured', () => {
  assert.equal(safeReturnPath('/workspace/settings/sessions'), '/workspace/settings/sessions');
  assert.equal(safeReturnPath('/workspace?x=1'), '/workspace?x=1');
  for (const bad of [
    null,
    '',
    'https://evil.test/workspace',
    '//evil.test/workspace',
    '/\\evil.test',
    '/workspace\\..\\x',
    '/en/about',
    '/workspace/sign-in',
    '/workspacex',
    'javascript:alert(1)',
    '/workspace/\u0000',
    '/workspace/../en',
  ]) {
    assert.equal(safeReturnPath(bad), '/workspace', String(bad));
  }
});

test('missing cookie redirects workspace pages to sign-in, keeping a safe next', () => {
  assert.equal(
    missingCookieRedirect('/workspace/settings', '', false),
    '/workspace/sign-in?next=%2Fworkspace%2Fsettings',
  );
  assert.equal(missingCookieRedirect('/workspace', '', false), '/workspace/sign-in');
  assert.equal(missingCookieRedirect('/workspace/settings', '', true), null);
  assert.equal(missingCookieRedirect('/workspace/sign-in', '', false), null);
  // The form relays run before a session exists.
  assert.equal(missingCookieRedirect('/workspace/sign-in/password', '', false), null);
  assert.equal(missingCookieRedirect('/workspace/sign-in/code', '', false), null);
  assert.equal(
    missingCookieRedirect('/workspace/sign-inx', '', false),
    '/workspace/sign-in?next=%2Fworkspace%2Fsign-inx',
  );
  assert.equal(missingCookieRedirect('/en', '', false), null);
});

test('cookie names follow the contract', () => {
  assert.equal(sessionCookieName(true), '__Host-nnk_session');
  assert.equal(sessionCookieName(false), 'nnk_session');
});

test('preference routes run without a session and return only to workspace pages', () => {
  assert.equal(missingCookieRedirect('/workspace/preferences/language', '?lang=vi', false), null);
  assert.equal(missingCookieRedirect('/workspace/preferences/sidebar', '', false), null);
  assert.equal(
    missingCookieRedirect('/workspace/preferencesx', '', false),
    '/workspace/sign-in?next=%2Fworkspace%2Fpreferencesx',
  );
  assert.equal(preferenceReturn('/workspace/sign-in?step=code'), '/workspace/sign-in?step=code');
  assert.equal(preferenceReturn('/workspace/settings/sessions'), '/workspace/settings/sessions');
  for (const bad of [
    null,
    '',
    'https://evil.test/workspace',
    '//evil.test',
    '/en',
    '/workspace/preferences/language?lang=vi',
    '/\\evil',
  ]) {
    assert.equal(preferenceReturn(bad), '/workspace', String(bad));
  }
});
