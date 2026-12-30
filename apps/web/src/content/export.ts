/**
 * Content export for the 005 import (research R10). Pure: the CLI (`scripts/content-export.ts`)
 * supplies the sources. `buildExport` never receives the fixtures module and drops anything marked
 * `fixture`, so test personas cannot reach a real database. `buildFixturesExport` is the test
 * stacks' counterpart: the fixtures set alone, never mixed with real content (contracts/cli.md).
 * Shape: scripts/content-export.md.
 */
import type { Approval, ContentSet, Media } from './model.ts';

export const EXPORT_VERSION = 1;

export type ExportEntry<T> = {
  /** `<type>:<slug-or-natural-key>`: the import's idempotency key. */
  importKey: string;
  /** verified + approvedOn + not a fixture. */
  approved: boolean;
  source: 'published' | 'local' | 'fixtures';
  /** The 003 item exactly as written (all fields, both languages). */
  item: T;
};

export type ExportAsset = {
  /** `content`: relative to apps/web/src/content; `local`: relative to apps/web/content.local/assets. */
  root: 'content' | 'local';
  file: string;
  format: string;
  kind: Media['kind'] | 'resume';
  approved: boolean;
  /** importKeys of the entries that reference this file. */
  usedBy: string[];
};

export type ContentExport = {
  version: typeof EXPORT_VERSION;
  generatedAt: string;
  types: {
    profile: ExportEntry<NonNullable<ContentSet['profile']>>[];
    contact: ExportEntry<NonNullable<ContentSet['contact']>>[];
    social: ExportEntry<ContentSet['social'][number]>[];
    experience: ExportEntry<ContentSet['experience'][number]>[];
    education: ExportEntry<ContentSet['education'][number]>[];
    skills: ExportEntry<ContentSet['skills'][number]>[];
    projects: ExportEntry<ContentSet['projects'][number]>[];
    resumes: ExportEntry<ContentSet['resumes'][number]>[];
  };
  assets: ExportAsset[];
};

type Sourced = Partial<ContentSet> | undefined;

export const isApproved = (a: Approval) => a.status === 'verified' && !!a.approvedOn && !a.fixture;
/** A fixture counts as approved when it is verified and dated: the test stack shows it as public. */
const fixtureApproved = (a: Approval) => a.status === 'verified' && !!a.approvedOn;

