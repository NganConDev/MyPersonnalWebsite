/**
 * The Overview's health state (FR-045, SC-008) from one `/health/live` and one `/health/ready`
 * response, taken together at one time. Only what the API reported is shown: an absent API is
 * never a database outage, and anything unparseable is unknown.
 */
export type Probe = { status: number; body: unknown } | null; // null: no response

export type Migration = 'ok' | 'pending' | 'failed' | 'incompatible';
export type Health = {
  overall: 'healthy' | 'degraded' | 'unavailable' | 'unknown';
  api: { state: 'operational' | 'notResponding' | 'unknown'; version: string | null };
  db: {
    state: 'ready' | 'notReady' | 'unknown';
    connection: 'ok' | 'unavailable' | null;
    migrations: Migration | null;
  };
};

const MIGRATIONS = ['ok', 'pending', 'failed', 'incompatible'] as const;
const obj = (v: unknown): Record<string, unknown> | null =>
  v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : null;
const version = (v: unknown) => (typeof v === 'string' && v.length <= 64 ? v : null);

export function health(live: Probe, ready: Probe): Health {
  const unknownDb = { state: 'unknown', connection: null, migrations: null } as const;
  if (!live) {
    return {
      overall: 'unavailable',
      api: { state: 'notResponding', version: null },
      db: unknownDb,
    };
  }
  const l = obj(live.body);
  if (live.status !== 200 || l?.status !== 'alive') {
    return { overall: 'unknown', api: { state: 'unknown', version: null }, db: unknownDb };
  }
  const api = { state: 'operational', version: version(l.version) } as const;
  const r = obj(ready?.body);
  const checks = obj(r?.checks);
  const connection =
    checks?.database === 'ok' ? 'ok' : checks?.database === 'unavailable' ? 'unavailable' : null;
  const migrations = (MIGRATIONS as readonly unknown[]).includes(checks?.migrations)
    ? (checks!.migrations as Migration)
    : null;
  if (!ready || !connection || !migrations) return { overall: 'unknown', api, db: unknownDb };
  if (ready.status === 200 && r?.status === 'ready' && connection === 'ok' && migrations === 'ok') {
    return { overall: 'healthy', api, db: { state: 'ready', connection, migrations } };
  }
  if (
    ready.status === 503 &&
    r?.status === 'not_ready' &&
    !(connection === 'ok' && migrations === 'ok')
  ) {
    // While the database is down the API reports migrations as pending; it cannot know them.
    return {
      overall: 'degraded',
      api,
      db: { state: 'notReady', connection, migrations: connection === 'ok' ? migrations : null },
    };
  }
  return { overall: 'unknown', api, db: unknownDb };
}
