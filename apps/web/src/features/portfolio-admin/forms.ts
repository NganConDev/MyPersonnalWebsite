/**
 * Form ⇄ API mapping for every portfolio type. Pure: a form is a flat `Values` map of strings
 * (so a refused save can put exactly what the owner typed back in the form), and `bodyOf` turns it
 * into the camelCase request body. Repeating rows use `prefix.<i>.<field>` names; a row whose main
 * field is blank is dropped, which is also how a row is removed without JavaScript.
 */
import type { CaseStudy, Item, Loc, ProjectLink } from './wire.ts';
import type { Kind } from './types.ts';

export type Values = Record<string, string>;
export type Form = { get(name: string): string; getAll(name: string): string[] };

export const ROW_MAX = 20;

const nz = (s: string): string | null => (s.trim() === '' ? null : s.trim());
const text = (s: string | null | undefined) => s ?? '';

/** Paragraphs are separated by a blank line (C5); lines by a newline. */
export const paras = (s: string): string[] =>
  s
    .split(/\r?\n\s*\r?\n/)
    .map((p) => p.trim())
    .filter(Boolean);
export const lines = (s: string): string[] =>
  s
    .split(/\r?\n/)
    .map((p) => p.trim())
    .filter(Boolean);
export const joinParas = (a: readonly string[] | undefined) => (a ?? []).join('\n\n');
export const joinLines = (a: readonly string[] | undefined) => (a ?? []).join('\n');

/** Field limits (characters), used for counters; the API is the authority at publish. */
export const LIMITS = {
  title: 120,
  summary: 240,
  role: 120,
  organization: 120,
  location: 120,
  positioning: 160,
  bioShort: 280,
  bioLong: 1200,
  availability: 160,
  institution: 120,
  qualification: 120,
  field: 120,
  notes: 500,
  area: 80,
  label: 80,
  contribution: 400,
  responseTime: 120,
  case: 2000,
  name: 120,
} as const;

const omitted = (v: Values): string[] => [
  ...(v.omitEn === '1' ? ['en'] : []),
  ...(v.omitVi === '1' ? ['vi'] : []),
];
const omitValues = (item: { omittedLocales?: string[] } | null): Values => ({
  omitEn: item?.omittedLocales?.includes('en') ? '1' : '',
  omitVi: item?.omittedLocales?.includes('vi') ? '1' : '',
});
const bi = (v: Values, base: string) => ({
  [`${base}En`]: nz(v[`${base}En`] ?? ''),
  [`${base}Vi`]: nz(v[`${base}Vi`] ?? ''),
});

/** The highest row index with content, plus one blank row to fill (cap `ROW_MAX`). */
export function rowCount(v: Values, prefix: string): number {
  let last = -1;
  for (const [k, val] of Object.entries(v)) {
    const m = k.match(new RegExp(`^${prefix}\\.(\\d+)\\.(.+)$`));
    if (m && val.trim() !== '' && m[2] !== 'remove') last = Math.max(last, Number(m[1]));
  }
  return Math.min(last + 2, ROW_MAX);
}

/** Indexes of rows with content, in order. */
const rowIndexes = (v: Values, prefix: string, main: string[]): number[] => {
  const out: number[] = [];
  for (let i = 0; i < ROW_MAX; i++) {
    if (v[`${prefix}.${i}.remove`] === '1') continue;
    if (main.some((k) => (v[`${prefix}.${i}.${k}`] ?? '').trim() !== '')) out.push(i);
  }
  return out;
};

/** What the browser posted, as `Values` (checkbox groups joined by commas). */
export function valuesFromForm(entries: Iterable<[string, FormDataEntryValue]>): Values {
  const out: Values = {};
  const multi: Record<string, string[]> = {};
  const RESERVED = new Set(['csrf', 'version', 'id', 'intent', 'next', '$ACTION_ID']);
  for (const [k, val] of entries) {
    if (typeof val !== 'string' || RESERVED.has(k) || k.startsWith('$ACTION')) continue;
    if (k === 'skillId' || k === 'projectId') (multi[k] ??= []).push(val.slice(0, 64));
    else out[k] = val.slice(0, 20_000);
  }
  if (multi.skillId) out.skillIds = multi.skillId.join(',');
  if (multi.projectId) out.projectIds = multi.projectId.join(',');
  return out;
}

export const idsOf = (v: string | undefined): string[] => (v ? v.split(',').filter(Boolean) : []);

