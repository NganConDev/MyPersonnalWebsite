import Link from 'next/link';
import { redirect } from 'next/navigation';

import { Icon } from '@/features/design-system/icons';
import { Alert, Pill } from '@/features/workspace/components/Alert';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';
import { forward } from '@/features/workspace/forward';
import { eventNames, kindNames } from '@/features/workspace/locales/events';
import {
  apiBase,
  currentSession,
  incomingNow,
  requestNow,
  workspaceCopy,
} from '@/features/workspace/server';
import {
  eventPage,
  eventsQuery,
  groupOf,
  inGroup,
  pageHref,
  relative,
} from '@/features/workspace/settings/events-view';

import '@/features/admin/admin.css';

export const metadata = { title: 'Security activity' };

const BASE = '/workspace/settings/security';

/**
 * Security activity (US7, design-proposal §5.5): 25 events a page, newest first, with Newer and
 * Older. The list renders whole or not at all.
 */
export default async function SecurityPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t, zone } = await workspaceCopy();
  if (!session) return null;
  const r = await forward(
    apiBase(),
    'GET',
    `/owner/security-events${eventsQuery(sp)}`,
    await incomingNow(),
  );
  if (r.status === 401) redirect('/workspace/sign-in?m=expired');
  const group = groupOf(sp);
  const parsed = r.status === 200 ? eventPage(r.body) : null;
  const page = parsed && { ...parsed, items: inGroup(parsed.items, group) };
  const kinds = kindNames[lang];
  const names = eventNames[lang];
  const now = requestNow();
  const outcome = {
    success: (
      <Pill kind="ok" icon="Healthy">
        {t.success}
      </Pill>
    ),
    failure: (
      <Pill kind="bad" icon="Failed">
        {t.refused}
      </Pill>
    ),
    info: (
      <Pill kind="unknown" icon="Info">
        {t.info}
      </Pill>
    ),
  } as const;

  return (
    <main className="ws-main" id="main">
      <div className="ws-pagehead">
        <h1 className="ws-title">{t.security}</h1>
        <p className="ws-sub">{t.securityIntro}</p>
      </div>
      <nav className="adm-filters" aria-label={t.eventsFilter}>
        {(['all', 'content'] as const).map((g) => (
          <Link
            key={g}
            className="ws-link adm-filter"
            href={pageHref(BASE, {}, g)}
            prefetch={false}
            aria-current={g === group ? 'true' : undefined}
          >
            {g === 'all' ? t.eventsAll : t.eventsContent}
          </Link>
        ))}
      </nav>
      {!page ? (
        <div className="ws-section">
          <Alert kind="error">{t.unavailable}</Alert>
          <Link className="ws-btn secondary" href={BASE} prefetch={false}>
            <Icon name="Refresh" />
            {t.retry}
          </Link>
        </div>
      ) : page.items.length === 0 ? (
        <div className="ws-card ws-empty">
          <Icon name="SecurityActivity" />
          <p>{group === 'content' ? t.noContentEvents : t.noEvents}</p>
        </div>
      ) : (
        <>
          <ul className="ws-card ws-datarows ws-events" aria-label={t.security}>
            {page.items.map((e) => (
              <li key={e.id} data-event-id={e.id}>
                <div className="ws-datamain">
                  <p className="ws-strong">{names[e.type]}</p>
                  {e.subject && (
                    <p className="ws-hint">
                      {e.subject.title ? (
                        <>
                          {t.aboutItem} {kinds[e.subject.kind]}: <strong>{e.subject.title}</strong>
                        </>
                      ) : (
                        t.deletedKind.replace('{kind}', kinds[e.subject.kind])
                      )}
                    </p>
                  )}
                  <dl className="ws-datameta">
                    <div>
                      <dt>{t.when}</dt>
                      <dd>
                        {relative(e.occurredAt, now, lang)} ·{' '}
                        <ZonedTime value={e.occurredAt} zone={zone} lang={lang} />
                      </dd>
                    </div>
                    {(e.browser || e.source) && (
                      <div>
                        <dt>{t.source}</dt>
                        <dd>
                          {e.browser}
                          {e.browser && e.source && ' · '}
                          {e.source && <code>{e.source}</code>}
                        </dd>
                      </div>
                    )}
                  </dl>
                </div>
                <div className="ws-outcome">
                  <span className="sr-only">{t.outcome}: </span>
                  {outcome[e.outcome]}
                </div>
              </li>
            ))}
          </ul>
          {(page.prevCursor || page.nextCursor) && (
            <nav className="ws-pager" aria-label={t.eventsPager}>
              {page.prevCursor ? (
                <Link
                  className="ws-btn secondary"
                  href={pageHref(BASE, { after: page.prevCursor }, group)}
                  prefetch={false}
                >
                  <Icon name="Back" />
                  {t.newer}
                </Link>
              ) : (
                <span />
              )}
              {page.nextCursor && (
                <Link
                  className="ws-btn secondary"
                  href={pageHref(BASE, { before: page.nextCursor }, group)}
                  prefetch={false}
                >
                  {t.older}
                  <Icon name="Back" className="ws-flip" />
                </Link>
              )}
            </nav>
          )}
        </>
      )}
    </main>
  );
}
