import { currentSession, workspaceCopy } from '@/features/workspace/server';

export const metadata = { title: 'Overview' };

function when(iso: string, lang: 'en' | 'vi'): string {
  return new Intl.DateTimeFormat(lang === 'vi' ? 'vi-VN' : 'en-GB', {
    dateStyle: 'medium',
    timeStyle: 'short',
  }).format(new Date(iso));
}

/**
 * MVP Overview: who is signed in and how to sign out. The shell, health states and settings
 * pages arrive with US3–US7.
 */
export default async function OverviewPage() {
  const { session } = await currentSession();
  const { lang, t } = await workspaceCopy();
  if (!session) return null;
  return (
    <main className="ws-page" id="main" lang={lang}>
      <h1>{t.overview}</h1>
      <p className="ws-intro">{t.mvpIntro}</p>
      <dl className="ws-rows">
        <div>
          <dt>{t.username}</dt>
          <dd>{session.username}</dd>
        </div>
        <div>
          <dt>{t.signedInSince}</dt>
          <dd>
            <time dateTime={session.signedInAt}>{when(session.signedInAt, lang)}</time>
          </dd>
        </div>
        <div>
          <dt>{t.sessionEnds}</dt>
          <dd>
            <time dateTime={session.absoluteExpiresAt}>
              {when(session.absoluteExpiresAt, lang)}
            </time>
          </dd>
        </div>
      </dl>
      <form method="post" action="/workspace/sign-out">
        <input type="hidden" name="csrf" value={session.csrfToken} />
        <button type="submit" className="action secondary">
          {t.signOut}
        </button>
      </form>
    </main>
  );
}
