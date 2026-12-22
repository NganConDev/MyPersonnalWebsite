import { headers } from 'next/headers';
import { redirect } from 'next/navigation';
import type { ReactNode } from 'react';

import { signInUrl } from '@/features/workspace/auth-flow';
import { ENROLL } from '@/features/workspace/gate';
import { currentSession, workspaceCopy } from '@/features/workspace/server';

/**
 * The authoritative check for every workspace page (T054, FR-017, FR-002, FR-009): Rust answers
 * `GET /auth/session` on each render. No session: sign in. Enrollment only: enroll. Unreachable:
 * nothing is rendered but the outage message.
 */
export default async function ShellLayout({ children }: { children: ReactNode }) {
  const r = await currentSession();
  if (r.unavailable || r.status >= 500) {
    const { lang, t } = await workspaceCopy();
    return (
      <main className="ws-page" id="main" lang={lang}>
        <p className="feedback" role="alert">
          <strong className="error">{t.unavailable}</strong>
        </p>
      </main>
    );
  }
  if (!r.session) {
    const path = (await headers()).get('x-pathname');
    redirect(signInUrl({ m: 'expired', next: path }));
  }
  if (r.session.level !== 'full') redirect(ENROLL);
  return children;
}
