import { Suspense } from 'react';

import { Icon } from '@/features/design-system/icons';
import { Pill } from '@/features/workspace/components/Alert';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';
import { HealthCards, HealthSkeleton } from '@/features/workspace/overview/Health';
import { currentSession, fill, workspaceCopy } from '@/features/workspace/server';

export const metadata = { title: 'Overview' };

/**
 * Overview (design-proposal §5.2, FR-045, FR-053): live health from the API and this session's
 * security facts. Nothing here is sample data; a module without an API is not shown.
 */
export default async function OverviewPage() {
  const { session } = await currentSession();
  const { lang, t, zone } = await workspaceCopy();
  if (!session) return null;
  // The idle window as the API reports it. The API renews it at most once a minute (sessions.rs
  // validate_and_touch), so up to a minute may have passed: round up, or a 60-minute policy reads
  // 59 or 60 depending on timing (qa D-087-1). Near the absolute cap the smaller value is shown.
  const idle = Math.max(1, Math.ceil((Date.parse(session.idleExpiresAt) - Date.now()) / 60000));
  return (
    <main className="ws-main" id="main">
      <h1 className="ws-title">{t.overview}</h1>
      <section className="ws-section" aria-labelledby="health-h">
        <div className="ws-sectionhead">
          <h2 id="health-h">{t.systemHealth}</h2>
          <form method="get" action="/workspace">
            <button type="submit" className="ws-btn ghost">
              <Icon name="Refresh" />
              {t.refresh}
            </button>
          </form>
        </div>
        <Suspense fallback={<HealthSkeleton t={t} />}>
          <HealthCards t={t} lang={lang} zone={zone} />
        </Suspense>
      </section>
      <section className="ws-section" aria-labelledby="security-h">
        <div className="ws-sectionhead">
          <h2 id="security-h">{t.accountSecurity}</h2>
        </div>
        <div className="ws-card ws-panel">
          <dl className="ws-rows">
            <div>
              <dt>{t.twoStep}</dt>
              <dd>
                <Pill kind="ok" icon="Healthy">
                  {t.on}
                </Pill>
                <span className="ws-sub">{t.authenticatorApp}</span>
              </dd>
            </div>
            <div>
              <dt>{t.thisSession}</dt>
              <dd>
                {fill(t.signedInAt, { time: '' }).trim()}{' '}
                <ZonedTime value={session.signedInAt} zone={zone} lang={lang} />
              </dd>
            </div>
            <div>
              <dt>{t.sessionEnds}</dt>
              <dd>
                <ZonedTime value={session.absoluteExpiresAt} zone={zone} lang={lang} />{' '}
                <span className="ws-sub">{fill(t.orIdle, { minutes: idle })}</span>
              </dd>
            </div>
          </dl>
        </div>
      </section>
    </main>
  );
}