function caseValues(c: CaseStudy | null | undefined): Values {
  const v: Values = {};
  v.teamEn = text(c?.overview?.team?.en);
  v.teamVi = text(c?.overview?.team?.vi);
  v.contextEn = joinParas((c?.context ?? []).map((l) => text(l.en)).filter(Boolean));
  v.contextVi = joinParas((c?.context ?? []).map((l) => text(l.vi)).filter(Boolean));
  v.archEn = joinParas((c?.architecture?.text ?? []).map((l) => text(l.en)).filter(Boolean));
  v.archVi = joinParas((c?.architecture?.text ?? []).map((l) => text(l.vi)).filter(Boolean));
  v.keepDiagrams = (c?.architecture?.diagrams ?? []).join(',');
  v.keepScreenshots = (c?.screenshots ?? []).join(',');
  (c?.challenges ?? []).forEach((r, i) => {
    v[`ch.${i}.challengeEn`] = text(r.challenge.en);
    v[`ch.${i}.challengeVi`] = text(r.challenge.vi);
    v[`ch.${i}.solutionEn`] = text(r.solution.en);
    v[`ch.${i}.solutionVi`] = text(r.solution.vi);
  });
  (c?.results ?? []).forEach((r, i) => {
    v[`res.${i}.en`] = text(r.text.en);
    v[`res.${i}.vi`] = text(r.text.vi);
    v[`res.${i}.url`] = text(r.evidenceUrl);
    v[`res.${i}.note`] = text(r.evidenceNote);
  });
  return v;
}

/** The form values of an item (or the empty form when `item` is null). */
export function valuesOf(kind: Kind, item: Item | null): Values {
  // The API's shapes differ per kind; the casts below are guarded by `kind`.
  const i = item as Record<string, unknown> | null;
  const s = (k: string) => text(i?.[k] as string | null | undefined);
  const base = omitValues(item as { omittedLocales?: string[] } | null);
  switch (kind) {
    case 'experience': {
      const e = item as import('./wire.ts').Experience | null;
      return {
        ...base,
        organizationEn: s('organizationEn'),
        organizationVi: s('organizationVi'),
        titleEn: s('titleEn'),
        titleVi: s('titleVi'),
        kind: e?.kind ?? 'full-time',
        startMonth: s('startMonth'),
        endMonth: s('endMonth'),
        locationEn: s('locationEn'),
        locationVi: s('locationVi'),
        remote: e?.remote ? '1' : '',
        contributionsEn: joinLines(e?.contributionsEn),
        contributionsVi: joinLines(e?.contributionsVi),
        skillIds: (e?.skillIds ?? []).join(','),
        projectIds: (e?.projectIds ?? []).join(','),
      };
    }
    case 'education':
      return {
        ...base,
        institutionEn: s('institutionEn'),
        institutionVi: s('institutionVi'),
        qualificationEn: s('qualificationEn'),
        qualificationVi: s('qualificationVi'),
        fieldEn: s('fieldEn'),
        fieldVi: s('fieldVi'),
        startMonth: s('startMonth'),
        endMonth: s('endMonth'),
        notesEn: s('notesEn'),
        notesVi: s('notesVi'),
      };
    case 'social': {
      const p = item as import('./wire.ts').SocialProfile | null;
      return {
        ...base,
        platform: p?.platform ?? 'github',
        url: s('url'),
        labelEn: s('labelEn'),
        labelVi: s('labelVi'),
        verified: p?.verified ? '1' : '',
        checkedOn: s('checkedOn'),
      };
    }
    case 'projects': {
      const p = item as import('./wire.ts').Project | null;
      const v: Values = {
        ...base,
        slug: s('slug'),
        titleEn: s('titleEn'),
        titleVi: s('titleVi'),
        summaryEn: s('summaryEn'),
        summaryVi: s('summaryVi'),
        roleEn: s('roleEn'),
        roleVi: s('roleVi'),
        startMonth: s('startMonth'),
        endMonth: s('endMonth'),
        featured: p?.featured ? String(p.featured) : '',
        skillIds: (p?.skillIds ?? []).join(','),
        ...caseValues(p?.caseStudy),
      };
      (p?.links ?? []).forEach((l, n) => {
        v[`link.${n}.url`] = l.url;
        v[`link.${n}.labelEn`] = text(l.labelEn);
        v[`link.${n}.labelVi`] = text(l.labelVi);
        v[`link.${n}.verified`] = l.verified ? '1' : '';
        v[`link.${n}.checkedOn`] = text(l.checkedOn);
      });
      return v;
    }
    case 'skills': {
      const g = item as import('./wire.ts').SkillGroup | null;
      const v: Values = { ...base, areaEn: s('areaEn'), areaVi: s('areaVi') };
      (g?.skills ?? []).forEach((k, n) => {
        v[`sk.${n}.id`] = k.id;
        v[`sk.${n}.name`] = k.name;
      });
      return v;
    }
    case 'profile': {
      const p = item as import('./wire.ts').Profile | null;
      return {
        ...base,
        nameEn: s('nameEn'),
        nameVi: s('nameVi'),
        roleEn: s('roleEn'),
        roleVi: s('roleVi'),
        positioningEn: s('positioningEn'),
        positioningVi: s('positioningVi'),
        bioShortEn: s('bioShortEn'),
        bioShortVi: s('bioShortVi'),
        bioLongEn: joinParas(p?.bioLongEn),
        bioLongVi: joinParas(p?.bioLongVi),
        locationEn: s('locationEn'),
        locationVi: s('locationVi'),
        availabilityEn: s('availabilityEn'),
        availabilityVi: s('availabilityVi'),
        nameConfirmed: p?.nameConfirmed ? '1' : '',
        portraitId: s('portraitId'),
        shareImageId: s('shareImageId'),
      };
    }
    case 'contact':
      return {
        ...base,
        address: s('address'),
        responseTimeEn: s('responseTimeEn'),
        responseTimeVi: s('responseTimeVi'),
      };
  }
}

