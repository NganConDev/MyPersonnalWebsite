'use server';

import { revalidatePath } from 'next/cache';
import { redirect } from 'next/navigation';

import { adminCopy } from '../admin/copy';
import { safeReturnPath } from '../admin/table';
import { portfolioCopy } from '../portfolio-admin/copy';
import { problemMessage } from '../portfolio-admin/summary';
import { mediaCopy } from './copy';
import { forward } from '../workspace/forward';
import { apiBase, field, incomingNow, workspaceCopy } from '../workspace/server';
import { zoned } from '../workspace/time';
import {
  type SaveState,
  type Values,
  interpretSave,
  refusalLines,
  mediaId,
  metadataFromForm,
  submittedValues,
} from './media-flow';

/**
 * Saves the metadata form (`PUT /owner/media/{id}`). The CSRF token is the form's own `csrf`
 * field (review F2). A refusal returns what the owner typed, so the form keeps it: nothing the
 * owner wrote is discarded by a conflict or a validation error.
 */
export async function saveMedia(_prev: SaveState, form: FormData): Promise<SaveState> {
  const id = mediaId(field(form, 'id', 40));
  if (!id) redirect('/workspace/media?m=gone');
  const get = (n: string) => field(form, n, 700);
  const values: Values = submittedValues(get);
  const key = Date.now();
  const body = metadataFromForm(get, get('kind') === 'document' ? 'document' : 'image');
  if (!body || !body.rights) return { status: 'invalid', key, values };

  const incoming = await incomingNow();
  const r = await forward(apiBase(), 'PUT', `/owner/media/${id}`, incoming, {
    body,
    csrfToken: field(form, 'csrf', 64),
  });
  const latest =
    r.status === 409
      ? (await forward(apiBase(), 'GET', `/owner/media/${id}`, incoming)).body
      : null;
  const result = interpretSave(r, latest);

  switch (result.status) {
    case 'expired':
      redirect('/workspace/sign-in?m=expired');
    case 'gone':
      redirect('/workspace/media?m=gone');
    case 'saved': {
      revalidatePath(`/workspace/media/${id}`);
      // "Save draft" in the leave bar means save, then go: only to a workspace path (F8).
      const next = safeReturnPath(get('next'), '');
      if (next) redirect(next);
      const { lang, zone } = await workspaceCopy();
      const z = zoned(new Date(), zone, lang, { timeOnly: true });
      return { status: 'saved', key, savedAt: z ? `${z.text} ${z.label}` : undefined };
    }
    case 'conflict':
      return {
        status: 'conflict',
        key,
        values,
        changedAt: result.changedAt ?? new Date().toISOString(),
      };
    case 'refused': {
      const { lang } = await workspaceCopy();
      const t = adminCopy(lang);
      const p = portfolioCopy(lang);
      const m = mediaCopy(lang) as Record<string, string>;
      return {
        status: 'refused',
        key,
        values,
        lines: refusalLines(
          result.problems,
          (k) => m[k] ?? '',
          (pr) => problemMessage(pr, t, p),
        ),
      };
    }
    default:
      return { status: result.status, key, values };
  }
}