const slug = (s: string) =>
  s
    .toLowerCase()
    .normalize('NFKD')
    .replace(/[̀-ͯ]/g, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
const en = (t?: { en?: string; vi?: string }) => slug(t?.en ?? t?.vi ?? '');

/** The natural keys: project slug, skill group id, résumé locale, social platform, otherwise the name and start. */
const keys = {
  profile: () => 'profile:main',
  contact: () => 'contact:main',
  social: (s: ContentSet['social'][number]) => `social:${s.platform}`,
  experience: (e: ContentSet['experience'][number]) =>
    `experience:${en(e.organization)}-${en(e.title)}-${e.period.start}`,
  education: (e: ContentSet['education'][number]) =>
    `education:${en(e.institution)}-${en(e.qualification)}-${e.period.start}`,
  skills: (g: ContentSet['skills'][number]) => `skills:${g.id}`,
  projects: (p: ContentSet['projects'][number]) => `projects:${p.slug}`,
  resumes: (r: ContentSet['resumes'][number]) => `resumes:${r.locale}`,
};

function media(type: string, key: string, item: unknown): { m: Media; key: string }[] {
  const out: { m: Media; key: string }[] = [];
  const add = (m: Media | undefined) => m && out.push({ m, key });
  if (type === 'profile') {
    const p = item as ContentSet['profile'] & object;
    add(p.portrait);
    add(p.shareImage);
  }
  if (type === 'projects') {
    const cs = (item as ContentSet['projects'][number]).caseStudy;
    cs?.architecture?.diagrams.forEach(add);
    cs?.screenshots?.forEach(add);
  }
  return out;
}

const root = (file: string) =>
  (file.startsWith('local/') ? 'local' : 'content') as 'local' | 'content';
const rel = (file: string) => (file.startsWith('local/') ? file.slice('local/'.length) : file);

function collect<T extends Approval>(
  type: keyof typeof keys,
  published: T[],
  local: T[],
  assets: Map<string, ExportAsset>,
  fixtureMode = false,
): ExportEntry<T>[] {
  const approvedOf = fixtureMode ? fixtureApproved : isApproved;
  const seen = new Set<string>();
  const out: ExportEntry<T>[] = [];
  for (const [source, items] of [
    ['published', published],
    ['local', local],
  ] as const)
    for (const item of items) {
      // Real export: never a fixture. Fixtures export: nothing but fixtures.
      if (!!item.fixture !== fixtureMode) continue;
      const importKey = (keys[type] as (i: T) => string)(item);
      if (seen.has(importKey)) continue; // published wins over a local draft of the same item
      seen.add(importKey);
      out.push({
        importKey,
        approved: approvedOf(item),
        source: fixtureMode ? 'fixtures' : source,
        item,
      });
      for (const { m } of media(type, importKey, item)) {
        if (!!m.fixture !== fixtureMode) continue;
        addAsset(assets, m.file, m.kind, approvedOf(m), importKey);
      }
      if (type === 'resumes') {
        const r = item as unknown as ContentSet['resumes'][number];
        addAsset(assets, r.file, 'resume', approvedOf(r) && r.metadataReviewed, importKey);
      }
    }
  return out;
}

function addAsset(
  assets: Map<string, ExportAsset>,
  file: string,
  kind: ExportAsset['kind'],
  approved: boolean,
  usedBy: string,
) {
  const id = `${root(file)}:${rel(file)}`;
  const known = assets.get(id);
  if (known) {
    if (!known.usedBy.includes(usedBy)) known.usedBy.push(usedBy);
    known.approved = known.approved && approved;
    return;
  }
  assets.set(id, {
    root: root(file),
    file: rel(file),
    format: (file.split('.').pop() ?? '').toLowerCase(),
    kind,
    approved,
    usedBy: [usedBy],
  });
}

const list = (v: unknown): unknown[] => (v === undefined ? [] : Array.isArray(v) ? v : [v]);

function assemble(
  published: Sourced,
  local: Sourced,
  generatedAt: string,
  fixtureMode: boolean,
): ContentExport {
  const assets = new Map<string, ExportAsset>();
  const both = <K extends keyof ContentSet>(k: K, type: keyof typeof keys) =>
    collect(
      type,
      list(published?.[k]) as Approval[],
      list(local?.[k]) as Approval[],
      assets,
      fixtureMode,
    ) as never;
  const types: ContentExport['types'] = {
    profile: both('profile', 'profile'),
    contact: both('contact', 'contact'),
    social: both('social', 'social'),
    experience: both('experience', 'experience'),
    education: both('education', 'education'),
    skills: both('skills', 'skills'),
    projects: both('projects', 'projects'),
    resumes: both('resumes', 'resumes'),
  };
  return {
    version: EXPORT_VERSION,
    generatedAt,
    types,
    assets: [...assets.values()].sort((a, b) =>
      `${a.root}${a.file}`.localeCompare(`${b.root}${b.file}`),
    ),
  };
}

/** Build the export from `published` and the owner's local drafts. Fixtures are not an input. */
export function buildExport(
  published: Sourced,
  local: Sourced,
  generatedAt = new Date().toISOString(),
): ContentExport {
  return assemble(published, local, generatedAt, false);
}

/** The fixtures set alone (test stacks). Anything not marked `fixture` is dropped. */
export function buildFixturesExport(
  fixtures: Sourced,
  generatedAt = new Date().toISOString(),
): ContentExport {
  return assemble(fixtures, undefined, generatedAt, true);
}