const pair = (en: string[], vi: string[]): Loc[] =>
  Array.from({ length: Math.max(en.length, vi.length) }, (_, i) => ({
    ...(en[i] ? { en: en[i] } : {}),
    ...(vi[i] ? { vi: vi[i] } : {}),
  }));
const loc = (en: string, vi: string): Loc => ({
  ...(nz(en) ? { en: en.trim() } : {}),
  ...(nz(vi) ? { vi: vi.trim() } : {}),
});

/** The case study as the API stores it; null when the owner wrote nothing and keeps no images. */
export function caseStudyOf(v: Values): CaseStudy | null {
  const team = loc(v.teamEn ?? '', v.teamVi ?? '');
  const diagrams = idsOf(v.keepDiagrams);
  const screenshots = idsOf(v.keepScreenshots);
  const arch = pair(paras(v.archEn ?? ''), paras(v.archVi ?? ''));
  const context = pair(paras(v.contextEn ?? ''), paras(v.contextVi ?? ''));
  const challenges = rowIndexes(v, 'ch', [
    'challengeEn',
    'challengeVi',
    'solutionEn',
    'solutionVi',
  ]).map((i) => ({
    challenge: loc(v[`ch.${i}.challengeEn`] ?? '', v[`ch.${i}.challengeVi`] ?? ''),
    solution: loc(v[`ch.${i}.solutionEn`] ?? '', v[`ch.${i}.solutionVi`] ?? ''),
  }));
  const results = rowIndexes(v, 'res', ['en', 'vi', 'url', 'note']).map((i) => ({
    text: loc(v[`res.${i}.en`] ?? '', v[`res.${i}.vi`] ?? ''),
    evidenceUrl: nz(v[`res.${i}.url`] ?? ''),
    evidenceNote: nz(v[`res.${i}.note`] ?? ''),
  }));
  const empty =
    !Object.keys(team).length &&
    !arch.length &&
    !context.length &&
    !diagrams.length &&
    !screenshots.length &&
    !challenges.length &&
    !results.length;
  if (empty) return null;
  return {
    overview: Object.keys(team).length ? { team } : null,
    context,
    architecture: arch.length || diagrams.length ? { text: arch, diagrams } : null,
    challenges,
    screenshots,
    results,
  };
}

export function linksOf(v: Values): Omit<ProjectLink, 'id'>[] {
  return rowIndexes(v, 'link', ['url']).map((i) => ({
    url: (v[`link.${i}.url`] ?? '').trim(),
    labelEn: nz(v[`link.${i}.labelEn`] ?? ''),
    labelVi: nz(v[`link.${i}.labelVi`] ?? ''),
    verified: v[`link.${i}.verified`] === '1',
    checkedOn: nz(v[`link.${i}.checkedOn`] ?? ''),
  }));
}

export type BodyError = { id: string; code: 'required' | 'month' };
export type BodyResult =
  { ok: true; body: Record<string, unknown> } | { ok: false; errors: BodyError[] };

const MONTH = /^\d{4}-(0[1-9]|1[0-2])$/;

/**
 * The request body for `kind` from the submitted values and the version the owner edited.
 * Only structural problems are refused here (a missing or malformed month); completeness is the
 * publish check's job and format limits are the API's (draft saves are never refused for
 * completeness, §5.3).
 */
