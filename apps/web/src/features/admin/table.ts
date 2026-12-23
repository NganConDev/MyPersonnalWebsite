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
 * Where the media picker's no-JavaScript link returns to. Only workspace paths are accepted so
 * the `return` parameter can't become an open redirect.
 */
export function pickerHref(field: string, returnTo: string): string | null {
  if (!/^[a-z][a-z0-9_.-]{0,63}$/i.test(field)) return null;
  if (!returnTo.startsWith('/workspace/') || returnTo.startsWith('//') || /[\\\r\n]/.test(returnTo))
    return null;
  return `/workspace/media?pick=${encodeURIComponent(field)}&return=${encodeURIComponent(returnTo)}`;
}
