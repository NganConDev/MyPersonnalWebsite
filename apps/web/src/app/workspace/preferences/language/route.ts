import { back, preferenceCookie } from '@/features/workspace/preferences';

/** The workspace language (R14, ws_language): a link, so it works without JavaScript. */
export function GET(request: Request): Response {
  const url = new URL(request.url);
  const lang = url.searchParams.get('lang');
  const valid = lang === 'en' || lang === 'vi';
  return back(
    url.searchParams.get('next'),
    valid ? preferenceCookie('ws_language', lang, request) : null,
  );
}
