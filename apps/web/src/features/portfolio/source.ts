/**
 * The only API paths the public site may read (FR-025, R6): public, read-only, no cookie.
 * Pure, so the contract test can assert it; `api.ts` builds every request from these.
 */
import type { Locale } from '../../content/model.ts';

const BASE = '/api/v1/public';

export const publicPath = {
  portfolio: (locale: Locale) => `${BASE}/portfolio?locale=${locale}`,
  project: (locale: Locale, slug: string) =>
    `${BASE}/projects/${encodeURIComponent(slug)}?locale=${locale}`,
  sitemap: () => `${BASE}/sitemap`,
};

/** `Cache-Control: public, max-age=30` upstream; the web data cache matches it (R6). */
export const REVALIDATE_SECONDS = 30;
export const CACHE_TAG = 'portfolio';

/**
 * The slug to redirect to when the record answered for another slug than the one asked for: the
 * API's 308 was followed somewhere (the data cache or the fetch layer), so the body is the current
 * project. This does not depend on seeing the 308 itself.
 */
export function movedTo(asked: string, answered: unknown): string | undefined {
  return typeof answered === 'string' &&
    answered !== asked &&
    /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(answered)
    ? answered
    : undefined;
}

/** A project slug from the Location of a 308: `/api/v1/public/projects/{slug}?locale=…`. */
export function slugFromLocation(location: string | null): string | undefined {
  if (!location) return undefined;
  const m = /\/public\/projects\/([^/?#]+)/.exec(location);
  if (!m) return undefined;
  try {
    const slug = decodeURIComponent(m[1]!);
    return /^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(slug) ? slug : undefined;
  } catch {
    return undefined;
  }
}
