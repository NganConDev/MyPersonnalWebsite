// Guards against unintended host exposure, network drift and credential spread in a resolved
// Compose config. Input: `docker compose config --format json` output. Returns a list of problems.
// Problems never echo environment values: the resolved config contains secrets.

export const RULES = {
  publisher: 'caddy',
  networks: {
    db: ['data'],
    migrate: ['data'],
    api: ['data', 'edge'],
    web: ['edge'],
    caddy: ['edge'],
  },
  // Never given to web (Feature 004 R10, R18 add the role and TOTP key variables).
  dbVars: [
    'DATABASE_URL',
    'POSTGRES_USER',
    'POSTGRES_PASSWORD',
    'POSTGRES_DB',
    'APP_DB_USER',
    'APP_DB_PASSWORD',
    'MIGRATION_DATABASE_URL',
    'MIGRATION_DB_USER',
    'MIGRATION_DB_PASSWORD',
    'RETENTION_DATABASE_URL',
    'RETENTION_DB_USER',
    'RETENTION_DB_PASSWORD',
    'TOTP_ENCRYPTION_KEY',
  ],
};

const sorted = (xs) => JSON.stringify([...xs].sort());

function urlUser(value) {
  try {
    return decodeURIComponent(new URL(value).username);
  } catch {
    return undefined;
  }
}

/**
 * @param {{ allowedHosts?: string[], expectedPorts?: string[], allowDbPublish?: boolean,
 *   production?: boolean }} opts
 */
export function check(
  config,
  { allowedHosts = ['127.0.0.1'], expectedPorts, allowDbPublish = false, production = false } = {},
) {
  const problems = [];
  const services = config?.services ?? {};

  if (sorted(Object.keys(services)) !== sorted(Object.keys(RULES.networks))) {
    problems.push(
      `services ${sorted(Object.keys(services))}, expected ${sorted(Object.keys(RULES.networks))}`,
    );
  }

  for (const [name, svc] of Object.entries(services)) {
    const ports = svc.ports ?? [];
    const dbDeps = allowDbPublish && name === 'db';
    if (ports.length && name !== RULES.publisher && !dbDeps) {
      problems.push(`${name} publishes host ports: ${ports.map((p) => p.published).join(', ')}`);
    }
    for (const p of ports) {
      if (!allowedHosts.includes(p.host_ip ?? '')) {
        problems.push(
          `${name} port ${p.published} binds ${p.host_ip || '0.0.0.0 (all interfaces)'}`,
        );
      }
      if (name === RULES.publisher && String(p.target) !== String(p.published)) {
        problems.push(`${name} port ${p.published} maps to target ${p.target}`);
      }
      if ((p.protocol ?? 'tcp') !== 'tcp') {
        problems.push(`${name} port ${p.published} uses protocol ${p.protocol}`);
      }
    }
    const published = ports.map((p) => String(p.published));
    if (new Set(published).size !== published.length) {
      problems.push(`${name} publishes a port twice: ${published.join(', ')}`);
    }
    const want = RULES.networks[name];
    const got = Object.keys(svc.networks ?? {});
    if (want && sorted(got) !== sorted(want)) {
      problems.push(`${name} networks ${sorted(got)}, expected ${sorted(want)}`);
    }
  }

  for (const key of Object.keys(services.web?.environment ?? {})) {
    if (RULES.dbVars.includes(key)) problems.push(`web receives database variable ${key}`);
  }

  const bootstrap = services.db?.environment?.POSTGRES_USER;
  const apiUser = urlUser(services.api?.environment?.DATABASE_URL ?? '');
  if (!apiUser) {
    problems.push('api DATABASE_URL is missing or not a URL');
  } else if (bootstrap && apiUser === bootstrap) {
    problems.push('api connects as the bootstrap superuser (POSTGRES_USER), not the app role');
  }

  // Feature 004 R10: schema changes only through the one-shot migrate service, as its own role.
  if (services.migrate) {
    const migrator = urlUser(services.migrate.environment?.MIGRATION_DATABASE_URL ?? '');
    if (!migrator) {
      problems.push('migrate MIGRATION_DATABASE_URL is missing or not a URL');
    } else if (bootstrap && migrator === bootstrap) {
      problems.push('migrate connects as the bootstrap superuser, not the migrator role');
    } else if (apiUser && migrator === apiUser) {
      problems.push('api connects as the migrator role');
    }
    if (services.migrate.ports?.length) problems.push('migrate publishes host ports');
  }
  for (const key of ['MIGRATION_DATABASE_URL', 'MIGRATION_DB_PASSWORD']) {
    if (services.api?.environment?.[key]) problems.push(`api receives migrator variable ${key}`);
  }

  if (production) {
    // An explicit http:// site address disables Caddy's automatic HTTPS (audit M01).
    const site = services.caddy?.environment?.SITE_ADDRESS ?? '';
    if (!site || site.startsWith('http://')) {
      problems.push(
        'caddy SITE_ADDRESS must not be http:// in production (disables automatic HTTPS)',
      );
    }
    for (const name of ['api', 'web']) {
      if (services[name]?.environment?.APP_ENV !== 'production') {
        problems.push(`${name} APP_ENV must be production`);
      }
    }
  }

  if (expectedPorts) {
    const got = (services[RULES.publisher]?.ports ?? []).map((p) => String(p.published));
    if (sorted(got) !== sorted(expectedPorts)) {
      problems.push(
        `${RULES.publisher} publishes ${sorted(got)}, expected ${sorted(expectedPorts)}`,
      );
    }
  }
  return problems;
}
