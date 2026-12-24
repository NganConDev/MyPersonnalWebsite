'use server';

import { cookies } from 'next/headers';
import { redirect } from 'next/navigation';

import { accountUrl, section, type Section } from './settings/account-flow.ts';
import { signInUrl, waitMinutes } from './auth-flow.ts';
import { forward, type Forwarded } from './forward.ts';
import { apiBase, field, incomingNow } from './server.ts';
import { parseSetCookie } from './set-cookie.ts';

/** What an account form shows after it runs (US5, design-proposal §5.1b and §5.3). */
export type AccountState =
  | { status: 'idle' }
  | { status: 'codes'; codes: string[] }
  | { status: 'policy'; violations: string[] }
  | { status: 'failed' | 'mismatch' | 'busy' | 'unavailable' }
  | { status: 'rate'; wait: number };

/** Stores the rotated session cookie the API returned. False if any cookie is malformed. */
async function keepCookies(r: Forwarded): Promise<boolean> {
  const jar = await cookies();
  for (const raw of r.setCookies) {
    const c = parseSetCookie(raw);
    if (!c) return false;
    jar.set(c.name, c.value, c.options);
  }
  return true;
}

const problemType = (r: Forwarded) => (r.body as { type?: unknown } | null)?.type;

/** The shared outcomes: signed out, reauthentication lapsed, throttled, unreachable. */
function common(r: Forwarded, at: Section): AccountState {
  if (r.status === 401) redirect(signInUrl({ m: 'expired' }));
  if (r.status === 403 && problemType(r) === 'about:blank#reauthentication-required') {
    redirect(accountUrl({ action: at, m: 'reauth' }));
  }
  if (r.status === 429) return { status: 'rate', wait: waitMinutes(r.retryAfter) };
  if (r.status === 503 && !r.unavailable) return { status: 'busy' };
  return { status: 'unavailable' };
}

/** "Confirm it's you": password and code, then back to the section that asked. */
export async function reauthenticate(_prev: AccountState, form: FormData): Promise<AccountState> {
  const next = section(field(form, 'next', 32));
  if (!next) return { status: 'unavailable' };
  const r = await forward(apiBase(), 'POST', '/auth/reauthenticate', await incomingNow(), {
    body: { password: field(form, 'password', 1024), code: field(form, 'code', 16) },
    csrfToken: field(form, 'csrf', 64),
  });
  if (r.status === 200) {
    if (!(await keepCookies(r))) return { status: 'unavailable' };
    redirect(accountUrl({ action: next }));
  }
  // A wrong password or code is the generic 401 from a valid session: say so, never which.
  if (r.status === 401 && (r.body as { code?: unknown } | null)?.code === 'auth_failed') {
    return { status: 'failed' };
  }
  return common(r, next);
}

export async function changePassword(_prev: AccountState, form: FormData): Promise<AccountState> {
  const password = field(form, 'newPassword', 1024);
  if (password !== field(form, 'confirmPassword', 1024)) return { status: 'mismatch' };
  const r = await forward(apiBase(), 'PUT', '/owner/account/password', await incomingNow(), {
    body: { newPassword: password },
    csrfToken: field(form, 'csrf', 64),
  });
  if (r.status === 200) {
    if (!(await keepCookies(r))) return { status: 'unavailable' };
    const n = (r.body as { revokedSessions?: unknown } | null)?.revokedSessions;
    redirect(accountUrl({ m: 'passwordChanged', n: typeof n === 'number' ? n : 0 }));
  }
  if (r.status === 422) {
    const v = (r.body as { violations?: unknown } | null)?.violations;
    const known = Array.isArray(v)
      ? v.filter((x) => ['too_short', 'too_long', 'common'].includes(x))
      : [];
    return { status: 'policy', violations: known };
  }
  return common(r, 'password');
}

/** New recovery codes come back in this response only: never in a URL, never again. */
export async function regenerateCodes(_prev: AccountState, form: FormData): Promise<AccountState> {
  const r = await forward(apiBase(), 'POST', '/owner/account/recovery-codes', await incomingNow(), {
    csrfToken: field(form, 'csrf', 64),
  });
  if (r.status === 201) {
    if (!(await keepCookies(r))) return { status: 'unavailable' };
    const codes = (r.body as { recoveryCodes?: unknown } | null)?.recoveryCodes;
    return Array.isArray(codes) && codes.every((c) => typeof c === 'string')
      ? { status: 'codes', codes }
      : { status: 'unavailable' };
  }
  return common(r, 'codes');
}

/** Starts a replacement authenticator; the old one keeps working until the new one verifies. */
export async function startReplacement(form: FormData): Promise<void> {
  const r = await forward(apiBase(), 'POST', '/auth/totp/enrollment', await incomingNow(), {
    csrfToken: field(form, 'csrf', 64),
  });
  if (r.status === 201) redirect(accountUrl({ action: 'authenticator' }));
  common(r, 'authenticator');
  redirect(accountUrl({ action: 'authenticator', m: 'unavailable' }));
}
