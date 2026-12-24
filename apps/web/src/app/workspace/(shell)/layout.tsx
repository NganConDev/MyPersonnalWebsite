import { headers } from 'next/headers';
import { redirect } from 'next/navigation';
import type { ReactNode } from 'react';

import { signInUrl } from '@/features/workspace/auth-flow';
import { ENROLL } from '@/features/workspace/gate';
import { Alert } from '@/features/workspace/components/Alert';
import { AuthLayout } from '@/features/workspace/components/AuthLayout';
import { currentSession, workspaceCopy } from '@/features/workspace/server';
import { WorkspaceShell } from '@/features/workspace/shell/WorkspaceShell';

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
      <AuthLayout lang={lang} t={t}>
        <Alert kind="error">{t.unavailable}</Alert>
      </AuthLayout>
    );
  }
  if (!r.session) {
    const path = (await headers()).get('x-pathname');
    redirect(signInUrl({ m: 'expired', next: path }));
  }
  if (r.session.level !== 'full') redirect(ENROLL);
  const { lang, t, zone } = await workspaceCopy();
  return (
    <WorkspaceShell session={r.session} lang={lang} t={t} zone={zone}>
      {children}
    </WorkspaceShell>
  );
}
