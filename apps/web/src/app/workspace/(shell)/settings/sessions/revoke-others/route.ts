import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';
import { afterRevokeOthers } from '@/features/workspace/settings/sessions-flow';

/** Sign out every other session: relay to `POST /owner/sessions/revoke-others` (US4). */
export async function POST(request: Request): Promise<Response> {
  const form = await request.formData();
  const r = await forward(
    apiBase(),
    'POST',
    '/owner/sessions/revoke-others',
    incomingFrom(request.headers),
    {
      csrfToken: field(form, 'csrf', 64),
    },
  );
  return relay(r, afterRevokeOthers(r));
}
