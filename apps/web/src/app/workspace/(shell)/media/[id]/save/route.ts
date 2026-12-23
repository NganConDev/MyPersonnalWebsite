import { afterSave, mediaId, metadataFromForm, seeOther } from '@/features/media/media-flow';
import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';

export const dynamic = 'force-dynamic';

/** Save alt text, captions and rights: `PUT /owner/media/{id}`; `version` is the optimistic lock. */
export async function POST(
  request: Request,
  { params }: { params: Promise<{ id: string }> },
): Promise<Response> {
  const id = mediaId((await params).id);
  if (!id) return seeOther('/workspace/media?m=gone');
  const form = await request.formData();
  const kind = field(form, 'kind', 12) === 'document' ? 'document' : 'image';
  const body = metadataFromForm((n) => field(form, n, 700), kind);
  if (!body) return seeOther(`/workspace/media/${id}?m=invalid`);
  const r = await forward(apiBase(), 'PUT', `/owner/media/${id}`, incomingFrom(request.headers), {
    body,
    csrfToken: field(form, 'csrf', 64),
  });
  return relay(r, afterSave(r, id));
}
