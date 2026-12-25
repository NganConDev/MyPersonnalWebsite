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
 * May the data cache answer for this project slug? Only when the (cached, 30 s) listing still
 * shows it as a project with a case study. A slug that left the listing was renamed, made private
 * or archived: its record must come straight from the API (a 308 or 404), because Next keeps a
 * cached 200 and never replaces it with a non-2xx answer.
 */
export function trustCache(
  listed: readonly { slug: string; hasCaseStudy?: boolean }[],
  slug: string,
): boolean {
  return listed.some((p) => p.slug === slug && p.hasCaseStudy === true);
}

/**
 * Reads a project with the listing and the cached project read started together (one round trip
 * on a cold page instead of two). The cached answer is used only when the listing still trusts
 * the slug; otherwise it is discarded and the uncached read decides (a 308 or 404 must be seen).
 * The discarded promise is given a handler up front, so its rejection is never unhandled.
 */
export async function lookupProject<L extends { slug: string; hasCaseStudy?: boolean }, R>(
  slug: string,
  reads: {
    listing: () => Promise<readonly L[]>;
    cached: () => Promise<R>;
    fresh: () => Promise<R>;
  },
): Promise<R> {
  const listing = reads.listing();
  const cached = reads.cached();
  cached.catch(() => undefined);
  listing.catch(() => undefined);
  if (trustCache(await listing, slug)) return cached;
  return reads.fresh();
}

/**
 * The slug to redirect to when the record answered for another slug than the one asked for: the
 * API's 308 was followed or replaced by a cached 200 (local repro: `redirect: 'manual'` does surface the
 * 308; the culprit is the data cache keeping an earlier 200, see `trustCache`), so the body is the current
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
