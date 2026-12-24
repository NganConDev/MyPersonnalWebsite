// T067 (US4): sessions form outcomes, and only well-formed ids reach the API.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Forwarded } from '../forward-core.ts';
import { afterRevoke, afterRevokeOthers, sessionId } from './sessions-flow.ts';

const r = (status: number, body: unknown = null): Forwarded => ({
  status,
  unavailable: status === 0,
  setCookies: [],
  retryAfter: null,
  csrfToken: null,
  body,
});

test('revoking: another session, the current one, an ended one, and failures', () => {
  assert.equal(afterRevoke(r(204), false), '/workspace/settings/sessions?m=revoked');
  assert.equal(afterRevoke(r(204), true), '/workspace/sign-in?m=signedOut');
  assert.equal(afterRevoke(r(404), false), '/workspace/settings/sessions?m=gone');
  assert.equal(afterRevoke(r(401), false), '/workspace/sign-in?m=expired');
  for (const s of [0, 403, 500])
    assert.equal(afterRevoke(r(s), false), '/workspace/settings/sessions?m=failed');
});

test('revoke-others reports the count only when the API gave one', () => {
  assert.equal(
    afterRevokeOthers(r(200, { revokedSessions: 2 })),
    '/workspace/settings/sessions?m=revokedOthers&n=2',
  );
  assert.equal(
    afterRevokeOthers(r(200, { revokedSessions: '2' })),
    '/workspace/settings/sessions?m=failed',
  );
  assert.equal(afterRevokeOthers(r(403)), '/workspace/settings/sessions?m=failed');
  assert.equal(afterRevokeOthers(r(401)), '/workspace/sign-in?m=expired');
});

test('only UUIDs are forwarded as session ids', () => {
  assert.equal(
    sessionId('0b6f4c2e-8d1a-4c3b-9e2f-5a6b7c8d9e0f'),
    '0b6f4c2e-8d1a-4c3b-9e2f-5a6b7c8d9e0f',
  );
  for (const bad of ['', 'x', '../auth/sign-out', '0b6f4c2e-8d1a-4c3b-9e2f-5a6b7c8d9e0f/x']) {
    assert.equal(sessionId(bad), null, bad);
  }
});
