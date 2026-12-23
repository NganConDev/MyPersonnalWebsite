import { defaultRights } from '@/features/media/copy';
import { handleReplace } from '@/features/media/upload-core';
import { forward } from '@/features/workspace/forward';
import { apiBase, incomingFrom, workspaceCopy } from '@/features/workspace/server';

export const dynamic = 'force-dynamic';

/** Replace the file (keeps the id, alt text and usages): `POST /owner/media/{id}/replace`. */
export async function POST(
  request: Request,
  { params }: { params: Promise<{ id: string }> },
): Promise<Response> {
  const { lang } = await workspaceCopy();
  return handleReplace(request, (await params).id, {
    incoming: incomingFrom(request.headers),
    forward: (method, path, incoming, options) =>
      forward(apiBase(), method, path, incoming, options),
    defaultRights: defaultRights(lang),
  });
}
