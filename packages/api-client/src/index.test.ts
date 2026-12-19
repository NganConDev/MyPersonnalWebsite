import assert from 'node:assert/strict';
import { test } from 'node:test';

import { createApiClient } from './index.ts';

const BASE = 'http://api.test/api/v1';

function respond(status: number, body: unknown, contentType = 'application/json'): typeof fetch {
  return async () =>
    new Response(JSON.stringify(body), { status, headers: { 'content-type': contentType } });
}

const readiness = (status: 'ready' | 'not_ready') => ({
  status,
  checks: { database: 'ok', migrations: status === 'ready' ? 'ok' : 'pending' },
  version: 'dev',
});

test('maps 200 readiness to an ok result', async () => {
  const api = createApiClient(BASE, { fetch: respond(200, readiness('ready')) });
  const result = await api.getReadiness();
  assert.equal(result.kind, 'ok');
  assert.equal(result.kind === 'ok' && result.status, 200);
  assert.equal(result.kind === 'ok' && result.data.status, 'ready');
});

test('keeps the documented 503 readiness body', async () => {
  const api = createApiClient(BASE, { fetch: respond(503, readiness('not_ready')) });
  const result = await api.getReadiness();
  assert.equal(result.kind, 'ok');
  assert.equal(result.kind === 'ok' && result.status, 503);
  assert.equal(result.kind === 'ok' && result.data.status, 'not_ready');
});

test('maps problem+json to a typed Problem', async () => {
  const problem = {
    type: 'about:blank',
    title: 'Not Found',
    status: 404,
    code: 'not_found',
    request_id: '0b6f1d2c-8a7e-4f61-9d6a-3f1e2b4c5d6e',
  };
  const api = createApiClient(BASE, {
    fetch: respond(404, problem, 'application/problem+json'),
  });
  const result = await api.getReadiness();
  assert.equal(result.kind, 'problem');
  assert.equal(result.kind === 'problem' && result.problem.code, 'not_found');
  assert.equal(result.kind === 'problem' && result.problem.request_id, problem.request_id);
});

test('maps network failure to unavailable', async () => {
  const api = createApiClient(BASE, {
    fetch: async () => {
      throw new TypeError('fetch failed');
    },
  });
  assert.deepEqual(await api.getReadiness(), { kind: 'unavailable' });
});

// Audit M06: only documented responses reach `ok`; everything else is `unavailable`.
const UNDOCUMENTED: Array<[string, typeof fetch]> = [
  ['an undocumented 502 JSON body', respond(502, {})],
  ['a 200 body missing required fields', respond(200, { status: 'ready', version: 'dev' })],
  ['a 200 body with an unknown status', respond(200, { ...readiness('ready'), status: 'maybe' })],
  ['a 200 non-JSON body', respond(200, readiness('ready'), 'text/html')],
  ['a 503 that is not a readiness body', respond(503, { message: 'upstream down' })],
  ['a malformed problem body', respond(500, { oops: true }, 'application/problem+json')],
];
for (const [name, fetchImpl] of UNDOCUMENTED) {
  test(`maps ${name} to unavailable`, async () => {
    const api = createApiClient(BASE, { fetch: fetchImpl });
    assert.deepEqual(await api.getReadiness(), { kind: 'unavailable' });
  });
}

test('liveness rejects a documented-looking body on an undocumented status', async () => {
  const api = createApiClient(BASE, { fetch: respond(503, { status: 'alive', version: 'dev' }) });
  assert.deepEqual(await api.getLiveness(), { kind: 'unavailable' });
});

test('a stalled upstream becomes unavailable within the deadline', async () => {
  const stalled: typeof fetch = (input) =>
    new Promise((_, reject) => {
      const signal = (input as Request).signal;
      signal.addEventListener('abort', () => reject(signal.reason));
    });
  const api = createApiClient(BASE, { fetch: stalled, timeoutMs: 50 });
  const started = Date.now();
  assert.deepEqual(await api.getReadiness(), { kind: 'unavailable' });
  assert.ok(Date.now() - started < 1000, 'deadline not applied');
});
