/**
 * Workspace UI preferences (plan: preference cookies). They hold no secret and grant nothing:
 * SameSite=Lax, Path=/workspace, one year, Secure over HTTPS. Values are validated on read too.
 */
import { preferenceReturn } from './gate';

const YEAR = 60 * 60 * 24 * 365;

export function preferenceCookie(name: string, value: string, request: Request): string {
  const https =
    request.headers.get('x-forwarded-proto') === 'https' ||
    new URL(request.url).protocol === 'https:';
  return `${name}=${value}; Path=/workspace; Max-Age=${YEAR}; SameSite=Lax${https ? '; Secure' : ''}`;
}

/** 303 back to the page the control was on, setting `cookie` when there is one. */
export function back(next: string | null, cookie: string | null): Response {
  const h = new Headers({ location: preferenceReturn(next), 'cache-control': 'private, no-store' });
  if (cookie) h.append('set-cookie', cookie);
  return new Response(null, { status: 303, headers: h });
}
