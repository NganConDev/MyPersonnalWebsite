import { afterPassword } from '@/features/workspace/auth-flow';
import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';

/** Password step (no JavaScript needed): relay to `POST /auth/sign-in`, then 303. */
export async function POST(request: Request): Promise<Response> {
  const form = await request.formData();
  const next = field(form, 'next');
  const r = await forward(apiBase(), 'POST', '/auth/sign-in', incomingFrom(request.headers), {
    body: { username: field(form, 'username', 64), password: field(form, 'password', 1024) },
    csrfToken: field(form, 'csrf', 64),
  });
  return relay(r, afterPassword(r, next));
}
