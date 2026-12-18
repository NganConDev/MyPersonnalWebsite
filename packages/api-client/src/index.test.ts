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
