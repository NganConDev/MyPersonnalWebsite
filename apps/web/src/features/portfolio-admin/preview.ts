/**
 * The shared preview route (design §5.5, C12). `GET /owner/projects/{id}/preview?locale=` answers
 * with the public project shape built from the saved draft. Other types (006 posts, …) add their
 * path here; 005 ships projects only.
 */
import type { components } from '@platform/api-client';

export type PreviewProject = components['schemas']['PublicProject'];

/** `type` route segment → owner API path segment; the types the preview can render. */
const TYPES: Record<string, string> = { projects: 'projects' };

export const previewType = (raw: string): string | null =>
  Object.prototype.hasOwnProperty.call(TYPES, raw) ? (TYPES[raw] as string) : null;

export const previewLang = (
  raw: string | string[] | undefined,
  fallback: 'en' | 'vi',
): 'en' | 'vi' => (raw === 'en' || raw === 'vi' ? raw : fallback);

export const previewPath = (api: string, id: string, lang: 'en' | 'vi') =>
  `/owner/${api}/${id}/preview?locale=${lang}`;

export const previewHref = (type: string, id: string, lang: 'en' | 'vi') =>
  `/workspace/preview/${type}/${id}?lang=${lang}`;

const isObj = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object';

/** A response is renderable only if it has the fields the body reads. */
export function isPreviewProject(v: unknown): v is PreviewProject {
  if (
    !isObj(v) ||
    typeof v.slug !== 'string' ||
    !Array.isArray(v.skills) ||
    !Array.isArray(v.links)
  )
    return false;
  const c = v.caseStudy;
  return (
    isObj(c) &&
    ['architecture', 'challenges', 'context', 'diagrams', 'results', 'screenshots'].every((k) =>
      Array.isArray(c[k]),
    )
  );
}

export type PreviewOutcome =
  | { kind: 'ok'; project: PreviewProject }
  | { kind: 'omitted' }
  | { kind: 'gone' }
  | { kind: 'unavailable' }
  | { kind: 'failed' };

/**
 * Decides what the page shows. A 404 from the preview is told apart by looking at the item itself:
 * if the item exists and omits this language the page "does not exist" in it; if it exists and shows this
 * language, the failure is reported as a failure.
 */
export function previewOutcome(
  preview: { status: number; unavailable: boolean; body: unknown },
  item: { status: number; body: unknown } | null,
  lang: 'en' | 'vi',
): PreviewOutcome {
  if (preview.unavailable) return { kind: 'unavailable' };
  if (preview.status === 200) {
    return isPreviewProject(preview.body)
      ? { kind: 'ok', project: preview.body }
      : { kind: 'failed' };
  }
  if (preview.status === 404) {
    if (!item || item.status === 404) return { kind: 'gone' };
    const omitted =
      isObj(item.body) &&
      Array.isArray(item.body.omittedLocales) &&
      item.body.omittedLocales.includes(lang);
    return omitted ? { kind: 'omitted' } : { kind: 'failed' };
  }
  return { kind: 'failed' };
}

// ── The profile (home page) preview: `GET /owner/profile/preview?locale=` ───────────────────────
export type PreviewPortfolio = components['schemas']['PublicPortfolio'];

export const profilePreviewPath = (lang: 'en' | 'vi') => `/owner/profile/preview?locale=${lang}`;
export const profilePreviewHref = (lang: 'en' | 'vi') => `/workspace/preview/profile?lang=${lang}`;

/** A response is renderable only if it has the lists the home body reads. */
export function isPreviewPortfolio(v: unknown): v is PreviewPortfolio {
  return (
    isObj(v) &&
    ['experience', 'education', 'skills', 'projects', 'resumes', 'social'].every((k) =>
      Array.isArray(v[k]),
    )
  );
}

export type ProfilePreviewOutcome =
  | { kind: 'ok'; portfolio: PreviewPortfolio }
  /** Nothing saved yet (no profile), or the profile omits this language. */
  | { kind: 'empty' }
  | { kind: 'unavailable' }
  | { kind: 'failed' };

export function profilePreviewOutcome(preview: {
  status: number;
  unavailable: boolean;
  body: unknown;
}): ProfilePreviewOutcome {
  if (preview.unavailable) return { kind: 'unavailable' };
  if (preview.status !== 200 || !isPreviewPortfolio(preview.body)) return { kind: 'failed' };
  return preview.body.profile ? { kind: 'ok', portfolio: preview.body } : { kind: 'empty' };
}
