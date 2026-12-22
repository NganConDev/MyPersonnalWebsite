import { afterCode } from '@/features/workspace/auth-flow';
import { forward } from '@/features/workspace/forward';
import { apiBase, field, incomingFrom, relay } from '@/features/workspace/server';

/** Code step: relay to `POST /auth/second-factor` with a code or a recovery code, then 303. */
export async function POST(request: Request): Promise<Response> {
  const form = await request.formData();
  const next = field(form, 'next');
  const recovery = form.has('recoveryCode');
  const body = recovery
    ? { recoveryCode: field(form, 'recoveryCode', 64) }
    : { code: field(form, 'code', 16) };
  const r = await forward(apiBase(), 'POST', '/auth/second-factor', incomingFrom(request.headers), {
    body,
    csrfToken: field(form, 'csrf', 64),
  });
  return relay(r, afterCode(r, next, recovery ? 'recovery' : 'code'));
}
