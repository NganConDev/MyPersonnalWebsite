import Link from 'next/link';
import { redirect } from 'next/navigation';

import { Icon } from '@/features/design-system/icons';
import { startReplacement } from '@/features/workspace/account-actions';
import { CodesForm, PasswordForm, ReauthPanel } from '@/features/workspace/components/AccountForms';
import { Alert } from '@/features/workspace/components/Alert';
import { EnrollFlow, type Pending } from '@/features/workspace/components/EnrollFlow';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';
import { forward } from '@/features/workspace/forward';
import {
  apiBase,
  currentSession,
  fill,
  incomingNow,
  requestNow,
  workspaceCopy,
} from '@/features/workspace/server';
import {
  accountMessage,
  accountUrl,
  count,
  isRecent,
  section,
  type Section,
} from '@/features/workspace/settings/account-flow';
import { zoned } from '@/features/workspace/time';

export const metadata = { title: 'Account' };

type Account = {
  username: string;
  createdAt: string;
  passwordChangedAt: string;
  totp: { verifiedAt?: string };
  recoveryCodes: { remaining: number; total: number };
};

function valid(b: unknown): Account | null {
  const a = b as Account | null;
  return a &&
    typeof a.username === 'string' &&
    typeof a.createdAt === 'string' &&
    typeof a.passwordChangedAt === 'string' &&
    a.totp &&
    typeof a.recoveryCodes?.remaining === 'number' &&
    typeof a.recoveryCodes?.total === 'number'
    ? a
    : null;
}

/**
 * Account (US5, design-proposal §5.3): read-only profile, then the three sensitive actions. Each
 * opens "Confirm it's you" in place (§5.1b) unless the owner confirmed in the last 5 minutes.
 */
export default async function AccountPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t, zone } = await workspaceCopy();
  if (!session) return null;
  const incoming = await incomingNow();
  const r = await forward(apiBase(), 'GET', '/owner/account', incoming);
  if (r.status === 401) redirect('/workspace/sign-in?m=expired');
  const account = r.status === 200 ? valid(r.body) : null;
  const open = section(sp.action);
  const m = accountMessage(sp.m);
  const recent = isRecent(session.reauthenticatedAt, requestNow());
  const date = (iso: string) => zoned(iso, zone, lang, { dateOnly: true })?.text ?? iso;

  let pending: Pending | null = null;
  if (account && open === 'authenticator' && recent) {
    const view = await forward(apiBase(), 'GET', '/auth/totp/enrollment', incoming);
    if (view.status === 200) pending = view.body as Pending;
  }

  /** The section's opener, its reauthentication, or its form. */
  const body = (s: Section, form: React.ReactNode, opener: string) =>
    open !== s ? (
      <Link className="ws-btn secondary" href={accountUrl({ action: s })} prefetch={false}>
        {opener}
      </Link>
    ) : recent ? (
      form
    ) : (
      <ReauthPanel next={s} csrf={session.csrfToken} t={t} />
    );

  return (
    <main className="ws-main" id="main">
      <div className="ws-pagehead">
        <h1 className="ws-title">{t.account}</h1>
        <p className="ws-sub">{t.accountIntro}</p>
      </div>
      {m === 'passwordChanged' && (
        <Alert kind="info">{fill(t.passwordChanged, { n: count(sp.n) })}</Alert>
      )}
      {m === 'replaced' && <Alert kind="info">{t.authenticatorReplaced}</Alert>}
      {m === 'unavailable' && <Alert kind="error">{t.unavailable}</Alert>}
      {!account ? (
        <div className="ws-section">
          <Alert kind="error">{t.unavailable}</Alert>
          <Link className="ws-btn secondary" href={accountUrl({})} prefetch={false}>
            <Icon name="Refresh" />
            {t.retry}
          </Link>
        </div>
      ) : (
        <>
          <section className="ws-section" aria-labelledby="profile-h">
            <div className="ws-sectionhead">
              <h2 id="profile-h">{t.profile}</h2>
            </div>
            <div className="ws-card ws-panel">
              <dl className="ws-rows">
                <div>
                  <dt>{t.username}</dt>
                  <dd>{account.username}</dd>
                </div>
                <div>
                  <dt>{t.accountCreated}</dt>
                  <dd>
                    <ZonedTime value={account.createdAt} zone={zone} lang={lang} dateOnly />
                  </dd>
                </div>
              </dl>
            </div>
          </section>

          <section className="ws-section" id="account-password" aria-labelledby="password-h">
            <div className="ws-sectionhead">
              <h2 id="password-h">{t.changePassword}</h2>
            </div>
            <div className="ws-card ws-panel ws-stack">
              <p className="ws-sub">
                {fill(t.passwordLastChanged, { date: date(account.passwordChangedAt) })}
              </p>
              {m === 'reauth' && open === 'password' && (
                <Alert kind="warning">{t.reauthAgain}</Alert>
              )}
              {body('password', <PasswordForm csrf={session.csrfToken} t={t} />, t.changePassword)}
            </div>
          </section>

          <section className="ws-section" id="account-authenticator" aria-labelledby="totp-h">
            <div className="ws-sectionhead">
              <h2 id="totp-h">{t.authenticatorTitle}</h2>
            </div>
            <div className="ws-card ws-panel ws-stack">
              <p className="ws-sub">
                {account.totp.verifiedAt
                  ? fill(t.authenticatorOn, { date: date(account.totp.verifiedAt) })
                  : t.unknown}
              </p>
              {m === 'reauth' && open === 'authenticator' && (
                <Alert kind="warning">{t.reauthAgain}</Alert>
              )}
              {body(
                'authenticator',
                <div className="ws-replace">
                  <p className="ws-sub">{t.replaceIntro}</p>
                  <EnrollFlow
                    pending={pending}
                    expires={
                      pending?.expiresAt
                        ? fill(t.keyExpires, {
                            time: (() => {
                              const z = zoned(pending.expiresAt, zone, lang, { timeOnly: true });
                              return z ? `${z.text} ${z.label}` : '';
                            })(),
                          })
                        : null
                    }
                    finished={false}
                    unavailable={false}
                    csrf={session.csrfToken}
                    t={t}
                    nested
                    start={startReplacement}
                    doneHref={accountUrl({ m: 'replaced' })}
                    icons={{
                      loader: <Icon name="Loading" />,
                      info: <Icon name="Info" />,
                      copy: <Icon name="Copy" />,
                      check: <Icon name="Copied" />,
                      download: <Icon name="ResumeDownload" />,
                    }}
                  />
                </div>,
                t.replaceAuthenticator,
              )}
            </div>
          </section>

          <section className="ws-section" id="account-codes" aria-labelledby="codes-h">
            <div className="ws-sectionhead">
              <h2 id="codes-h">{t.recoveryCodesTitle}</h2>
            </div>
            <div className="ws-card ws-panel ws-stack">
              <p className="ws-sub">
                {fill(t.codesRemaining, {
                  remaining: account.recoveryCodes.remaining,
                  total: account.recoveryCodes.total,
                })}
              </p>
              {account.recoveryCodes.remaining <= 2 && open !== 'codes' && (
                <Alert kind="warning" live={false}>
                  {t.codesLow}
                </Alert>
              )}
              {m === 'reauth' && open === 'codes' && <Alert kind="warning">{t.reauthAgain}</Alert>}
              {body('codes', <CodesForm csrf={session.csrfToken} t={t} />, t.generateCodes)}
            </div>
          </section>
        </>
      )}
    </main>
  );
}