export function bodyOf(kind: Kind, v: Values, version: number): BodyResult {
  const errors: BodyError[] = [];
  const month = (name: string, required: boolean) => {
    const m = (v[name] ?? '').trim();
    if (!m) {
      if (required) errors.push({ id: name, code: 'required' });
      return null;
    }
    if (!MONTH.test(m)) errors.push({ id: name, code: 'month' });
    return m;
  };
  const common = { version, omittedLocales: omitted(v) };
  let body: Record<string, unknown>;
  switch (kind) {
    case 'experience':
      body = {
        ...common,
        ...bi(v, 'organization'),
        ...bi(v, 'title'),
        kind: v.kind || 'full-time',
        startMonth: month('startMonth', true),
        endMonth: month('endMonth', false),
        ...bi(v, 'location'),
        remote: v.remote === '1',
        contributionsEn: lines(v.contributionsEn ?? ''),
        contributionsVi: lines(v.contributionsVi ?? ''),
        skillIds: idsOf(v.skillIds),
        projectIds: idsOf(v.projectIds),
      };
      break;
    case 'education':
      body = {
        ...common,
        ...bi(v, 'institution'),
        ...bi(v, 'qualification'),
        ...bi(v, 'field'),
        startMonth: month('startMonth', true),
        endMonth: month('endMonth', false),
        ...bi(v, 'notes'),
      };
      break;
    case 'social':
      body = {
        ...common,
        platform: v.platform || 'github',
        url: (v.url ?? '').trim(),
        ...bi(v, 'label'),
        verified: v.verified === '1',
        checkedOn: nz(v.checkedOn ?? ''),
      };
      break;
    case 'projects': {
      const f = Number(v.featured);
      body = {
        ...common,
        slug: (v.slug ?? '').trim(),
        ...bi(v, 'title'),
        ...bi(v, 'summary'),
        ...bi(v, 'role'),
        startMonth: month('startMonth', true),
        endMonth: month('endMonth', false),
        featured: Number.isInteger(f) && f >= 1 && f <= 3 ? f : null,
        caseStudy: caseStudyOf(v),
        links: linksOf(v),
        skillIds: idsOf(v.skillIds),
      };
      break;
    }
    case 'skills':
      body = {
        ...common,
        ...bi(v, 'area'),
        skills: rowIndexes(v, 'sk', ['name']).map((i) => ({
          ...(v[`sk.${i}.id`] ? { id: v[`sk.${i}.id`] } : {}),
          name: (v[`sk.${i}.name`] ?? '').trim(),
        })),
      };
      break;
    case 'profile':
      body = {
        ...common,
        ...bi(v, 'name'),
        ...bi(v, 'role'),
        ...bi(v, 'positioning'),
        ...bi(v, 'bioShort'),
        bioLongEn: paras(v.bioLongEn ?? ''),
        bioLongVi: paras(v.bioLongVi ?? ''),
        ...bi(v, 'location'),
        ...bi(v, 'availability'),
        nameConfirmed: v.nameConfirmed === '1',
        portraitId: nz(v.portraitId ?? ''),
        shareImageId: nz(v.shareImageId ?? ''),
      };
      break;
    case 'contact':
      body = {
        ...common,
        address: nz(v.address ?? ''),
        responseTimeEn: nz(v.responseTimeEn ?? ''),
        responseTimeVi: nz(v.responseTimeVi ?? ''),
      };
      break;
  }
  return errors.length ? { ok: false, errors } : { ok: true, body };
}

/** The title shown for an item in lists, headings and delete questions. */
export function titleOf(kind: Kind, item: Item, lang: 'en' | 'vi'): string {
  const i = item as Record<string, unknown>;
  const pick = (base: string) => {
    const a = i[`${base}${lang === 'en' ? 'En' : 'Vi'}`];
    const b = i[`${base}${lang === 'en' ? 'Vi' : 'En'}`];
    return (typeof a === 'string' && a.trim() ? a : typeof b === 'string' ? b : '').trim();
  };
  switch (kind) {
    case 'experience':
      return [pick('title'), pick('organization')].filter(Boolean).join(' · ');
    case 'education':
      return [pick('qualification'), pick('institution')].filter(Boolean).join(' · ');
    case 'social':
      return pick('label') || String(i.platform ?? '');
    case 'projects':
      return pick('title') || String(i.slug ?? '');
    case 'skills':
      return pick('area');
    case 'profile':
      return pick('name');
    case 'contact':
      return String(i.address ?? '');
  }
}

/** A project as an update body with only `featured` changed (the inline featured slots). */
export function projectWithFeatured(
  p: import('./wire.ts').Project,
  featured: number | null,
): Record<string, unknown> | null {
  const r = bodyOf(
    'projects',
    { ...valuesOf('projects', p), featured: featured ? String(featured) : '' },
    p.version,
  );
  return r.ok ? r.body : null;
}
