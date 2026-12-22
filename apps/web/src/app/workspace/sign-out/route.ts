import { afterSignOut } from '@/features/workspace/auth-flow';
import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';

/** Sign out: relay to `POST /auth/sign-out`, which ends the session server-side. */
export async function POST(request: Request): Promise<Response> {
  const form = await request.formData();
  const r = await forward(apiBase(), 'POST', '/auth/sign-out', incomingFrom(request.headers), {
    csrfToken: field(form, 'csrf', 64),
  });
  return relay(r, afterSignOut(r));
}
