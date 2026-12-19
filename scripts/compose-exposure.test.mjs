// Regression: production must publish only Caddy, on loopback, once per port, with db isolated.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { check } from './compose-exposure.mjs';

const port = (published, host_ip = '127.0.0.1') => ({
  published: String(published),
  target: published,
  host_ip,
});
const good = () => ({
  services: {
    db: { networks: { data: null } },
    api: { networks: { data: null, edge: null } },
    web: { networks: { edge: null } },
    caddy: { networks: { edge: null }, ports: [port(8080), port(8443)] },
  },
});

test('the intended production shape passes', () => {
  assert.deepEqual(check(good(), { expectedPorts: ['8080', '8443'] }), []);
});
test('a published db port fails', () => {
  const c = good();
  c.services.db.ports = [port(5432)];
  assert.match(check(c).join(), /db publishes/);
});
test('the dev deps override may publish db on loopback only', () => {
  const c = good();
  c.services.db.ports = [port(5432)];
  assert.deepEqual(check(c, { allowDbPublish: true }), []);
  c.services.db.ports = [port(5432, '')];
  assert.match(check(c, { allowDbPublish: true }).join(), /all interfaces/);
});
test('a published api or web port fails', () => {
  for (const svc of ['api', 'web']) {
    const c = good();
    c.services[svc].ports = [port(3000)];
    assert.match(check(c).join(), new RegExp(`${svc} publishes`));
  }
});
test('binding all interfaces fails', () => {
  const c = good();
  c.services.caddy.ports = [port(8080, ''), port(8443)];
  assert.match(check(c).join(), /all interfaces/);
});
test('a duplicated merged port fails (the pre-fix production bug)', () => {
  const c = good();
  c.services.caddy.ports = [port(8080, ''), port(8080), port(8443)];
  assert.match(check(c).join(), /twice/);
});
test('missing or extra Caddy ports fail', () => {
  assert.match(check(good(), { expectedPorts: ['8080'] }).join(), /expected/);
});
test('db reachable from the edge network fails', () => {
  const c = good();
  c.services.db.networks.edge = null;
  assert.match(check(c).join(), /db networks/);
});
