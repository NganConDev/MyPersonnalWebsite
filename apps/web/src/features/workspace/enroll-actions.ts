'use server';

import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';

import { signInUrl, waitMinutes } from './auth-flow.ts';
import { forward } from './forward.ts';
import { apiBase, field, incomingNow } from './server.ts';
import { parseSetCookie } from './set-cookie.ts';

export type VerifyState =
  | { status: 'idle' }
  | { status: 'codes'; codes: string[] }
  | { status: 'failed' | 'expired' | 'busy' | 'unavailable' }
  | { status: 'rate'; wait: number };

/** The session's CSRF token, read server-side from Rust; never taken from the form. */
async function sessionCsrf(): Promise<string> {
  const r = await forward(apiBase(), 'GET', '/auth/session', await incomingNow());
  const token = (r.body as { csrfToken?: unknown } | null)?.csrfToken;
  if (r.status === 401) redirect(signInUrl({ m: 'expired' }));
  if (r.status !== 200 || typeof token !== 'string') throw new Error('session unavailable');
  return token;
}

/**
 * Step 2 and 3 of enrollment. Runs as a Server Action so the codes, which are shown only once,
 * come back in this response and never in a URL; works without JavaScript through React's
 * progressive enhancement.
 */
export async function verifyEnrollment(_prev: VerifyState, form: FormData): Promise<VerifyState> {
  let csrf: string;
  try {
    csrf = await sessionCsrf();
  } catch {
    return { status: 'unavailable' };
  }
  const incoming = await incomingNow();
  const r = await forward(apiBase(), 'POST', '/auth/totp/enrollment/verify', incoming, {
    body: { code: field(form, 'code', 16) },
    csrfToken: csrf,
  });
  if (r.status === 200) {
    const jar = await cookies();
    for (const raw of r.setCookies) {
      const c = parseSetCookie(raw);
      if (!c) return { status: 'unavailable' };
      jar.set(c.name, c.value, c.options);
    }
    const codes = (r.body as { recoveryCodes?: unknown } | null)?.recoveryCodes;
    return Array.isArray(codes) && codes.every((c) => typeof c === 'string')
      ? { status: 'codes', codes }
      : { status: 'unavailable' };
  }
  if (r.status === 429) return { status: 'rate', wait: waitMinutes(r.retryAfter) };
  // Replacing from Account: the 5-minute window lapsed, so confirm again (never "wrong code").
  if (
    r.status === 403 &&
    (r.body as { type?: unknown } | null)?.type === 'about:blank#reauthentication-required'
  ) {
    redirect('/workspace/settings/account?action=authenticator&m=reauth#account-authenticator');
  }
  if (r.unavailable || r.status >= 500) {
    return { status: r.status === 503 && !r.unavailable ? 'busy' : 'unavailable' };
  }
  // A refused code: if the key expired meanwhile, start a new one (design-proposal §5.1a).
  const view = await forward(apiBase(), 'GET', '/auth/totp/enrollment', incoming);
  if (view.status === 404) {
    await forward(apiBase(), 'POST', '/auth/totp/enrollment', incoming, { csrfToken: csrf });
    return { status: 'expired' };
  }
  if (view.status === 401) redirect(signInUrl({ m: 'expired' }));
  return { status: 'failed' };
}

/** Starts (or restarts) enrollment from a form post, which carries the browser's Origin. */
export async function startEnrollment(): Promise<void> {
  let csrf: string;
  try {
    csrf = await sessionCsrf();
  } catch {
    redirect('/workspace/enroll?m=unavailable');
  }
  const r = await forward(apiBase(), 'POST', '/auth/totp/enrollment', await incomingNow(), {
    csrfToken: csrf,
  });
  if (r.status === 401) redirect(signInUrl({ m: 'expired' }));
  redirect(r.status === 201 ? '/workspace/enroll' : '/workspace/enroll?m=unavailable');
}
