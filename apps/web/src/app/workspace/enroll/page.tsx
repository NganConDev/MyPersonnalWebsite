import { redirect } from 'next/navigation';

import { Icon } from '@/features/design-system/icons';
import { signInUrl } from '@/features/workspace/auth-flow';
import { AuthLayout } from '@/features/workspace/components/AuthLayout';
import { EnrollFlow, type Pending } from '@/features/workspace/components/EnrollFlow';
import { forward } from '@/features/workspace/forward';
import {
  apiBase,
  currentSession,
  fill,
  incomingNow,
  workspaceCopy,
} from '@/features/workspace/server';
import { zoned } from '@/features/workspace/time';

export const metadata = { title: 'Set up your authenticator' };

/**
 * Enrollment (T058, design-proposal §5.1a): the sign-in layout plus Sign out. Rust decides who may
 * be here; the page shows the pending key once the owner asks for it.
 */
export default async function EnrollPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const unavailable = (await searchParams).m === 'unavailable';
  const r = await currentSession();
  const { lang, t, zone } = await workspaceCopy();
  if (r.status === 401) redirect(signInUrl({ m: 'expired' }));
  const session = r.session;
  const finished = session?.level === 'full';
  let pending: Pending | null = null;

  if (session && !finished) {
    // A GET never starts enrollment: that is an unsafe request and needs the browser's Origin.
    const view = await forward(apiBase(), 'GET', '/auth/totp/enrollment', await incomingNow());
    if (view.status === 200) pending = view.body as Pending;
  }
  const at = pending?.expiresAt ? zoned(pending.expiresAt, zone, lang, { timeOnly: true }) : null;
  const expires = at ? fill(t.keyExpires, { time: `${at.text} ${at.label}` }) : null;

  return (
    <AuthLayout
      lang={lang}
      t={t}
      zone={zone}
      wide
      bar={
        session && (
          <form method="post" action="/workspace/sign-out">
            <input type="hidden" name="csrf" value={session.csrfToken} />
            <button type="submit" className="ws-btn ghost">
              <Icon name="SignOut" />
              {t.signOut}
            </button>
          </form>
        )
      }
    >
      <EnrollFlow
        pending={pending}
        expires={expires}
        finished={finished}
        unavailable={unavailable}
        csrf={session?.csrfToken ?? ''}
        t={t}
        icons={{
          loader: <Icon name="Loading" />,
          info: <Icon name="Info" />,
          copy: <Icon name="Copy" />,
          check: <Icon name="Copied" />,
          download: <Icon name="ResumeDownload" />,
        }}
      />
    </AuthLayout>
  );
}
