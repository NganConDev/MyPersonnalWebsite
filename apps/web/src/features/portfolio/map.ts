/**
 * API shape → the 003 page model (FR-025). The public API already resolves one locale, so each
 * text is placed under both keys: pages keep calling `localize`, and an omitted language is an
 * item the API never sent. Real-or-absent: a missing field stays absent, nothing is filled in.
 */
import type { components } from '@platform/api-client';

import type {
  CaseStudy,
  ContentSet,
  Locale,
  Media,
  Project,
  SocialProfile,
  Text,
} from '../../content/model.ts';

type S = components['schemas'];
export type PublicPortfolio = S['PublicPortfolio'];
export type PublicProject = S['PublicProject'];
export type PublicMedia = S['PublicMediaObject'];
export type SitemapEntry = S['SitemapEntry'];

const text = (s: string | null | undefined): Text | undefined => {
  const v = s?.trim();
  return v ? { en: v, vi: v } : undefined;
};
const texts = (list: string[] | undefined): Text[] =>
  (list ?? []).flatMap((s) => {
    const t = text(s);
    return t ? [t] : [];
  });

const verified = (on?: string | null) => ({
  status: 'verified' as const,
  ...(on && { approvedOn: on.slice(0, 10) }),
});
const period = (start: string, end?: string | null) => ({ start, ...(end && { end }) });

/** Dimensions are required for a layout without shift; the API always sends them for images. */
const FALLBACK = { width: 1280, height: 720 };

export function toMedia(m: PublicMedia, kind: Media['kind']): Media {
  const alt = text(m.alt);
  return {
    ...verified(),
    file: m.url,
    url: m.url,
    variants: [...m.variants].sort((a, b) => a.width - b.width),
    alt: alt ?? { en: '', vi: '' },
    width: m.width ?? FALLBACK.width,
    height: m.height ?? FALLBACK.height,
    rights: '',
    kind,
    ...(!alt && { decorative: true as const }),
    ...(text(m.caption) && { caption: text(m.caption) }),
  };
}

/** Skill names (what the API sends on projects and roles) back to the skill-group ids. */
export function skillIds(groups: PublicPortfolio['skills']): Map<string, string> {
  return new Map(groups.flatMap((g) => g.skills.map((s) => [s.name, s.id] as const)));
}

export function hasCaseStudy(cs: PublicProject['caseStudy']): boolean {
  return !!(
    cs.team ||
    cs.context.length ||
    cs.architecture.length ||
    cs.diagrams.length ||
    cs.challenges.length ||
    cs.screenshots.length ||
    cs.results.length
  );
}

function caseStudy(cs: PublicProject['caseStudy']): CaseStudy | undefined {
  if (!hasCaseStudy(cs)) return undefined;
  return {
    ...(cs.team && { overview: { team: text(cs.team) } }),
    context: texts(cs.context),
    architecture: {
      text: texts(cs.architecture),
      diagrams: cs.diagrams.map((m) => toMedia(m, 'diagram')),
    },
    challenges: cs.challenges.map((c) => ({
      challenge: text(c.challenge) ?? {},
      solution: text(c.solution) ?? {},
    })),
    screenshots: cs.screenshots.map((m) => toMedia(m, 'screenshot')),
    results: cs.results.map((r) => ({
      text: text(r.text) ?? {},
      verified: true as const,
      evidence: r.evidenceUrl ?? '',
    })),
  };
}

/** One project, from its summary (list) or its full record (page and preview). */
export function toProject(
  p: PublicProject | PublicPortfolio['projects'][number],
  ids: Map<string, string> = new Map(),
): Project {
  const full = 'caseStudy' in p ? p : undefined;
  return {
    ...verified(p.updatedAt),
    slug: p.slug,
    title: text(p.title) ?? { en: p.slug, vi: p.slug },
    summary: text(p.summary) ?? {},
    role: text(p.role) ?? {},
    period: period(p.startMonth, p.endMonth),
    technologies: p.skills.map((s) => ids.get(s) ?? s),
    links: (full?.links ?? []).map((l) => ({
      url: l.url,
      label: text(l.label) ?? { en: l.url, vi: l.url },
      verified: true,
    })),
    ...(p.featured != null && { featured: p.featured }),
    ...(full && { caseStudy: caseStudy(full.caseStudy) }),
  };
}

