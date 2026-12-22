/**
 * Workspace routing facts shared by `proxy.ts`, the layout and the sign-in page (research R14,
 * R19). The proxy redirect is only a fast path; the authoritative check is `GET /auth/session`
 * in the workspace layout, and Rust decides every request.
 */

export const WORKSPACE = '/workspace';
export const SIGN_IN = '/workspace/sign-in';
export const ENROLL = '/workspace/enroll';

/** Request header carrying the pre-sign-in token from `proxy.ts` to the sign-in page. The proxy
 * always removes a client-sent value first. */
export const SIGN_IN_CSRF_HEADER = 'x-nnk-sign-in-csrf';

/** Session cookie name (contracts/auth-api.md § Cookies). */
export function sessionCookieName(production: boolean): string {
  return production ? '__Host-nnk_session' : 'nnk_session';
}

export function isWorkspacePath(path: string): boolean {
  return path === WORKSPACE || path.startsWith(`${WORKSPACE}/`);
}

/** Pages that work without a session. */
export const PREFERENCES = '/workspace/preferences';

export function isPublicWorkspacePath(path: string): boolean {
  // The sign-in page and its form relays (password, code) run before any session exists, and so
  // do the preference routes, which only set a UI cookie (ws_language, ws_sidebar).
  return (
    path === SIGN_IN ||
    path.startsWith(`${SIGN_IN}/`) ||
    path === PREFERENCES ||
    path.startsWith(`${PREFERENCES}/`)
  );
}

/** Headers on every workspace response (R19). */
export const WORKSPACE_HEADERS: Record<string, string> = {
  'Cache-Control': 'private, no-store',
  Vary: 'Cookie',
  'X-Robots-Tag': 'noindex, nofollow',
};

/**
 * A safe return path: same-origin, under /workspace, no scheme, host, backslash or control
 * character. Anything else becomes the Overview.
 */
export function safeReturnPath(candidate: string | null | undefined): string {
  if (!candidate) return WORKSPACE;
  if (!candidate.startsWith('/') || candidate.startsWith('//')) return WORKSPACE;
  if (/[\\\u0000-\u001f\u007f]/.test(candidate)) return WORKSPACE;
  let url: URL;
  try {
    url = new URL(candidate, 'http://workspace.invalid');
  } catch {
    return WORKSPACE;
  }
  if (url.origin !== 'http://workspace.invalid') return WORKSPACE;
  if (!isWorkspacePath(url.pathname) || isPublicWorkspacePath(url.pathname)) return WORKSPACE;
  return url.pathname + url.search;
}

/** Where a preference route returns: the same-origin workspace page it came from, sign-in
 * included, never another preference route. */
export function preferenceReturn(candidate: string | null | undefined): string {
  if (!candidate || !candidate.startsWith('/') || candidate.startsWith('//')) return WORKSPACE;
  if (/[\\\u0000-\u001f\u007f]/.test(candidate)) return WORKSPACE;
  let url: URL;
  try {
    url = new URL(candidate, 'http://workspace.invalid');
  } catch {
    return WORKSPACE;
  }
  if (url.origin !== 'http://workspace.invalid' || !isWorkspacePath(url.pathname)) return WORKSPACE;
  if (url.pathname === PREFERENCES || url.pathname.startsWith(`${PREFERENCES}/`)) return WORKSPACE;
  return url.pathname + url.search;
}

/** The fast-path redirect for a request without a session cookie, or null to continue. */
export function missingCookieRedirect(path: string, search: string, hasCookie: boolean) {
  if (!isWorkspacePath(path) || isPublicWorkspacePath(path) || hasCookie) return null;
  const next = safeReturnPath(path + search);
  return next === WORKSPACE ? SIGN_IN : `${SIGN_IN}?next=${encodeURIComponent(next)}`;
}
