// Guards against unintended host port exposure and network drift in a resolved Compose config.
// Input: `docker compose config --format json` output. Returns a list of problems.

export const RULES = {
  publisher: 'caddy',
  networks: { db: ['data'], api: ['data', 'edge'], web: ['edge'], caddy: ['edge'] },
};

/** @param {{ allowedHosts?: string[], expectedPorts?: string[], allowDbPublish?: boolean }} opts */
export function check(
  config,
  { allowedHosts = ['127.0.0.1'], expectedPorts, allowDbPublish = false } = {},
) {
  const problems = [];
  const services = config?.services ?? {};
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
    }
    const published = ports.map((p) => String(p.published));
    if (new Set(published).size !== published.length) {
      problems.push(`${name} publishes a port twice: ${published.join(', ')}`);
    }
    const want = RULES.networks[name];
    const got = Object.keys(svc.networks ?? {}).sort();
    if (want && JSON.stringify(got) !== JSON.stringify([...want].sort())) {
      problems.push(`${name} networks ${JSON.stringify(got)}, expected ${JSON.stringify(want)}`);
    }
  }
  if (expectedPorts) {
    const got = (services[RULES.publisher]?.ports ?? []).map((p) => String(p.published)).sort();
    if (JSON.stringify(got) !== JSON.stringify([...expectedPorts].sort())) {
      problems.push(
        `${RULES.publisher} publishes ${JSON.stringify(got)}, expected ${JSON.stringify(expectedPorts)}`,
      );
    }
  }
  return problems;
}
