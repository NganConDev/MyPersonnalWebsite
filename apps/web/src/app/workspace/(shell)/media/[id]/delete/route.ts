import { afterDelete, mediaId, seeOther } from '@/features/media/media-flow';
import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';

export const dynamic = 'force-dynamic';

/** Delete an unused, unpublished asset: `DELETE /owner/media/{id}` (409 in use, 400 published). */
export async function POST(
  request: Request,
  { params }: { params: Promise<{ id: string }> },
): Promise<Response> {
  const id = mediaId((await params).id);
  if (!id) return seeOther('/workspace/media?m=gone');
  const form = await request.formData();
  const r = await forward(
    apiBase(),
    'DELETE',
    `/owner/media/${id}`,
    incomingFrom(request.headers),
    {
      csrfToken: field(form, 'csrf', 64),
    },
  );
  return relay(r, afterDelete(r, id));
}
