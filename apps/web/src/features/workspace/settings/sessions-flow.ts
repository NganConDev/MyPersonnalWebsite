/**
 * Where a sessions form goes after the API answers (US4). Pure, so it is unit-tested.
 */
import type { Forwarded } from '../forward-core.ts';

export const SESSIONS = '/workspace/settings/sessions';
export type SessionsMessage = 'revoked' | 'revokedOthers' | 'gone' | 'failed';

const at = (m: SessionsMessage, count?: number) =>
  `${SESSIONS}?m=${m}${count === undefined ? '' : `&n=${count}`}`;

/** After `DELETE /owner/sessions/{id}`. `current`: the form revoked the session making it. */
export function afterRevoke(r: Forwarded, current: boolean): string {
  if (r.status === 401) return '/workspace/sign-in?m=expired';
  if (r.status === 204) return current ? '/workspace/sign-in?m=signedOut' : at('revoked');
  if (r.status === 404) return at('gone');
  return at('failed');
}

/** After `POST /owner/sessions/revoke-others`. */
export function afterRevokeOthers(r: Forwarded): string {
  if (r.status === 401) return '/workspace/sign-in?m=expired';
  const n = (r.body as { revokedSessions?: unknown } | null)?.revokedSessions;
  if (r.status === 200 && typeof n === 'number' && Number.isInteger(n) && n >= 0) {
    return at('revokedOthers', n);
  }
  return at('failed');
}

/** A session id as the API issues it; anything else is never forwarded. */
export function sessionId(raw: string): string | null {
  return /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(raw) ? raw : null;
}
