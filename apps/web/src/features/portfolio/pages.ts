import { shown } from '../../content/load.ts';
import type { ContentSet, Locale } from '../../content/model.ts';

/** Which public pages have content to show in a locale; the rest are 404. */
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
