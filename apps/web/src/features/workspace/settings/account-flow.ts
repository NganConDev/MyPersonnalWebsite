/**
 * Account (US5): the page's URL state. Which section is open (`action`), the one-line outcome
 * (`m`, `n`), and whether the session is recent. Pure, so it is unit-tested.
 */
export const ACCOUNT = '/workspace/settings/account';
export const SECTIONS = ['password', 'authenticator', 'codes'] as const;
export type Section = (typeof SECTIONS)[number];
export const ACCOUNT_MESSAGES = ['passwordChanged', 'replaced', 'reauth', 'unavailable'] as const;
export type AccountMessage = (typeof ACCOUNT_MESSAGES)[number];

/** Level `recent` lasts 5 minutes after reauthentication (contracts § Conventions). */
export const RECENT_MS = 5 * 60 * 1000;

export function section(v: unknown): Section | null {
  return typeof v === 'string' && (SECTIONS as readonly string[]).includes(v)
    ? (v as Section)
    : null;
}

export function accountMessage(v: unknown): AccountMessage | null {
  return typeof v === 'string' && (ACCOUNT_MESSAGES as readonly string[]).includes(v)
    ? (v as AccountMessage)
    : null;
}

/** A count from the URL: a small non-negative integer, else 0. */
export function count(v: unknown): number {
  return typeof v === 'string' && /^\d{1,3}$/.test(v) ? Number(v) : 0;
}

/** The section's element id: prefixed, so it never collides with a form field's id. */
export function anchor(s: Section): string {
  return `account-${s}`;
}

export function accountUrl(q: { action?: Section; m?: AccountMessage; n?: number }): string {
  const p = new URLSearchParams();
  if (q.action) p.set('action', q.action);
  if (q.m) p.set('m', q.m);
  if (q.n !== undefined) p.set('n', String(q.n));
  const s = p.toString();
  return `${ACCOUNT}${s ? `?${s}` : ''}${q.action ? `#${anchor(q.action)}` : ''}`;
}

/** Whether a sensitive action can run now, without "Confirm it's you" first. */
export function isRecent(reauthenticatedAt: string | undefined, now: number): boolean {
  if (!reauthenticatedAt) return false;
  const at = Date.parse(reauthenticatedAt);
  return !Number.isNaN(at) && at <= now + 1000 && now - at < RECENT_MS;
}
