import 'server-only';

import { redirect } from 'next/navigation';

import type { PickerImage } from '../admin/components/MediaPicker';
import { forward } from '../workspace/forward';
import { apiBase, incomingNow } from '../workspace/server';
import { altStatus, isMediaPage } from '../media/media-flow';
import { collectionPath, itemPath } from './flow';
import { titleOf } from './forms';
import { type Outcome, classify } from './problems';
import type { Kind, ListKind } from './types';
import type { Item, Meta, PortfolioOverview, Project, Resume, SkillGroup } from './wire';

export type Load<T> =
  { ok: true; data: T } | { ok: false; reason: 'gone' | 'unavailable' | 'failed' };

const isObj = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object';
export const isMeta = (v: unknown): v is Meta =>
  isObj(v) &&
  typeof v.version === 'number' &&
  (v.state === 'draft' ||
    v.state === 'scheduled' ||
    v.state === 'published' ||
    v.state === 'archived') &&
  (v.visibility === 'public' || v.visibility === 'private');

async function get(path: string): Promise<Outcome> {
  const o = classify(await forward(apiBase(), 'GET', path, await incomingNow()));
  if (o.kind === 'expired') redirect('/workspace/sign-in?m=expired');
  return o;
}

function fail<T>(o: Outcome): Load<T> {
  return {
    ok: false,
    reason: o.kind === 'gone' ? 'gone' : o.kind === 'unavailable' ? 'unavailable' : 'failed',
  };
}

export async function loadItem(kind: Kind, id: string): Promise<Load<Item>> {
  const o = await get(itemPath(kind, id));
  return o.kind === 'ok' && isMeta(o.body) ? { ok: true, data: o.body as Item } : fail(o);
}

/** A singleton that has no row yet answers with version 0 (draft, private) or 404. */
export async function loadSingleton(kind: 'profile' | 'contact'): Promise<Load<Item | null>> {
  const o = await get(`/owner/${kind}`);
  if (o.kind === 'ok' && isMeta(o.body)) return { ok: true, data: o.body as Item };
  if (o.kind === 'gone') return { ok: true, data: null };
  return fail(o);
}

export async function loadList(kind: ListKind): Promise<Load<Item[]>> {
  const o = await get(collectionPath(kind));
  if (o.kind !== 'ok' || !Array.isArray(o.body) || !o.body.every(isMeta)) return fail(o);
  const rows = (o.body as (Item & { position?: number })[]).slice();
  rows.sort((a, b) => (a.position ?? 0) - (b.position ?? 0));
  return { ok: true, data: rows };
}

export async function loadOverview(): Promise<Load<PortfolioOverview>> {
  const o = await get('/owner/portfolio');
  return o.kind === 'ok' && isObj(o.body) && Array.isArray(o.body.counts)
    ? { ok: true, data: o.body as PortfolioOverview }
    : fail(o);
}

export async function loadResumes(): Promise<Load<Resume[]>> {
  const o = await get('/owner/resumes');
  return o.kind === 'ok' && Array.isArray(o.body)
    ? { ok: true, data: o.body.filter(isMeta) as Resume[] }
    : fail(o);
}

/** The first page of images for the picker, as the picker wants them. */
export async function loadImages(): Promise<PickerImage[]> {
  const o = await get('/owner/media?kind=image');
  if (o.kind !== 'ok' || !isMediaPage(o.body)) return [];
  return o.body.items.map((m) => ({
    id: m.id,
    name: m.originalName,
    thumbUrl: m.thumbnailUrl ?? '',
    hasAlt: ['ok', 'decorative'].includes(altStatus(m)),
  }));
}

/** One asset as the picker shows it, for a stored or just-picked id; null when it is unknown. */
export async function loadImage(id: string): Promise<PickerImage | null> {
  const o = await get(`/owner/media/${id}`);
  if (o.kind !== 'ok' || !isObj(o.body) || typeof o.body.originalName !== 'string') return null;
  if (o.body.kind !== 'image') return null;
  const m = o.body as unknown as Parameters<typeof altStatus>[0] & {
    id: string;
    originalName: string;
    thumbnailUrl?: string | null;
  };
  return {
    id: m.id,
    name: m.originalName,
    thumbUrl: m.thumbnailUrl ?? '',
    hasAlt: ['ok', 'decorative'].includes(altStatus(m)),
  };
}

/** Skills (flat) and projects the experience and project editors can relate to. */
export async function loadRelated(
  want: { skills?: boolean; projects?: boolean },
  lang: 'en' | 'vi',
) {
  const out: { skills: { id: string; name: string }[]; projects: { id: string; title: string }[] } =
    { skills: [], projects: [] };
  if (want.skills) {
    const o = await get('/owner/skill-groups');
    if (o.kind === 'ok' && Array.isArray(o.body))
      for (const g of o.body as SkillGroup[]) for (const s of g.skills ?? []) out.skills.push(s);
  }
  if (want.projects) {
    const o = await get('/owner/projects');
    if (o.kind === 'ok' && Array.isArray(o.body))
      for (const p of o.body as Project[])
        out.projects.push({ id: p.id, title: titleOf('projects', p, lang) || p.slug });
  }
  return out;
}
