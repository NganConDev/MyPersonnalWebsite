import { headers } from 'next/headers';
import Link from 'next/link';

import { Icon } from '@/features/design-system/icons';
import { message, signInUrl, type Message } from '@/features/workspace/auth-flow';
import { Alert, AlertSlot } from '@/features/workspace/components/Alert';
import { AuthLayout } from '@/features/workspace/components/AuthLayout';
import { OtpField, PasswordField, TextField } from '@/features/workspace/components/fields';
import { SubmitButton } from '@/features/workspace/components/SubmitButton';
import { forward } from '@/features/workspace/forward';
import { SIGN_IN_CSRF_HEADER, safeReturnPath } from '@/features/workspace/gate';
import { type Copy, apiBase, fill, incomingFrom, workspaceCopy } from '@/features/workspace/server';

export const metadata = { title: 'Sign in' };

type Search = Promise<Record<string, string | string[] | undefined>>;

function Notice({ m, wait, t }: { m: Message | null; wait: number; t: Copy }) {
  if (!m) return <AlertSlot />;
  const text: Record<Message, string> = {
    failed: t.failed,
    rate: fill(t.rateLimited, { minutes: wait }),
    busy: t.busy,
    unavailable: t.unavailable,
    expired: t.expired,
    challenge: t.challengeExpired,
    signedOut: t.signedOut,
  };
  const kind =
    m === 'failed' || m === 'unavailable' ? 'error' : m === 'signedOut' ? 'info' : 'warning';
  return <Alert kind={kind}>{text[m]}</Alert>;
}

/**
 * Sign in (design-proposal §5.1): password, then code, on one page with no shell. Forms post to
 * route handlers that relay to Rust, so the page works without JavaScript (research R1 note).
 */
export default async function SignInPage({ searchParams }: { searchParams: Search }) {
  const sp = await searchParams;
  const { lang, t, zone } = await workspaceCopy();
  const h = await headers();
  const next = safeReturnPath(typeof sp.next === 'string' ? sp.next : null);
  const wait = Number(typeof sp.wait === 'string' ? sp.wait : 1) || 1;
  let m = message(sp.m);
  let step: 'password' | 'code' | 'recovery' =
    sp.step === 'code' ? 'code' : sp.step === 'recovery' ? 'recovery' : 'password';
  let csrf = '';

  if (step !== 'password') {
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

  const loader = <Icon name="Loading" />;
  return (
    <AuthLayout lang={lang} t={t} zone={zone}>
      <div className="ws-authhead">
        <h1>{step === 'password' ? t.signInTitle : t.codeTitle}</h1>
        <p className="ws-sub">
          {step === 'password' ? t.signInIntro : step === 'code' ? t.codeIntro : t.recoveryHint}
        </p>
      </div>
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
            invalid={m === 'failed'}
          />
          <PasswordField
            id="password"
            label={t.password}
            show={t.showPassword}
            hide={t.hidePassword}
            autoComplete="current-password"
            required
            maxLength={128}
            invalid={m === 'failed'}
          />
          <SubmitButton label={t.signIn} pending={t.signingIn} loader={loader} />
        </form>
      ) : (
        <form className="ws-form" method="post" action="/workspace/sign-in/code">
          <input type="hidden" name="csrf" value={csrf} />
          <input type="hidden" name="next" value={next} />
          {step === 'code' ? (
            <OtpField id="code" label={t.code} required autoFocus invalid={m === 'failed'} />
          ) : (
            <TextField
              id="recoveryCode"
              label={t.recoveryCode}
              autoComplete="off"
              autoCapitalize="characters"
              spellCheck={false}
              required
              maxLength={29}
              placeholder="XXXX-XXXX-XXXX-XXXX-XXXX"
              autoFocus
              invalid={m === 'failed'}
            />
          )}
          <SubmitButton label={t.verify} pending={t.verifying} loader={loader} />
          <p className="ws-links">
            <Link
              className="ws-link"
              href={signInUrl({ step: step === 'code' ? 'recovery' : 'code', next })}
              prefetch={false}
            >
              {step === 'code' ? t.useRecovery : t.useCode}
            </Link>
            <Link className="ws-link" href="/workspace/sign-in" prefetch={false}>
              {t.startOver}
            </Link>
          </p>
        </form>
      )}
      <p className="ws-foot">
        <Icon name="Private" />
        {t.privateArea}
      </p>
    </AuthLayout>
  );
}
