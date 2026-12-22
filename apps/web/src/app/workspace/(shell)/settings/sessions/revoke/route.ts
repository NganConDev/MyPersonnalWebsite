import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';
import { SESSIONS, afterRevoke, sessionId } from '@/features/workspace/settings/sessions-flow';

/** Sign out one session: relay to `DELETE /owner/sessions/{id}` (US4). */
export async function POST(request: Request): Promise<Response> {
  const form = await request.formData();
  const id = sessionId(field(form, 'id', 64));
  if (!id) {
    return new Response(null, {
      status: 303,
      headers: { location: `${SESSIONS}?m=gone`, 'cache-control': 'private, no-store' },
    });
  }
  const r = await forward(
    apiBase(),
    'DELETE',
    `/owner/sessions/${id}`,
    incomingFrom(request.headers),
    {
      csrfToken: field(form, 'csrf', 64),
    },
  );
  return relay(r, afterRevoke(r, field(form, 'current', 8) === '1'));
}
