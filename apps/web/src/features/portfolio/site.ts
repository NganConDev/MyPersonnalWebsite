import 'server-only';

import { cache } from 'react';

import { localize } from '@/content/load';
import type { Locale } from '@/content/model';
import { languages } from '@/features/design-system/preferences';

import { getPortfolio } from './api';
import { portfolioCopy, routes } from './copy';
import { toContentSet } from './map';
import { appEnv, showSample } from './env';
import { available } from './pages';

/** What the shell needs for one locale, from the public API (FR-025). */
export const site = cache(async (locale: Locale) => {
  const [api, others] = await Promise.all([
    getPortfolio(locale),
    Promise.all(languages.map((l) => getPortfolio(l))),
  ]);
  const set = toContentSet(api);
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
    // The API says whether the public content is fixture-imported (FR-026): the marker follows
    // the content's origin, never the environment alone; production never shows it.
    sample: showSample(appEnv(), api.sample),
    copy,
    routes: r,
    pages,
    items,
    unavailable,
    name: set.profile ? localize(set.profile.name, locale) : undefined,
    updated: dates.at(-1)?.slice(0, 4),
  };
});
