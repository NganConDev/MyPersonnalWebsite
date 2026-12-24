/**
 * Forwards a workspace request to the Rust API over the internal network (research R1, R7).
 * It only relays: the raw `Cookie` header (never parsed), the browser's `Origin` and
 * `Sec-Fetch-Site` (never filled in), Caddy's single `X-Forwarded-For` value, and the CSRF token
 * the form carried. Every decision is made in Rust. Responses are never cached.
 *
 * Import through `./forward.ts`, which is server-only. This file stays importable by unit tests.
 */

export type Incoming = {
  cookie: string | null;
  origin: string | null;
  secFetchSite: string | null;
  forwardedFor: string | null;
  userAgent: string | null;
};

export type Forwarded = {
  /** 0 when the API could not be reached. */
  status: number;
  unavailable: boolean;
  /** Raw `Set-Cookie` values, unchanged. */
  setCookies: string[];
  retryAfter: string | null;
  /** The `X-CSRF-Token` response header (only `GET /auth/csrf` sends one). */
  csrfToken: string | null;
  body: unknown;
};

export type ForwardOptions = {
  body?: unknown;
  csrfToken?: string;
  fetchImpl?: typeof fetch;
  timeoutMs?: number;
};

// The identity routes, plus the two read-only health checks the Overview shows (FR-045).
// A query, where one is needed (event paging), is limited to plain names and values.
const ALLOWED = /^(\/(auth|owner)\/[A-Za-z0-9/_-]*(\?[A-Za-z0-9=&._-]*)?|\/health\/(live|ready))$/;

export async function forward(
  internalBase: string,
  method: 'GET' | 'POST' | 'PUT' | 'DELETE',
  path: string,
  incoming: Incoming,
  { body, csrfToken, fetchImpl = fetch, timeoutMs = 5000 }: ForwardOptions = {},
): Promise<Forwarded> {
  if (!ALLOWED.test(path) || path.includes('..') || path.includes('//')) {
    throw new Error(`refused forward path: ${path}`);
  }
  const headers = new Headers({ accept: 'application/json' });
  if (incoming.cookie) headers.set('cookie', incoming.cookie);
  if (incoming.origin) headers.set('origin', incoming.origin);
  if (incoming.secFetchSite) headers.set('sec-fetch-site', incoming.secFetchSite);
  if (incoming.forwardedFor) headers.set('x-forwarded-for', incoming.forwardedFor);
  if (incoming.userAgent) headers.set('user-agent', incoming.userAgent);
  if (csrfToken) headers.set('x-csrf-token', csrfToken);
  if (body !== undefined) headers.set('content-type', 'application/json');

  let response: Response;
  try {
    response = await fetchImpl(new URL(`/api/v1${path}`, internalBase).toString(), {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      cache: 'no-store',
      redirect: 'manual',
      signal: AbortSignal.timeout(timeoutMs),
    });
  } catch {
    return {
      status: 0,
      unavailable: true,
      setCookies: [],
      retryAfter: null,
      csrfToken: null,
      body: null,
    };
  }
  const type = response.headers.get('content-type') ?? '';
  let parsed: unknown = null;
  if (type.includes('json')) {
    try {
      parsed = await response.json();
    } catch {
      parsed = null;
    }
  }
  return {
    status: response.status,
    unavailable: false,
    setCookies: response.headers.getSetCookie(),
    retryAfter: response.headers.get('retry-after'),
    csrfToken: response.headers.get('x-csrf-token'),
    body: parsed,
  };
}