const LOCALES: readonly string[] = ['en', 'vi'];
const PLATFORMS = ['github', 'linkedin', 'gitlab', 'mastodon', 'website'];

/**
 * The page model for one locale. `details` are the full project records (links and case study)
 * keyed by slug; a project without one is shown from its summary alone.
 */
export function toContentSet(
  api: PublicPortfolio,
  details: ReadonlyMap<string, PublicProject> = new Map(),
): ContentSet {
  const ids = skillIds(api.skills);
  const p = api.profile;
  const profile: ContentSet['profile'] = p
    ? {
        ...verified(p.updatedAt),
        name: text(p.name) ?? {},
        ...(p.nameConfirmed && { nameConfirmed: true as const }),
        role: text(p.role) ?? {},
        positioning: text(p.positioning) ?? {},
        bioShort: text(p.bioShort) ?? {},
        ...(p.bioLong.length > 0 && { bioLong: texts(p.bioLong) }),
        ...(text(p.location) && { location: text(p.location) }),
        ...(text(p.availability) && { availability: text(p.availability) }),
        ...(p.portrait && { portrait: toMedia(p.portrait, 'portrait') }),
        ...(p.shareImage && { shareImage: toMedia(p.shareImage, 'share') }),
      }
    : undefined;
  const social: SocialProfile[] = api.social.flatMap((s) =>
    PLATFORMS.includes(s.platform)
      ? [
          {
            ...verified(),
            platform: s.platform as SocialProfile['platform'],
            link: {
              url: s.url,
              label: text(s.label) ?? text(s.platform)!,
              verified: true,
            },
          },
        ]
      : [],
  );
  return {
    profile,
    experience: api.experience.map((e) => ({
      ...verified(),
      organization: text(e.organization) ?? {},
      title: text(e.title) ?? {},
      type: e.kind as ContentSet['experience'][number]['type'],
      period: period(e.startMonth, e.endMonth),
      ...(text(e.location) && { location: text(e.location) }),
      ...(e.remote && { remote: true }),
      contributions: texts(e.contributions),
      skills: e.skills.map((s) => ids.get(s) ?? s),
      ...(e.projects.length > 0 && { projects: e.projects }),
    })),
    education: api.education.map((e) => ({
      ...verified(),
      institution: text(e.institution) ?? {},
      qualification: text(e.qualification) ?? {},
      ...(text(e.field) && { field: text(e.field) }),
      period: period(e.startMonth, e.endMonth),
      ...(text(e.notes) && { notes: text(e.notes) }),
    })),
    skills: api.skills.map((g) => ({
      ...verified(),
      id: g.id,
      area: text(g.area) ?? {},
      skills: g.skills.map((s) => ({ id: s.id, name: s.name })),
    })),
    projects: api.projects.map((s) => toProject(details.get(s.slug) ?? s, ids)),
    resumes: api.resumes.flatMap((r) =>
      LOCALES.includes(r.locale)
        ? [
            {
              ...verified(r.updatedOn),
              locale: r.locale as Locale,
              file: r.url,
              updatedOn: r.updatedOn,
              filename: r.filename,
              metadataReviewed: true,
            },
          ]
        : [],
    ),
    contact: api.contact?.address
      ? {
          ...verified(),
          kind: 'email' as const,
          address: api.contact.address,
          ...(text(api.contact.responseTime) && {
            responseTime: text(api.contact.responseTime),
          }),
        }
      : undefined,
    social,
  };
}
