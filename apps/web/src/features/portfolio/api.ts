import 'server-only';

import { connection } from 'next/server';
import { cache } from 'react';

import type { Locale } from '../../content/model.ts';
import { apiBase } from '../workspace/server.ts';
import type { PublicPortfolio, PublicProject, SitemapEntry } from './map.ts';
import {
  CACHE_TAG,
  movedTo,
  publicPath,
  REVALIDATE_SECONDS,
  slugFromLocation,
  lookupProject,
} from './source.ts';

/**
 * Public portfolio reads (FR-025, R6): server side only, no cookie, `GET` of `source.ts` paths,
 * cached 30 s. There is no fallback to file content: an unreachable API is an error page, not
 * stale or sample content.
 */
export class PublicApiError extends Error {}

/**
 * `fresh` skips the data cache. Next never replaces a cached 200 with a 308 or 404 (only 2xx are
 * stored), so a cached project would be served forever after it moved or was withdrawn; those
 * lookups must not read the cache (see `trustCache`).
 */
async function read(path: string, init?: { manual?: boolean; fresh?: boolean }): Promise<Response> {
  // Render at request time, never at build: the image build has no API (R6). Unlike
  // `dynamic = 'force-dynamic'`, this keeps the fetch data cache below.
  await connection();
  let res: Response;
  try {
    res = await fetch(`${apiBase()}${path}`, {
      method: 'GET',
      headers: { accept: 'application/json' },
      redirect: init?.manual ? 'manual' : 'follow',
      ...(init?.fresh
        ? { cache: 'no-store' as const }
        : { next: { revalidate: REVALIDATE_SECONDS, tags: [CACHE_TAG] } }),
    });
  } catch {
    throw new PublicApiError('public portfolio API unreachable');
  }
  return res;
}

async function json<T>(res: Response): Promise<T> {
  if (!res.ok) throw new PublicApiError(`public portfolio API answered ${res.status}`);
  return (await res.json()) as T;
}

export const getPortfolio = cache(async (locale: Locale): Promise<PublicPortfolio> =>
  json<PublicPortfolio>(await read(publicPath.portfolio(locale))),
);

export type ProjectResult =
  { kind: 'ok'; project: PublicProject } | { kind: 'redirect'; slug: string } | { kind: 'missing' };

/** One project: `308` from an old slug is reported, not followed here, so the page can redirect. */
export const getProject = cache(async (locale: Locale, slug: string): Promise<ProjectResult> => {
  // The listing (cached, always refreshed by a 200) says whether the slug is still a public
  // project with a case study. Only then may the cached record be used.
  const path = publicPath.project(locale, slug);
  const res = await lookupProject(slug, {
    listing: async () => (await getPortfolio(locale)).projects,
    cached: () => read(path, { manual: true }),
    fresh: () => read(path, { manual: true, fresh: true }),
  });
  if (res.status === 308 || res.status === 301) {
    const to = slugFromLocation(res.headers.get('location'));
    return to && to !== slug ? { kind: 'redirect', slug: to } : { kind: 'missing' };
  }
  if (res.status === 404) return { kind: 'missing' };
  const project = await json<PublicProject>(res);
  // A followed 308 answers with the current project: still a redirect for the visitor.
  const to = movedTo(slug, project.slug);
  return to ? { kind: 'redirect', slug: to } : { kind: 'ok', project };
});

export const getSitemap = cache(async (): Promise<SitemapEntry[]> =>
  json<SitemapEntry[]>(await read(publicPath.sitemap())),
);
