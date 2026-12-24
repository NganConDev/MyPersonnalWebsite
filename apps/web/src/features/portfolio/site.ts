import 'server-only';

import { cache } from 'react';

import { localize } from '@/content/load';
import type { Locale } from '@/content/model';
import { languages } from '@/features/design-system/preferences';

import { getPortfolio, getProject } from './api';
import { portfolioCopy, routes } from './copy';
import { toContentSet, type PublicProject } from './map';
import { appEnv } from './env';
import { available } from './pages';

/** What the shell needs for one locale, from the public API (FR-025). */
export const site = cache(async (locale: Locale) => {
  const [api, others] = await Promise.all([
    getPortfolio(locale),
    Promise.all(languages.map((l) => getPortfolio(l))),
  ]);
  // Links and case-study content are on the project record, not the summary.
  const records = await Promise.all(api.projects.map((p) => getProject(locale, p.slug)));
  const details = new Map<string, PublicProject>(
    records.flatMap((r) => (r.kind === 'ok' ? [[r.project.slug, r.project] as const] : [])),
  );
  const set = toContentSet(api, details);
  const copy = portfolioCopy[locale];
  const r = routes(locale);
  const pages = available(set, locale);
  const items = [
    pages.projects && { href: r.projects, label: copy.projects, icon: 'Projects' as const },
    pages.experience && { href: r.experience, label: copy.experience, icon: 'Experience' as const },
    pages.about && { href: r.about, label: copy.about, icon: 'About' as const },
    pages.resume && { href: r.resume, label: copy.resume, icon: 'Resume' as const },
  ].filter((i) => !!i);
  // A project one language does not show: the language switcher marks that link.
  const slugs = new Set(others.flatMap((o) => o.projects.map((p) => p.slug)));
  const unavailable = languages.flatMap((l, i) =>
    [...slugs]
      .filter((s) => !others[i]!.projects.some((p) => p.slug === s))
      .map((s) => `/${l}/projects/${s}`),
  );
  const dates = [set.profile, ...set.projects]
    .map((item) => item?.approvedOn)
    .filter((d): d is string => !!d)
    .sort();
  return {
    set,
    // The test stack holds only fictional fixtures (FR-026); real content is never marked.
    sample: appEnv() === 'test',
    copy,
    routes: r,
    pages,
    items,
    unavailable,
    name: set.profile ? localize(set.profile.name, locale) : undefined,
    updated: dates.at(-1)?.slice(0, 4),
  };
});
