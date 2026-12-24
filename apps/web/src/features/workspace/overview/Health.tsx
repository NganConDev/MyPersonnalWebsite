import { Icon } from '@/features/design-system/icons';

import { Alert, Pill } from '../components/Alert';
import { ZonedTime } from '../components/ZonedTime';
import { forward, type Incoming } from '../forward';
import { health, type Health as State, type Probe } from '../overview-state';
import { apiBase, type Copy } from '../server';

const NONE: Incoming = {
  cookie: null,
  origin: null,
  secFetchSite: null,
  forwardedFor: null,
  userAgent: null,
};

async function probe(path: '/health/live' | '/health/ready'): Promise<Probe> {
  // No cookies: the health checks are anonymous. A timeout or refused connection is "no response".
  const r = await forward(apiBase(), 'GET', path, NONE, { timeoutMs: 3000 });
  return r.unavailable ? null : { status: r.status, body: r.body };
}

/** Both checks, fetched together and taken as one state (FR-045). */
export async function checkHealth(): Promise<{ state: State; at: Date }> {
  const [live, ready] = await Promise.all([probe('/health/live'), probe('/health/ready')]);
  return { state: health(live, ready), at: new Date() };
}

type Row = [label: string, value: string];

function Card({
  title,
  icon,
  pill,
  rows,
}: {
  title: string;
  icon: 'Server' | 'Database';
  pill: React.ReactNode;
  rows: Row[];
}) {
  return (
    <section className="ws-card ws-hc" aria-label={title}>
      <div className="ws-hchead">
        <h3>
          <Icon name={icon} />
          {title}
        </h3>
        {pill}
      </div>
      <dl className="ws-kv">
        {rows.map(([k, v]) => (
          <div key={k}>
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

/** The API and Database cards, with any degraded or unavailable notice above them. */
export async function HealthCards({ t, lang, zone }: { t: Copy; lang: 'en' | 'vi'; zone: string }) {
  const { state: s, at } = await checkHealth();
  const apiPill =
    s.api.state === 'operational' ? (
      <Pill kind="ok" icon="Healthy">
        {t.operational}
      </Pill>
    ) : s.api.state === 'notResponding' ? (
      <Pill kind="bad" icon="Failed">
        {t.notResponding}
      </Pill>
    ) : (
      <Pill kind="unknown" icon="Unknown">
        {t.unknown}
      </Pill>
    );
  const dbPill =
    s.db.state === 'ready' ? (
      <Pill kind="ok" icon="Healthy">
        {t.ready}
      </Pill>
    ) : s.db.state === 'notReady' ? (
      <Pill kind="warn" icon="Warning">
        {t.notReady}
      </Pill>
    ) : (
      <Pill kind="unknown" icon="Unknown">
        {t.unknown}
      </Pill>
    );
  const migration = {
    ok: t.upToDate,
    pending: t.pending,
    failed: t.failedState,
    incompatible: t.incompatible,
  } as const;
  const dash = '—';
  return (
    <>
      {s.overall === 'degraded' && <Alert kind="warning">{t.degradedMessage}</Alert>}
      {s.overall === 'unavailable' && <Alert kind="error">{t.apiDownMessage}</Alert>}
      {s.overall === 'unknown' && <Alert kind="warning">{t.unknownMessage}</Alert>}
      <div className="ws-grid">
        <Card
          title={t.api}
          icon="Server"
          pill={apiPill}
          rows={[
            [
              t.liveness,
              s.api.state === 'operational'
                ? t.alive
                : s.api.state === 'notResponding'
                  ? t.notResponding
                  : t.unknown,
            ],
            [t.version, s.api.version ?? dash],
          ]}
        />
        <Card
          title={t.database}
          icon="Database"
          pill={dbPill}
          rows={[
            [
              t.connection,
              s.db.connection === 'ok'
                ? t.ok
                : s.db.connection === 'unavailable'
                  ? t.unavailableState
                  : t.unknown,
            ],
            [t.migrations, s.db.migrations ? migration[s.db.migrations] : t.unknown],
          ]}
        />
      </div>
      <p className="ws-checked">
        <Icon name="Time" />
        <span>
          {t.checkedAt.split('{time}')[0]}
          <ZonedTime value={at} zone={zone} lang={lang} seconds timeOnly />
        </span>
      </p>
    </>
  );
}

/** Loading: the same frame with placeholders, never earlier values (UX1). */
export function HealthSkeleton({ t }: { t: Copy }) {
  return (
    <div className="ws-grid" aria-busy="true">
      {[t.api, t.database].map((title) => (
        <section key={title} className="ws-card ws-hc skeleton" aria-label={title}>
          <div className="ws-hchead">
            <h3>{title}</h3>
            <span className="ws-pill unknown">
              <Icon name="Loading" className="ws-spinicon" />
              {t.checking}
            </span>
          </div>
          <div className="ws-bar" />
          <div className="ws-bar short" />
        </section>
      ))}
    </div>
  );
}
