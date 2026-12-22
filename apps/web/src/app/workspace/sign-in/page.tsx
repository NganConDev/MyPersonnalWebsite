import { headers } from 'next/headers';
import Link from 'next/link';

import { Icon } from '@/features/design-system/icons';
import { message, type Message } from '@/features/workspace/auth-flow';
import { OtpField, PasswordField, TextField } from '@/features/workspace/components/fields';
import { SubmitButton } from '@/features/workspace/components/SubmitButton';
import { forward } from '@/features/workspace/forward';
import { SIGN_IN_CSRF_HEADER, safeReturnPath } from '@/features/workspace/gate';
import { type Copy, apiBase, fill, incomingFrom, workspaceCopy } from '@/features/workspace/server';

export const metadata = { title: 'Sign in' };

type Search = Promise<Record<string, string | string[] | undefined>>;

function Notice({ m, wait, t }: { m: Message | null; wait: number; t: Copy }) {
  if (!m) return <p className="ws-message" role="status" aria-live="polite" />;
  const text: Record<Message, string> = {
    failed: t.failed,
    rate: fill(t.rateLimited, { minutes: wait }),
    busy: t.busy,
    unavailable: t.unavailable,
    expired: t.expired,
    challenge: t.challengeExpired,
    signedOut: t.signedOut,
  };
  const problem = m === 'failed' || m === 'rate' || m === 'busy' || m === 'unavailable';
  return (
    <p className="ws-message feedback" role={problem ? 'alert' : 'status'}>
      <strong className={problem ? 'error with-icon' : 'info with-icon'}>
        <Icon name={problem ? 'Failed' : 'Private'} />
        {text[m]}
      </strong>
    </p>
  );
}

/**
 * Sign in (design-proposal §5.1): password, then code, on one page with no shell. Forms post to
 * route handlers that relay to Rust, so the page works without JavaScript (research R1 note).
 */
export default async function SignInPage({ searchParams }: { searchParams: Search }) {
  const sp = await searchParams;
  const { lang, t } = await workspaceCopy();
  const h = await headers();
  const next = safeReturnPath(typeof sp.next === 'string' ? sp.next : null);
  const wait = Number(typeof sp.wait === 'string' ? sp.wait : 1) || 1;
  let m = message(sp.m);
  let step: 'password' | 'code' = sp.step === 'code' ? 'code' : 'password';
  let csrf = '';

  if (step === 'code') {
    const r = await forward(apiBase(), 'GET', '/auth/challenge', incomingFrom(h));
    const token = (r.body as { csrfToken?: unknown } | null)?.csrfToken;
    if (r.status === 200 && typeof token === 'string') {
      csrf = token;
    } else {
      step = 'password';
      m = r.unavailable ? 'unavailable' : 'challenge';
    }
  }
  if (step === 'password') {
    // Set by proxy.ts from GET /auth/csrf on this very request; a client value is never kept.
    csrf = h.get(SIGN_IN_CSRF_HEADER) ?? '';
    if (!csrf) m = 'unavailable';
  }

  return (
    <div className="ws-auth" lang={lang}>
      <div className="ws-auth-bar" />
      <main className="ws-auth-main" id="main">
        <span className="ws-mark" aria-hidden="true">
          NNK
        </span>
        <h1>{step === 'code' ? t.codeTitle : t.signInTitle}</h1>
        {step === 'password' && <p className="ws-intro">{t.signInIntro}</p>}
        <Notice m={m} wait={wait} t={t} />
        {step === 'password' ? (
          <form className="ws-form" method="post" action="/workspace/sign-in/password">
            <input type="hidden" name="csrf" value={csrf} />
            <input type="hidden" name="next" value={next} />
            <TextField
              id="username"
              label={t.username}
              autoComplete="username"
              autoCapitalize="none"
              spellCheck={false}
              required
              maxLength={32}
            />
            <PasswordField
              id="password"
              label={t.password}
              show={t.showPassword}
              hide={t.hidePassword}
              autoComplete="current-password"
              required
              maxLength={128}
            />
            <SubmitButton label={t.signIn} pending={t.signingIn} />
          </form>
        ) : (
          <form className="ws-form" method="post" action="/workspace/sign-in/code">
            <input type="hidden" name="csrf" value={csrf} />
            <input type="hidden" name="next" value={next} />
            <OtpField id="code" label={t.code} required autoFocus />
            <SubmitButton label={t.verify} pending={t.signingIn} />
            <p className="ws-links">
              <Link className="text-link" href="/workspace/sign-in" prefetch={false}>
                {t.startOver}
              </Link>
            </p>
          </form>
        )}
      </main>
    </div>
  );
}
