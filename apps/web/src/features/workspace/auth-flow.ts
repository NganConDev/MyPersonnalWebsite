/**
 * Where each workspace form goes next (design-proposal §5.1). Pure, so every branch is tested.
 * Rust decides; this only maps its answer to a page and a whitelisted message code, never to
 * anything that says which credential was wrong.
 */
import type { Forwarded } from './forward-core.ts';
import { ENROLL, SIGN_IN, WORKSPACE, safeReturnPath } from './gate.ts';

export const MESSAGES = [
  'failed',
  'rate',
  'busy',
  'unavailable',
  'expired',
  'challenge',
  'signedOut',
] as const;
export type Message = (typeof MESSAGES)[number];

export function message(value: string | string[] | undefined): Message | null {
  return typeof value === 'string' && (MESSAGES as readonly string[]).includes(value)
    ? (value as Message)
    : null;
}

/** Minutes to show for `Retry-After` seconds, at least 1. */
export function waitMinutes(retryAfter: string | null): number {
  const secs = Number(retryAfter);
  return Number.isFinite(secs) && secs > 0 ? Math.max(1, Math.ceil(secs / 60)) : 1;
}

export type Step = 'code' | 'recovery';

export function signInUrl(opts: {
  step?: Step;
  m?: Message;
  wait?: number;
  next?: string | null;
}): string {
  const q = new URLSearchParams();
  if (opts.step) q.set('step', opts.step);
  if (opts.m) q.set('m', opts.m);
  if (opts.m === 'rate' && opts.wait) q.set('wait', String(opts.wait));
  const next = safeReturnPath(opts.next);
  if (next !== WORKSPACE) q.set('next', next);
  const s = q.toString();
  return s ? `${SIGN_IN}?${s}` : SIGN_IN;
}

function problem(r: Forwarded, step: Step | undefined, next: string | null): string {
  if (r.unavailable || r.status >= 500) {
    return signInUrl({
      step,
      m: r.status === 503 && !r.unavailable ? 'busy' : 'unavailable',
      next,
    });
  }
  if (r.status === 429)
    return signInUrl({ step, m: 'rate', wait: waitMinutes(r.retryAfter), next });
  return signInUrl({ step, m: 'failed', next });
}

function nextField(body: unknown): unknown {
  return body && typeof body === 'object' ? (body as { next?: unknown }).next : undefined;
}

/** After `POST /auth/sign-in`. */
export function afterPassword(r: Forwarded, next: string | null): string {
  if (r.status === 200 && nextField(r.body) === 'second_factor') {
    return signInUrl({ step: 'code', next });
  }
  if (r.status === 200 && nextField(r.body) === 'enroll') return ENROLL;
  return problem(r, undefined, next);
}

/** After `POST /auth/second-factor`. A recovery code leads to enrollment (FR-021). */
export function afterCode(r: Forwarded, next: string | null, step: Step = 'code'): string {
  if (r.status === 200 && nextField(r.body) === 'workspace') return safeReturnPath(next);
  if (r.status === 200 && nextField(r.body) === 'enroll') return ENROLL;
  return problem(r, step, next);
}

/** After `POST /auth/sign-out`: signed out, or the session was already gone. */
export function afterSignOut(r: Forwarded): string {
  if (r.status === 204 || r.status === 401) return signInUrl({ m: 'signedOut' });
  return WORKSPACE;
}
