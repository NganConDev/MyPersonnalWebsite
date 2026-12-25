// T030 [V:F]: the forwarder relays, it never decides. Rust owns every check (research R1, R7).
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { forward, type Incoming } from './forward-core.ts';

type Call = { url: string; init: RequestInit };

function only(calls: Call[]): Call {
  assert.equal(calls.length, 1);
  return calls[0] as Call;
}

function stub(response: Response) {
  const calls: Call[] = [];
  const fetchImpl = (async (url: string | URL, init?: RequestInit) => {
    calls.push({ url: String(url), init: init ?? {} });
    return response;
  }) as typeof fetch;
  return { calls, fetchImpl };
}

const incoming = (over: Partial<Incoming> = {}): Incoming => ({
  cookie: '__Host-nnk_session=s3ss10n; site_language=en',
  origin: 'https://example.test',
  secFetchSite: 'same-origin',
  forwardedFor: '203.0.113.9',
  userAgent: 'Mozilla/5.0 Firefox/140.0',
  ...over,
});

const ok = () => {
  const headers = new Headers({ 'content-type': 'application/json' });
  headers.append('set-cookie', '__Host-nnk_session=abc; Path=/; HttpOnly; Secure; SameSite=Strict');
  headers.append('set-cookie', '__Host-nnk_challenge=; Path=/; Max-Age=0; HttpOnly; Secure');
  return new Response(JSON.stringify({ next: 'workspace' }), { status: 200, headers });
};

test('relays Set-Cookie byte for byte, every cookie', async () => {
  const { fetchImpl } = stub(ok());
  const res = await forward('http://api:8080', 'POST', '/auth/sign-in', incoming(), {
    fetchImpl,
    body: { username: 'owner' },
  });
  assert.deepEqual(res.setCookies, [
    '__Host-nnk_session=abc; Path=/; HttpOnly; Secure; SameSite=Strict',
    '__Host-nnk_challenge=; Path=/; Max-Age=0; HttpOnly; Secure',
  ]);
  assert.equal(res.status, 200);
  assert.deepEqual(res.body, { next: 'workspace' });
});

test('forwards the raw Cookie header without reading it, and the CSRF token as given', async () => {
  const { calls, fetchImpl } = stub(ok());
  await forward('http://api:8080', 'POST', '/auth/sign-out', incoming(), {
    fetchImpl,
    csrfToken: 't0k3n',
  });
  const h = new Headers(only(calls).init.headers);
  assert.equal(h.get('cookie'), '__Host-nnk_session=s3ss10n; site_language=en');
  assert.equal(h.get('x-csrf-token'), 't0k3n');
  assert.equal(h.get('origin'), 'https://example.test');
  assert.equal(h.get('sec-fetch-site'), 'same-origin');
  assert.equal(h.get('x-forwarded-for'), '203.0.113.9');
  assert.equal(only(calls).url, 'http://api:8080/api/v1/auth/sign-out');
});

test('never fills in a missing Origin or Sec-Fetch-Site', async () => {
  const { calls, fetchImpl } = stub(ok());
  await forward(
    'http://api:8080',
    'POST',
    '/auth/sign-in',
    incoming({ origin: null, secFetchSite: null }),
    { fetchImpl },
  );
  const h = new Headers(only(calls).init.headers);
  assert.equal(h.get('origin'), null);
  assert.equal(h.get('sec-fetch-site'), null);
});

test('sends no client X-Forwarded-* except the single address Caddy set', async () => {
  const { calls, fetchImpl } = stub(ok());
  await forward('http://api:8080', 'GET', '/auth/session', incoming(), { fetchImpl });
  const h = new Headers(only(calls).init.headers);
  const forwarded = [...h.keys()].filter((k) => k.startsWith('x-forwarded-'));
  assert.deepEqual(forwarded, ['x-forwarded-for']);
  // A chain is passed through unchanged, so Rust refuses it; the forwarder never picks one.
  const chain = stub(ok());
  await forward(
    'http://api:8080',
    'GET',
    '/auth/session',
    incoming({ forwardedFor: '1.1.1.1, 2.2.2.2' }),
    {
      fetchImpl: chain.fetchImpl,
    },
  );
  assert.equal(
    new Headers(only(chain.calls).init.headers).get('x-forwarded-for'),
    '1.1.1.1, 2.2.2.2',
  );
});

test('uses no-store, a timeout, and no redirects', async () => {
  const { calls, fetchImpl } = stub(ok());
  await forward('http://api:8080', 'GET', '/auth/session', incoming(), { fetchImpl });
  assert.equal(only(calls).init.cache, 'no-store');
  assert.equal(only(calls).init.redirect, 'manual');
  assert.ok(only(calls).init.signal instanceof AbortSignal);
});

test('an unreachable API is "unavailable", never a guess', async () => {
  const fetchImpl = (async () => {
    throw new Error('ECONNREFUSED');
  }) as typeof fetch;
  const res = await forward('http://api:8080', 'GET', '/auth/session', incoming(), { fetchImpl });
  assert.equal(res.status, 0);
  assert.equal(res.unavailable, true);
  assert.deepEqual(res.setCookies, []);
});

test('only /auth/, /owner/ and the two health checks are forwarded', async () => {
  const { fetchImpl } = stub(ok());
  for (const path of ['/health/live', '/health/ready']) {
    assert.equal(
      (await forward('http://api:8080', 'GET', path, incoming(), { fetchImpl })).status,
      200,
    );
  }
  const paged = '/owner/security-events?limit=25&before=1766473350000000.7';
  assert.equal(
    (await forward('http://api:8080', 'GET', paged, incoming(), { fetchImpl })).status,
    200,
  );
  const media = '/owner/media?kind=image&q=b%E1%BB%A9c%20%E1%BA%A3nh&cursor=1766473350000000.a';
  assert.equal(
    (await forward('http://api:8080', 'GET', media, incoming(), { fetchImpl })).status,
    200,
  );
  for (const path of [
    '/owner/media?q=a%2Fb',
    '/owner/media?q=a%5Cb',
    '/owner/media?q=a%00b',
    '/owner/security-events?x=%2F..',
    '/owner/security-events?a=b#c',
    '/health/ready?x=1',
    '/health',
    '/health/ready/x',
    '/health/../auth/x',
    '//evil.test/x',
    '/auth/../health/ready',
    'http://x',
  ]) {
    await assert.rejects(
      forward('http://api:8080', 'GET', path, incoming(), { fetchImpl }),
      /forward path/,
      path,
    );
  }
});
