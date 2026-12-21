import { previewEnabled, previewOrigin } from './features/design-system/access';
import { localized } from './features/design-system/locales/location';
import { cookieName, readPreference } from './features/design-system/preferences';
import { type NextRequest, NextResponse } from 'next/server';

/**
 * Per-request nonce CSP for HTML (research R9). Caddy sets the remaining security headers.
 * Based on the Next.js Content Security Policy guide.
 */
export function proxy(request: NextRequest) {
  const nonce = Buffer.from(crypto.randomUUID()).toString('base64');
  const isDev = process.env.NODE_ENV === 'development';
  const isProd = process.env.APP_ENV === 'production';

  const csp = [
    "default-src 'self'",
    `script-src 'self' 'nonce-${nonce}' 'strict-dynamic'${isDev ? " 'unsafe-eval'" : ''}`,
    `style-src 'self' 'nonce-${nonce}'`,
    "img-src 'self' blob: data:",
    "font-src 'self'",
    "connect-src 'self'",
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self'",
    "frame-ancestors 'none'",
    // Only over HTTPS; the plain-HTTP development origin must keep working.
    ...(isProd ? ['upgrade-insecure-requests'] : []),
  ].join('; ');

  const requestHeaders = new Headers(request.headers);
  requestHeaders.set('x-nonce', nonce);
  // Lets not-found pages pick their language; always overwritten, never trusted from the client.
  requestHeaders.set('x-pathname', request.nextUrl.pathname);
  requestHeaders.set('Content-Security-Policy', csp);

  const path = request.nextUrl.pathname;
  const entry = path === '/dev/design-system';
  const preview = entry || /^\/(en|vi)\/dev\/design-system$/.test(path);
  let response: NextResponse;
  if (path === '/') {
    // Feature 003 R1: the saved language picks the home page. Personalized by cookie, so it is
    // private, never stored, and varies by cookie for any cache in between.
    const lang = readPreference(
      'site',
      ...request.cookies.getAll(cookieName('site')).map((c) => c.value),
    );
    // Same origin as the request, so Next sends a relative Location.
    response = NextResponse.redirect(
      new URL('/' + lang + request.nextUrl.search, request.url),
      307,
    );
    response.headers.set('Vary', 'Cookie');
    response.headers.set('Cache-Control', 'private, no-store');
  } else if (preview && !previewEnabled()) {
    response = new NextResponse(null, { status: 404 });
  } else if (entry) {
    const lang = readPreference(
      'language',
      ...request.cookies.getAll('ds_language').map((c) => c.value),
    );
    response = NextResponse.redirect(
      new URL(localized(lang) + request.nextUrl.search, previewOrigin(request.headers)),
      307,
    );
  } else {
    response = NextResponse.next({ request: { headers: requestHeaders } });
  }
  if (preview) response.headers.set('Cache-Control', 'private, no-store');
  response.headers.set('Content-Security-Policy', csp);
  return response;
}

export const config = {
  matcher: [
    // Always, including prefetches: the root only ever redirects.
    '/',
    '/dev/design-system',
    '/en/dev/design-system',
    '/vi/dev/design-system',
    {
      source: '/((?!api|media/|_next/static|_next/image|favicon.ico).*)',
      missing: [
        { type: 'header', key: 'next-router-prefetch' },
        { type: 'header', key: 'purpose', value: 'prefetch' },
      ],
    },
  ],
};
