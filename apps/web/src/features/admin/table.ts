/** Filter links keep the other query parameters; the unfiltered view removes the key. */
export function filterHref(
  base: string,
  current: Record<string, string | undefined>,
  key: string,
  value: string | null,
): string {
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(current)) if (v && k !== key && k !== 'cursor') q.set(k, v);
  if (value) q.set(key, value);
  const s = q.toString();
  return s ? `${base}?${s}` : base;
}

/** Ordering is available only in the unfiltered view (C6). */
export function canReorder(current: Record<string, string | undefined>): boolean {
  return !Object.entries(current).some(([k, v]) => v && k !== 'cursor');
}

/** "Alpha CMS moved to position 2 of 9": 1-based, clamped. */
export function movedPosition(from: number, dir: 'up' | 'down', total: number): number {
  const to = dir === 'up' ? from - 1 : from + 1;
  return Math.min(Math.max(to, 1), total);
}

/**
 * F8: the one validator for every `return` / `next` path (link builder and the page or action that
 * reads it). Accepts only a same-origin path under `/workspace/`; rejects backslashes, control
 * characters (including tab), protocol-relative and absolute URLs; otherwise returns `fallback`.
 */
export function safeReturnPath(
  r: string | null | undefined,
  fallback = '/workspace/media',
): string {
  if (typeof r !== 'string' || r === '' || r.length > 2048) return fallback;
  if (/[\\\u0000-\u001f\u007f]/.test(r) || !r.startsWith('/') || r.startsWith('//'))
    return fallback;
  const base = 'http://workspace.invalid';
  let url: URL;
  try {
    url = new URL(r, base);
  } catch {
    return fallback;
  }
  if (url.origin !== base || !url.pathname.startsWith('/workspace/')) return fallback;
  return url.pathname + url.search + url.hash;
}

/** Where the media picker's no-JavaScript link returns to; null when `field` or `returnTo` is unsafe. */
export function pickerHref(field: string, returnTo: string): string | null {
  if (!/^[a-z][a-z0-9_.-]{0,63}$/i.test(field)) return null;
  const safe = safeReturnPath(returnTo, '');
  if (!safe) return null;
  return `/workspace/media?pick=${encodeURIComponent(field)}&return=${encodeURIComponent(safe)}`;
}

/** After a move the list reloads: focus the moved row's same-direction button, else the other. */
export function moveFocusTarget(dir: 'up' | 'down', index: number, total: number): 'up' | 'down' {
  if (dir === 'up') return index === 0 ? 'down' : 'up';
  return index === total - 1 ? 'up' : 'down';
}
