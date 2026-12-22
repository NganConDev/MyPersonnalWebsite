import { redirect } from 'next/navigation';

import { signInUrl } from '@/features/workspace/auth-flow';
import { EnrollFlow, type Pending } from '@/features/workspace/components/EnrollFlow';
import { forward } from '@/features/workspace/forward';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '@/features/workspace/server';

export const metadata = { title: 'Set up your authenticator' };

/**
 * Enrollment (T058, design-proposal §5.1a): no shell, only Sign out. Rust decides who may be
 * here; the page shows the pending key, starting one if none is pending.
 */
export default async function EnrollPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const unavailable = (await searchParams).m === 'unavailable';
  const r = await currentSession();
  const { lang, t } = await workspaceCopy();
  if (r.status === 401) redirect(signInUrl({ m: 'expired' }));
  const session = r.session;
  const finished = session?.level === 'full';
  let pending: Pending | null = null;

  if (session && !finished) {
    // A GET never starts enrollment: that is an unsafe request and needs the browser's Origin.
    const view = await forward(apiBase(), 'GET', '/auth/totp/enrollment', await incomingNow());
    if (view.status === 200) pending = view.body as Pending;
  }

  return (
    <div className="ws-auth" lang={lang}>
      <div className="ws-auth-bar">
        {session && (
          <form method="post" action="/workspace/sign-out">
            <input type="hidden" name="csrf" value={session.csrfToken} />
            <button type="submit" className="text-link ws-toggle">
              {t.signOut}
            </button>
          </form>
        )}
      </div>
      <main className="ws-auth-main ws-enroll" id="main">
        <span className="ws-mark" aria-hidden="true">
          NNK
        </span>
        <EnrollFlow pending={pending} finished={finished} unavailable={unavailable} t={t} />
      </main>
    </div>
  );
}
