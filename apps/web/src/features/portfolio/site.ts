import 'server-only';

import { content } from '@/content';
import { localize, shown } from '@/content/load';
import type { ContentSet, Locale } from '@/content/model';
import { languages } from '@/features/design-system/preferences';

import { portfolioCopy, routes } from './copy';

/** What the shell needs for one locale, derived from the loaded content set. */
export function site(locale: Locale) {
  const { set, sample } = content();
  const copy = portfolioCopy[locale];
  const r = routes(locale);
  const pages = available(set, locale);
  const items = [
    pages.projects && { href: r.projects, label: copy.projects },
    pages.experience && { href: r.experience, label: copy.experience },
    pages.about && { href: r.about, label: copy.about },
    pages.resume && { href: r.resume, label: copy.resume },
  ].filter((i) => !!i);
  const unavailable = languages.flatMap((l) =>
    set.projects.filter((p) => !shown(p, l)).map((p) => `/${l}/projects/${p.slug}`),
  );
  const dates = Object.values(set)
    .flat()
    .map((item) => (item as { approvedOn?: string } | undefined)?.approvedOn)
    .filter((d): d is string => !!d)
    .sort();
  return {
    set,
    sample,
    copy,
    routes: r,
    pages,
    items,
    unavailable,
    name: set.profile ? localize(set.profile.name, locale) : undefined,
    updated: dates.at(-1)?.slice(0, 4),
  };
}

export function available(set: ContentSet, locale: Locale) {
  return {
    home: !!set.profile && shown(set.profile, locale),
    about: !!set.profile && shown(set.profile, locale),
    experience: [...set.experience, ...set.education].some((i) => shown(i, locale)),
    projects: set.projects.some((p) => shown(p, locale)),
    resume: set.resumes.length > 0,
    contact: !!set.contact,
  };
}
