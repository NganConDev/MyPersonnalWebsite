import { localize } from '@/content/load';
import type { ContentSet, Experience, Locale, Project } from '@/content/model';

import { anchor, routes } from './copy';

export const roleId = (e: Experience) => anchor('role', e.organization.en ?? '', e.period.start);

export const projectHref = (p: Project, locale: Locale) =>
  p.caseStudy ? `${routes(locale).projects}/${p.slug}` : `${routes(locale).projects}#${p.slug}`;

/** Where a skill was used: projects first, then roles. */
export function evidence(set: ContentSet, skill: string, locale: Locale) {
  return [
    ...set.projects
      .filter((p) => p.technologies.includes(skill))
      .map((p) => ({ href: projectHref(p, locale), label: localize(p.title, locale) })),
    ...set.experience
      .filter((e) => e.skills.includes(skill))
      .map((e) => ({
        href: `${routes(locale).experience}#${roleId(e)}`,
        label: localize(e.organization, locale),
      })),
  ];
}
