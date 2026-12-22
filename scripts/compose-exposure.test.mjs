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
    db: {
      networks: { data: null },
      environment: {
        POSTGRES_USER: 'platform',
        POSTGRES_PASSWORD: 'x',
        APP_DB_USER: 'platform_app',
      },
    },
    api: {
      networks: { data: null, edge: null },
      environment: { DATABASE_URL: 'postgres://platform_app:y@db:5432/platform' },
    },
    migrate: {
      networks: { data: null },
      environment: { MIGRATION_DATABASE_URL: 'postgres://platform_migrator:z@db:5432/platform' },
    },
    web: { networks: { edge: null }, environment: { APP_ENV: 'production' } },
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

test('a missing or extra service fails', () => {
  const missing = good();
  delete missing.services.db;
  assert.match(check(missing).join(), /services/);
  const extra = good();
  extra.services.adminer = { networks: { data: null } };
  assert.match(check(extra).join(), /services/);
});
test('a changed Caddy target or protocol fails', () => {
  const c = good();
  c.services.caddy.ports = [{ ...port(8080), target: 80 }, port(8443)];
  assert.match(check(c).join(), /target/);
  const u = good();
  u.services.caddy.ports = [port(8080), { ...port(8443), protocol: 'udp' }];
  assert.match(check(u).join(), /protocol/);
});
test('web must not receive database variables', () => {
  const c = good();
  c.services.web.environment.DATABASE_URL = 'postgres://platform_app:y@db/platform';
  assert.match(check(c).join(), /web receives database variable/);
});
test('the api must not connect as the bootstrap superuser (H04)', () => {
  const c = good();
  c.services.api.environment.DATABASE_URL = 'postgres://platform:x@db:5432/platform';
  const problems = check(c).join();
  assert.match(problems, /bootstrap/);
  assert.doesNotMatch(problems, /:x@/, 'never echo credentials');
});
test('production mode rejects an HTTP site address and a non-production APP_ENV (M01)', () => {
  const prod = good();
  prod.services.caddy.environment = { SITE_ADDRESS: 'localhost:8443' };
  prod.services.api.environment.APP_ENV = 'production';
  assert.deepEqual(check(prod, { production: true }), []);
  const http = structuredClone(prod);
  http.services.caddy.environment.SITE_ADDRESS = 'http://localhost:8080';
  assert.match(check(http, { production: true }).join(), /automatic HTTPS/);
  const env = structuredClone(prod);
  env.services.web.environment.APP_ENV = 'development';
  assert.match(check(env, { production: true }).join(), /web APP_ENV/);
});
test('Feature 004: the api never connects as, or holds the secrets of, the migrator', () => {
  const same = good();
  same.services.migrate.environment.MIGRATION_DATABASE_URL =
    'postgres://platform_app:y@db:5432/platform';
  assert.match(check(same).join(), /api connects as the migrator/);
  const leak = good();
  leak.services.api.environment.MIGRATION_DATABASE_URL = 'postgres://platform_migrator:z@db/p';
  assert.match(check(leak).join(), /api receives migrator variable/);
  const boot = good();
  boot.services.migrate.environment.MIGRATION_DATABASE_URL = 'postgres://platform:x@db/p';
  const problems = check(boot).join();
  assert.match(problems, /migrate connects as the bootstrap/);
  assert.doesNotMatch(problems, /:x@/, 'never echo credentials');
});
test('Feature 004: migrate stays on the data network and web gets no TOTP key', () => {
  const c = good();
  c.services.migrate.networks.edge = null;
  assert.match(check(c).join(), /migrate networks/);
  const w = good();
  w.services.web.environment.TOTP_ENCRYPTION_KEY = 'k';
  assert.match(check(w).join(), /web receives database variable TOTP_ENCRYPTION_KEY/);
});
