import type { AdminCopy } from './copy.ts';

export type SaveStatus = 'loading' | 'saving' | 'unsaved' | 'saved' | 'clean';

/** §5.3 action bar status text. */
export function saveStatus(s: {
  loading?: boolean;
  saving?: boolean;
  dirty: boolean;
  savedAt?: string | null;
}): SaveStatus {
  if (s.loading) return 'loading';
  if (s.saving) return 'saving';
  if (s.dirty) return 'unsaved';
  return s.savedAt ? 'saved' : 'clean';
}

export function statusText(status: SaveStatus, t: AdminCopy, savedAt?: string | null): string {
  switch (status) {
    case 'loading':
      return t.loading;
    case 'saving':
      return t.saving;
    case 'unsaved':
      return t.unsaved;
    case 'saved':
      return `${t.savedAt} ${savedAt ?? ''}`.trim();
    case 'clean':
      return t.clean;
  }
}

/** Save draft is the primary button until the form is clean (§5.3). */
export const saveIsPrimary = (status: SaveStatus) => status === 'unsaved' || status === 'saving';

/**
 * An in-app link click the guard should intercept: same-origin, plain left click, same tab,
 * not a download or hash-only change.
 */
export function interceptable(
  a: {
    href: string;
    target?: string;
    download?: boolean;
  },
  ev: { button: number; metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; altKey: boolean },
  here: { origin: string; pathname: string; search: string },
): URL | null {
  if (ev.button !== 0 || ev.metaKey || ev.ctrlKey || ev.shiftKey || ev.altKey) return null;
  if (a.target && a.target !== '_self') return null;
  if (a.download) return null;
  let url: URL;
  try {
    url = new URL(a.href, here.origin);
  } catch {
    return null;
  }
  if (url.origin !== here.origin) return null;
  if (url.pathname === here.pathname && url.search === here.search) return null;
  return url;
}
