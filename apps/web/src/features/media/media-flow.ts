/**
 * Media library logic that needs no server: list query parsing, response guards and where each
 * form goes after the API answers. Pure, so it is unit-tested. Shapes come from the generated
 * `schema.d.ts` only.
 */
import type { components } from '@platform/api-client';

import { pickerHref, safeReturnPath } from '../admin/table.ts';
import type { Forwarded } from '../workspace/forward-core.ts';
import { parseProblems, problemKind } from '../portfolio-admin/problems.ts';
import type { FieldProblem } from '../portfolio-admin/wire.ts';

export type OwnerMedia = components['schemas']['OwnerMedia'];
export type OwnerMediaDetail = components['schemas']['OwnerMediaDetail'];
export type OwnerMediaPage = components['schemas']['OwnerMediaPage'];
export type MediaMetadata = components['schemas']['MediaMetadata'];
export type UsedBy = components['schemas']['UsedBy'];

export const LIBRARY = '/workspace/media';
export const PAGE_SIZE = 48;
export const Q_MAX = 100;
export const RIGHTS_MAX = 200;
export const ALT_MAX = 250;
export const CAPTION_MAX = 500;
/** One 10 MB file plus the small text fields (the API's own body limit is the authority). */
export const MAX_REQUEST_BYTES = 11 * 1024 * 1024;

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const CURSOR = /^\d{1,19}\.[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

/** A media id as the API issues it; anything else is never forwarded. */
export const mediaId = (raw: string): string | null => (UUID.test(raw) ? raw : null);

export type View = 'grid' | 'list';
export type ListQuery = {
  kind?: 'image' | 'document';
  q?: string;
  cursor?: string;
  view: View;
  /** Pick mode (a form field asks for an image): the field and the validated return path. */
  pick?: { field: string; returnTo: string };
};

type Params = Record<string, string | string[] | undefined>;
const one = (v: string | string[] | undefined) => (typeof v === 'string' ? v : undefined);

/** Reads `searchParams`; anything unexpected is dropped, never passed on to the API. */
export function parseListQuery(sp: Params): ListQuery {
  const kind = one(sp.kind);
  const q = (one(sp.q) ?? '')
    .replace(/[\u0000-\u001f\u007f]/g, ' ')
    .trim()
    .slice(0, Q_MAX);
  const cursor = one(sp.cursor);
  const field = one(sp.pick);
  const returnTo = safeReturnPath(one(sp.return), '');
  const valid = field && returnTo && pickerHref(field, returnTo) !== null;
  return {
    kind: kind === 'image' || kind === 'document' ? kind : undefined,
    q: q || undefined,
    cursor: cursor && CURSOR.test(cursor) ? cursor : undefined,
    view: one(sp.view) === 'list' ? 'list' : 'grid',
    pick: valid ? { field, returnTo } : undefined,
  };
}

/** The forwarded path for `GET /owner/media`. */
export function listPath(q: ListQuery): string {
  const p = new URLSearchParams();
  if (q.kind) p.set('kind', q.kind);
  if (q.q) p.set('q', q.q);
  if (q.cursor) p.set('cursor', q.cursor);
  // URLSearchParams writes a space as "+", which the forwarder does not allow: use %20.
  const s = p.toString().replace(/\+/g, '%20');
  return s ? `/owner/media?${s}` : '/owner/media';
}

/** A library link that keeps the view, filters and pick mode, replacing `change`. */
export function libraryHref(
  q: ListQuery,
  change: Partial<Record<'kind' | 'q' | 'cursor' | 'view', string | null>> = {},
): string {
  const p = new URLSearchParams();
  const next = {
    kind: q.kind,
    q: q.q,
    cursor: q.cursor,
    view: q.view === 'list' ? 'list' : undefined,
    ...change,
  };
  for (const [k, v] of Object.entries(next)) if (v) p.set(k, v);
  if (q.pick) {
    p.set('pick', q.pick.field);
    p.set('return', q.pick.returnTo);
  }
  const s = p.toString();
  return s ? `${LIBRARY}?${s}` : LIBRARY;
}

/**
 * Where a tile goes in pick mode: back to the page that asked, with the chosen image named as
 * `picked=<field>` and `mediaId=<id>` (the editor reads both).
 */
export function pickedHref(pick: { field: string; returnTo: string }, id: string): string {
  const base = safeReturnPath(pick.returnTo, LIBRARY);
  const sep = base.includes('?') ? '&' : '?';
  return `${base}${sep}picked=${encodeURIComponent(pick.field)}&mediaId=${encodeURIComponent(id)}`;
}

const isStr = (v: unknown): v is string => typeof v === 'string';

function isMedia(v: unknown): v is OwnerMedia {
  if (!v || typeof v !== 'object') return false;
  const m = v as Record<string, unknown>;
  return (
    isStr(m.id) &&
    UUID.test(m.id) &&
    isStr(m.originalName) &&
    isStr(m.contentType) &&
    isStr(m.rawUrl) &&
    isStr(m.rights) &&
    isStr(m.state) &&
    isStr(m.visibility) &&
    isStr(m.updatedAt) &&
    (m.kind === 'image' || m.kind === 'document') &&
    typeof m.version === 'number' &&
    typeof m.bytes === 'number' &&
    typeof m.decorative === 'boolean' &&
    Array.isArray(m.omittedLocales)
  );
}

export function isMediaPage(v: unknown): v is OwnerMediaPage {
  if (!v || typeof v !== 'object') return false;
  const p = v as { items?: unknown; nextCursor?: unknown };
  return (
    Array.isArray(p.items) &&
    p.items.every(isMedia) &&
    (p.nextCursor == null || (isStr(p.nextCursor) && CURSOR.test(p.nextCursor)))
  );
}

export function isMediaDetail(v: unknown): v is OwnerMediaDetail {
  if (!isMedia(v)) return false;
  const u = (v as { usedBy?: unknown }).usedBy;
  return Array.isArray(u) && u.every((x) => x && isStr(x.id) && isStr(x.kind) && isStr(x.title));
}

/** Whether an image still needs alt text in a language it is shown in (decorative needs none). */
export function altStatus(
  m: Pick<OwnerMedia, 'kind' | 'decorative' | 'altEn' | 'altVi' | 'omittedLocales'>,
): 'na' | 'decorative' | 'ok' | 'missing' {
  if (m.kind !== 'image') return 'na';
  if (m.decorative) return 'decorative';
  const need = (['en', 'vi'] as const).filter((l) => !m.omittedLocales.includes(l));
  const has = (l: 'en' | 'vi') => !!(l === 'en' ? m.altEn : m.altVi)?.trim();
  return need.every(has) ? 'ok' : 'missing';
}

/** What the upload and replace routes answer to the XHR path (`accept: application/json`). */
export type UploadJson = { id: string; name: string; thumbUrl?: string; hasAlt: boolean };

export function uploadJson(m: OwnerMedia): UploadJson {
  return {
    id: m.id,
    name: m.originalName,
    thumbUrl: m.thumbnailUrl ?? undefined,
    hasAlt: altStatus(m) !== 'missing',
  };
}

export type Notice =
  | 'uploaded'
  | 'refused'
  | 'rights-required'
  | 'replaced'
  | 'deleted'
  | 'in-use'
  | 'unpublish-first'
  | 'gone'
  | 'failed';

const at = (path: string, params: Record<string, string>) => {
  const p = new URLSearchParams(params);
  return `${path}?${p.toString()}`;
};
const detail = (id: string) => `${LIBRARY}/${id}`;
const EXPIRED = '/workspace/sign-in?m=expired';

/** No-JavaScript upload: back to the library with the outcome (a refusal names its reason). */
export function afterUpload(r: Forwarded): string {
  if (r.status === 401) return EXPIRED;
  if (r.status === 201 && isMedia(r.body)) return at(LIBRARY, { m: 'uploaded', id: r.body.id });
  const b = (r.body ?? {}) as { code?: unknown; reason?: unknown };
  const code = isStr(b.code) ? b.code : '';
  const reason = isStr(b.reason) ? b.reason : '';
  if (code === 'media_refused') return at(LIBRARY, { m: 'refused', r: reason });
  if (code === 'rate_limited' || r.status === 429)
    return at(LIBRARY, { m: 'refused', r: 'rate', s: String(Number(r.retryAfter) || 60) });
  if (code === 'busy' || r.status === 503) return at(LIBRARY, { m: 'refused', r: 'busy' });
  if (r.status === 413) return at(LIBRARY, { m: 'refused', r: 'size' });
  return at(LIBRARY, { m: 'failed' });
}

/** After `POST /owner/media/{id}/replace` without JavaScript. */
export function afterReplace(r: Forwarded, id: string): string {
  if (r.status === 401) return EXPIRED;
  if (r.status === 200 || r.status === 201) return `${detail(id)}?m=replaced`;
  if (r.status === 404) return `${LIBRARY}?m=gone`;
  if (r.status === 409) return `${detail(id)}?m=conflict`;
  const code = (r.body as { code?: unknown } | null)?.code;
  if (code === 'media_refused' || r.status === 413 || r.status === 415 || r.status === 429)
    return `${detail(id)}?m=failed`;
  return `${detail(id)}?m=failed`;
}

/** After `DELETE /owner/media/{id}`: used (409) and published (400) show a refusal on the page. */
export function afterDelete(r: Forwarded, id: string): string {
  if (r.status === 401) return EXPIRED;
  if (r.status === 204 || r.status === 404)
    return `${LIBRARY}?m=${r.status === 204 ? 'deleted' : 'gone'}`;
  if (r.status === 409) return `${detail(id)}?m=in-use`;
  if (r.status === 400) return `${detail(id)}?m=unpublish-first`;
  return `${detail(id)}?m=failed`;
}

const NOTICES: readonly Notice[] = [
  'uploaded',
  'refused',
  'rights-required',
  'replaced',
  'deleted',
  'in-use',
  'unpublish-first',
  'gone',
  'failed',
];
export const notice = (raw: string | string[] | undefined): Notice | null =>
  typeof raw === 'string' && (NOTICES as readonly string[]).includes(raw) ? (raw as Notice) : null;

/** The refusal behind `?m=refused&r=…` (the page maps it to copy; unknown reasons are "unknown"). */
export function refusalFromQuery(sp: Params): { code: string; seconds?: number } {
  const r = one(sp.r) ?? '';
  const known = ['type', 'size', 'dimensions', 'pdf-unsafe', 'corrupt', 'rate', 'busy'];
  return {
    code: known.includes(r) ? r : 'unknown',
    seconds: r === 'rate' ? Math.max(1, Math.min(86400, Number(one(sp.s)) || 60)) : undefined,
  };
}

/**
 * The metadata form as the API's `PUT` body. Decorative images send no alt text; blank fields
 * become `null` so the API clears them; `version` is the one the owner edited.
 */
export function metadataFromForm(
  get: (name: string) => string,
  kind: OwnerMedia['kind'],
): MediaMetadata | null {
  const version = Number(get('version'));
  if (!Number.isInteger(version) || version < 0) return null;
  const text = (n: string, max: number) => {
    const v = get(n).trim().slice(0, max);
    return v === '' ? null : v;
  };
  const decorative = kind === 'image' && get('decorative') === 'on';
  // Not editable here: carried through so a save never clears the item's omitted languages.
  const omitted = get('omitted')
    .split(',')
    .filter((l) => l === 'en' || l === 'vi');
  return {
    altEn: decorative ? null : text('altEn', ALT_MAX),
    altVi: decorative ? null : text('altVi', ALT_MAX),
    captionEn: text('captionEn', CAPTION_MAX),
    captionVi: text('captionVi', CAPTION_MAX),
    decorative,
    omittedLocales: omitted,
    rights: get('rights').trim().slice(0, RIGHTS_MAX),
    version,
  };
}

/** A 303 with a relative `Location` (the public origin is the edge's, not this server's). */
export const seeOther = (location: string): Response =>
  new Response(null, {
    status: 303,
    headers: { location, 'cache-control': 'private, no-store' },
  });

/** The preview source: the first WebP variant of at least 960 px, else the widest, else the master. */
export function previewUrl(m: Pick<OwnerMedia, 'rawUrl' | 'variants' | 'kind'>): string | null {
  if (m.kind !== 'image') return null;
  const base = m.rawUrl.replace(/\/original$/, '');
  const widths = [...m.variants].sort((a, b) => a - b);
  const w = widths.find((x) => x >= 960) ?? widths[widths.length - 1];
  return w ? `${base}/${w}` : m.rawUrl;
}

/** Item kind as shown in "Used by" ("project" → "Project"). */
export const kindLabel = (k: string): string =>
  k ? k.charAt(0).toUpperCase() + k.slice(1).replace(/[-_]/g, ' ') : '';

/**
 * Pick-mode contract for the editors (T024). A form field asks for an image by linking to
 * `/workspace/media?pick=<field>&return=<path>` (`pickerHref`). Choosing a tile goes back to
 * `<return>?picked=<field>&mediaId=<id>` (`pickedHref`). Those two query values come from the
 * address bar, so a page that reads them MUST NOT trust them: call `parsePicked(searchParams,
 * ALLOWED_FIELDS)` with the page's own field names, and use the id only after the API confirms
 * the asset exists (the save validates `mediaId` anyway). Anything else returns null.
 */
export function parsePicked(
  sp: Params,
  allowedFields: readonly string[],
): { field: string; id: string } | null {
  const field = one(sp.picked);
  const id = one(sp.mediaId);
  if (!field || !id || !allowedFields.includes(field)) return null;
  const safe = mediaId(id);
  return safe ? { field, id: safe } : null;
}

export type Values = {
  altEn: string;
  altVi: string;
  captionEn: string;
  captionVi: string;
  rights: string;
  decorative: boolean;
};

/** What the owner typed, as strings, so a refused save can put it back in the form. */
export function submittedValues(get: (name: string) => string): Values {
  return {
    altEn: get('altEn'),
    altVi: get('altVi'),
    captionEn: get('captionEn'),
    captionVi: get('captionVi'),
    rights: get('rights'),
    decorative: get('decorative') === 'on',
  };
}

export type SaveResult =
  | { status: 'saved' }
  | { status: 'refused'; problems: FieldProblem[] }
  | { status: 'conflict'; changedAt: string | null }
  | { status: 'invalid' | 'failed' | 'gone' | 'expired' };

/**
 * The API's answer to `PUT /owner/media/{id}` (and, on a 409, the latest copy it then fetched).
 * A conflict carries when the latest version was saved, for the banner.
 */
export function interpretSave(r: Forwarded, latest: unknown): SaveResult {
  if (r.status === 401) return { status: 'expired' };
  if (r.status === 200) return { status: 'saved' };
  if (r.status === 404) return { status: 'gone' };
  const code = (r.body as { code?: unknown } | null)?.code;
  if (r.status === 409 && code !== 'in_use') {
    const at = (latest as { updatedAt?: unknown } | null)?.updatedAt;
    return { status: 'conflict', changedAt: isStr(at) ? at : null };
  }
  // 422 publish-invalid: the live items that use this file would stop passing publish (N1).
  if (r.status === 422 && problemKind(r.body) === 'publish-invalid') {
    const problems = parseProblems((r.body as { problems?: unknown } | null)?.problems);
    if (problems.length > 0) return { status: 'refused', problems };
  }
  if (r.status === 400 || r.status === 422) return { status: 'invalid' };
  return { status: 'failed' };
}

/** What the metadata form shows after a save attempt (the server action's state). */
export type SaveState = {
  status: 'idle' | 'saved' | 'conflict' | 'invalid' | 'refused' | 'failed';
  /** One readable line per live-item problem of a refused save (N1). */
  lines?: RefusalLine[];
  /** Changes with every response, so the form re-initialises from `values` or the saved data. */
  key: number;
  /** The owner's own text from a refused save; absent after a save, when the saved data is shown. */
  values?: Values;
  /** When the latest version was saved elsewhere (conflict). */
  changedAt?: string;
  savedAt?: string;
};

export type RefusalLine = { kind: string; href: string | null; message: string };

/** Owner kind (API `snake_case`) → its label key and the workspace page that edits it. */
const OWNERS: Record<string, { label: string; page: string; perItem: boolean } | undefined> = {
  project: { label: 'ownerProject', page: 'projects', perItem: true },
  experience: { label: 'ownerExperience', page: 'experience', perItem: true },
  education: { label: 'ownerEducation', page: 'education', perItem: true },
  skill_group: { label: 'ownerSkillGroup', page: 'skills', perItem: true },
  social_profile: { label: 'ownerSocial', page: 'contact', perItem: false },
  profile: { label: 'ownerProfile', page: 'profile', perItem: false },
  contact_channel: { label: 'ownerContact', page: 'contact', perItem: false },
  resume: { label: 'ownerResume', page: 'resume', perItem: false },
};

/** `project[<uuid>].caseStudy.results[0].text` → its owner and the field inside it. */
export function splitOwner(field: string): { kind: string; id: string; rest: string } | null {
  const m = /^([a-z_]+)\[([0-9a-f-]{36})\]\.(.+)$/.exec(field);
  return m ? { kind: m[1]!, id: m[2]!, rest: m[3]! } : null;
}

/**
 * Readable lines for the problems a metadata change would cause in live items: the item's kind,
 * a link to its editor, and the problem sentence (built by `messageOf` from the inner field).
 */
export function refusalLines(
  problems: readonly FieldProblem[],
  label: (key: string) => string,
  messageOf: (p: FieldProblem) => string,
): RefusalLine[] {
  return problems.map((p) => {
    const o = splitOwner(p.field);
    const info = o ? OWNERS[o.kind] : undefined;
    const href =
      o && info ? `/workspace/portfolio/${info.page}${info.perItem ? `/${o.id}` : ''}` : null;
    return {
      kind: label(info?.label ?? 'ownerItem'),
      href,
      message: messageOf(o ? { ...p, field: o.rest } : p),
    };
  });
}
