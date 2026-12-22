import { afterCode } from '@/features/workspace/auth-flow';
import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';

/** Code step: relay to `POST /auth/second-factor`, then 303. */
export async function POST(request: Request): Promise<Response> {
  const form = await request.formData();
  const next = field(form, 'next');
  const r = await forward(apiBase(), 'POST', '/auth/second-factor', incomingFrom(request.headers), {
    body: { code: field(form, 'code', 16) },
    csrfToken: field(form, 'csrf', 64),
  });
  return relay(r, afterCode(r, next));
}
