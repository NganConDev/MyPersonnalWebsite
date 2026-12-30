import { handleUpload } from '@/features/media/upload-core';
import { forward } from '@/features/workspace/forward';
import { apiBase, incomingFrom } from '@/features/workspace/server';

export const dynamic = 'force-dynamic';

/**
 * Upload (T023): relays the multipart form to `POST /owner/media` with the session cookie, the
 * browser's Origin and the form's own `csrf` field as `X-CSRF-Token` (F2). `Accept: application/json`
 * (the progress bar) gets the API's status and Problem body; a plain form post gets a 303.
 */
export async function POST(request: Request): Promise<Response> {
  return handleUpload(request, {
    incoming: incomingFrom(request.headers),
    forward: (method, path, incoming, options) =>
      forward(apiBase(), method, path, incoming, options),
  });
}
