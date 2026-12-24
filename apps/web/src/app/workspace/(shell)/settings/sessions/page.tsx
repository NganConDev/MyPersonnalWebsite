import { redirect } from 'next/navigation';

import { Icon } from '@/features/design-system/icons';
import { Alert } from '@/features/workspace/components/Alert';
import { InlineConfirm } from '@/features/workspace/components/InlineConfirm';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';
import { forward } from '@/features/workspace/forward';
import {
  apiBase,
  currentSession,
  fill,
  incomingNow,
  workspaceCopy,
} from '@/features/workspace/server';

export const metadata = { title: 'Sessions' };

type Summary = {
  id: string;
  browser: string;
  source: string;
  createdAt: string;
  lastSeenAt: string;
  current: boolean;
};

function valid(v: unknown): v is Summary[] {
  return (
    Array.isArray(v) &&
    v.every(
      (s) =>
        s &&
        typeof s.id === 'string' &&
        typeof s.browser === 'string' &&
        typeof s.source === 'string' &&
        typeof s.createdAt === 'string' &&
        typeof s.lastSeenAt === 'string' &&
        typeof s.current === 'boolean',
    )
  );
}

/** Sessions (US4, design-proposal §5.3): every live session, the current one first. */
export default async function SessionsPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t, zone } = await workspaceCopy();
  if (!session) return null;
  const r = await forward(apiBase(), 'GET', '/owner/sessions', await incomingNow());
  if (r.status === 401) redirect('/workspace/sign-in?m=expired');
  const list = r.status === 200 && valid(r.body) ? r.body : null;
  const count = Number(typeof sp.n === 'string' ? sp.n : NaN);
  const notice =
    sp.m === 'revoked' ? (
      <Alert kind="info">{t.revoked}</Alert>
    ) : sp.m === 'revokedOthers' && Number.isInteger(count) ? (
      <Alert kind="info">{fill(t.revokedOthers, { count })}</Alert>
    ) : sp.m === 'gone' ? (
      <Alert kind="info">{t.gone}</Alert>
    ) : sp.m === 'failed' ? (
      <Alert kind="error">{t.actionFailed}</Alert>
    ) : null;

  return (
    <main className="ws-main" id="main">
      <div className="ws-pagehead">
        <h1 className="ws-title">{t.sessions}</h1>
        <p className="ws-sub">{t.sessionsIntro}</p>
      </div>
      {notice}
      {!list ? (
        <Alert kind="error">{t.unavailable}</Alert>
      ) : (
        <>
          <ul className="ws-card ws-datarows" aria-label={t.sessions}>
            {list.map((s) => (
              <li key={s.id} className={s.current ? 'current' : undefined}>
                <div className="ws-datamain">
                  <p className="ws-strong">
                    <Icon name="Sessions" />
                    {s.browser || t.unknownBrowser}
                    {s.current && <span className="ws-pill ok ws-pill-sm">{t.thisDevice}</span>}
                  </p>
                  <dl className="ws-datameta">
                    <div>
                      <dt>{t.address}</dt>
                      <dd>{s.source}</dd>
                    </div>
                    <div>
                      <dt>{t.signedIn}</dt>
                      <dd>
                        <ZonedTime value={s.createdAt} zone={zone} lang={lang} />
                      </dd>
                    </div>
                    <div>
                      <dt>{t.lastActive}</dt>
                      <dd>
                        <ZonedTime value={s.lastSeenAt} zone={zone} lang={lang} />
                      </dd>
                    </div>
                  </dl>
                </div>
                <InlineConfirm
                  label={t.signOutSession}
                  question={s.current ? t.signOutThis : t.signOutSessionConfirm}
                  confirm={t.signOutSession}
                  cancelHint={t.cancel}
                  icon={<Icon name="SignOut" />}
                >
                  {(submit) => (
                    <form method="post" action="/workspace/settings/sessions/revoke">
                      <input type="hidden" name="csrf" value={session.csrfToken} />
                      <input type="hidden" name="id" value={s.id} />
                      {s.current && <input type="hidden" name="current" value="1" />}
                      {submit}
                    </form>
                  )}
                </InlineConfirm>
              </li>
            ))}
          </ul>
          {list.length > 1 ? (
            <InlineConfirm
              label={t.signOutOthers}
              question={t.signOutOthersConfirm}
              confirm={t.signOutOthers}
              cancelHint={t.cancel}
              icon={<Icon name="SignOut" />}
            >
              {(submit) => (
                <form method="post" action="/workspace/settings/sessions/revoke-others">
                  <input type="hidden" name="csrf" value={session.csrfToken} />
                  {submit}
                </form>
              )}
            </InlineConfirm>
          ) : (
            <p className="ws-sub">{t.noOthers}</p>
          )}
        </>
      )}
    </main>
  );
}
