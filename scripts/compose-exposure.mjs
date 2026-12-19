// Guards against unintended host exposure, network drift and credential spread in a resolved
// Compose config. Input: `docker compose config --format json` output. Returns a list of problems.
// Problems never echo environment values: the resolved config contains secrets.

export const RULES = {
  publisher: 'caddy',
  networks: { db: ['data'], api: ['data', 'edge'], web: ['edge'], caddy: ['edge'] },
  dbVars: [
    'DATABASE_URL',
    'POSTGRES_USER',
    'POSTGRES_PASSWORD',
    'POSTGRES_DB',
    'APP_DB_USER',
    'APP_DB_PASSWORD',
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
