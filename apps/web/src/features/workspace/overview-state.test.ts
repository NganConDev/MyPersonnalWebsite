// T060 (FR-045, SC-008): the Overview shows exactly what the health checks reported.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { health } from './overview-state.ts';

const live = { status: 200, body: { status: 'alive', version: '0.4.0' } };
const ready = (
  database: string,
  migrations: string,
  ok = database === 'ok' && migrations === 'ok',
) => ({
  status: ok ? 200 : 503,
  body: { status: ok ? 'ready' : 'not_ready', checks: { database, migrations }, version: '0.4.0' },
});

test('healthy: API alive with its version, database ready', () => {
  const h = health(live, ready('ok', 'ok'));
  assert.equal(h.overall, 'healthy');
  assert.deepEqual(h.api, { state: 'operational', version: '0.4.0' });
  assert.deepEqual(h.db, { state: 'ready', connection: 'ok', migrations: 'ok' });
});

test('degraded names each reported reason', () => {
  assert.deepEqual(health(live, ready('unavailable', 'pending')).db, {
    state: 'notReady',
    connection: 'unavailable',
    migrations: null,
  });
  for (const m of ['pending', 'failed', 'incompatible'] as const) {
    const h = health(live, ready('ok', m));
    assert.equal(h.overall, 'degraded', m);
    assert.deepEqual(h.db, { state: 'notReady', connection: 'ok', migrations: m });
  }
});

test('an absent API is unavailable and the database unknown, never an outage', () => {
  const h = health(null, null);
  assert.equal(h.overall, 'unavailable');
  assert.equal(h.api.state, 'notResponding');
  assert.equal(h.db.state, 'unknown');
  assert.equal(h.db.connection, null);
});

test('anything unparseable or contradictory is unknown', () => {
  for (const [l, r] of [
    [{ status: 200, body: 'alive' }, ready('ok', 'ok')],
    [{ status: 500, body: null }, ready('ok', 'ok')],
    [live, { status: 200, body: '<html>' }],
    [live, null],
    [
      live,
      { status: 200, body: { status: 'ready', checks: { database: 'ok', migrations: 'later' } } },
    ],
    [
      live,
      { status: 503, body: { status: 'not_ready', checks: { database: 'ok', migrations: 'ok' } } },
    ],
    [
      live,
      {
        status: 200,
        body: { status: 'ready', checks: { database: 'unavailable', migrations: 'ok' } },
      },
    ],
  ] as const) {
    const h = health(l, r);
    assert.equal(h.overall, 'unknown', JSON.stringify([l, r]));
    assert.equal(h.db.state, 'unknown');
  }
});

test('earlier values are never carried into a new state', () => {
  const before = health(live, ready('ok', 'ok'));
  const after = health(null, null);
  assert.notEqual(after.api.version, before.api.version);
  assert.equal(after.db.migrations, null);
});
