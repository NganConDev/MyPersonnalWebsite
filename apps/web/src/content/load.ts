/**
 * Content selection by environment (plan §2). Pure, so it is unit-tested; the server
 * entry (`./index.ts`) supplies the sources.
 *
 * - production: verified, approved, non-fixture published content only
 * - test: fictional fixtures
 * - development: published, then local drafts, then fixtures for anything still empty
 */
import {
  emptySet,
  type Approval,
  type ContentSet,
  type Item,
  type Locale,
  type Period,
  type Text,
} from './model.ts';

export type AppEnv = 'development' | 'test' | 'production';
export type Sources = {
  published: ContentSet;
  local?: Partial<ContentSet>;
  /** null in release images, where the fixtures module is a stub. */
  fixtures: ContentSet | null;
};

const approved = (item: Approval) =>
  item.status === 'verified' && !!item.approvedOn && !item.fixture;

function publishable(set: ContentSet): ContentSet {
  const keep = <T extends Approval>(items: T[]) => items.filter(approved);
  const projects = keep(set.projects).map((p) => ({
    ...p,
    links: p.links.filter((l) => l.verified),
    caseStudy: p.caseStudy && {
      ...p.caseStudy,
      architecture: p.caseStudy.architecture && {
        ...p.caseStudy.architecture,
        diagrams: keep(p.caseStudy.architecture.diagrams),
      },
      screenshots: p.caseStudy.screenshots && keep(p.caseStudy.screenshots),
      results: p.caseStudy.results?.filter((r) => r.verified === true && !!r.evidence),
    },
  }));
  const profile = set.profile && approved(set.profile) ? { ...set.profile } : undefined;
  if (profile?.portrait && !approved(profile.portrait)) delete profile.portrait;
  if (profile?.shareImage && !approved(profile.shareImage)) delete profile.shareImage;
  return {
    profile,
    experience: keep(set.experience),
    education: keep(set.education),
    skills: keep(set.skills),
    projects,
    resumes: keep(set.resumes).filter((r) => r.metadataReviewed),
    contact: set.contact && approved(set.contact) ? set.contact : undefined,
    social: keep(set.social).filter((s) => s.link.verified),
  };
}

const KEYS: (keyof ContentSet)[] = [
  'profile',
  'experience',
  'education',
  'skills',
  'projects',
  'resumes',
  'contact',
  'social',
];

export function select(env: AppEnv, sources: Sources): { set: ContentSet; sample: boolean } {
  if (env === 'production') return { set: publishable(sources.published), sample: false };
  if (env === 'test') return { set: sources.fixtures ?? emptySet(), sample: !!sources.fixtures };
  const set = emptySet();
  let sample = false;
  const layers = [sources.published, sources.local ?? {}, sources.fixtures ?? {}];
  for (const key of KEYS) {
    const index = layers.findIndex((layer) => {
      const value = layer[key];
      return Array.isArray(value) ? value.length > 0 : value !== undefined;
    });
    if (index < 0) continue;
    (set as Record<string, unknown>)[key] = layers[index]![key];
    if (index === 2) sample = true;
  }
  return { set, sample };
}

/** The visitor's language when present, otherwise English, with the language marked. */
export function localize(text: Text | undefined, locale: Locale): { text: string; lang: Locale } {
  const own = text?.[locale]?.trim();
  if (own) return { text: own, lang: locale };
  return { text: text?.en?.trim() ?? '', lang: 'en' };
}

export const shown = (item: Item, locale: Locale) => !item.omit?.includes(locale);

const start = (p: { period: Period }) => p.period.start;
export function byRecency<T extends { period: Period }>(items: T[]): T[] {
  return [...items].sort((a, b) => start(b).localeCompare(start(a)));
}

export function featuredFirst<T extends { period: Period; featured?: number }>(items: T[]): T[] {
  return [...items].sort(
    (a, b) => (a.featured ?? 99) - (b.featured ?? 99) || start(b).localeCompare(start(a)),
  );
}

/** Image files the set shows: the only files `/media` may serve. Résumé PDFs are not media. */
export function mediaFiles(set: ContentSet): Set<string> {
  const media = [
    set.profile?.portrait,
    set.profile?.shareImage,
    ...set.projects.flatMap((p) => [
      ...(p.caseStudy?.architecture?.diagrams ?? []),
      ...(p.caseStudy?.screenshots ?? []),
    ]),
  ];
  return new Set(media.flatMap((m) => (m ? [m.file] : [])));
}
