/**
 * The upload and replace route handlers' logic, with the forwarder and the request context
 * injected so it is unit-tested without Next. Review F2: the CSRF token is the form's own
 * `csrf` field; it is never fetched and never copied into the multipart body sent on.
 */
import { type Forwarded, type Incoming, type ForwardOptions } from '../workspace/forward-core.ts';
import {
  MAX_REQUEST_BYTES,
  type OwnerMedia,
  afterReplace,
  afterUpload,
  mediaId,
  uploadJson,
} from './media-flow.ts';

export type Deps = {
  incoming: Incoming;
  forward: (
    method: 'POST',
    path: string,
    incoming: Incoming,
    options: ForwardOptions,
  ) => Promise<Forwarded>;
};

const TEXT_FIELDS = ['altEn', 'altVi', 'captionEn', 'captionVi', 'decorative'] as const;
const UPLOAD_TIMEOUT_MS = 60_000;

const wantsJson = (request: Request) => (request.headers.get('accept') ?? '').includes('json');

function problem(status: number, code: string): Response {
  return Response.json(
    { code, status },
    { status, headers: { 'cache-control': 'private, no-store' } },
  );
}

function redirect(location: string): Response {
  return new Response(null, {
    status: 303,
    headers: { location, 'cache-control': 'private, no-store' },
  });
}

/** The API's answer to the XHR path: its status and Problem body, plus `Retry-After`. */
function json(r: Forwarded, ok: (m: OwnerMedia) => unknown): Response {
  const headers = new Headers({ 'cache-control': 'private, no-store' });
  if (r.retryAfter) headers.set('retry-after', r.retryAfter);
  if (r.status === 0) return problem(503, 'busy');
  if ((r.status === 200 || r.status === 201) && r.body) {
    return Response.json(ok(r.body as OwnerMedia), { status: r.status, headers });
  }
  return Response.json(r.body ?? { status: r.status }, { status: r.status, headers });
}

/**
 * Read a body, never more than `limit` bytes (N3). The caller has already checked Content-Length,
 * but a client can lie or stream chunked, so the real byte count is enforced while reading and the
 * read is cancelled at the cap. Returns null when the cap is exceeded.
 */
export async function readCapped(request: Request, limit: number): Promise<Uint8Array | null> {
  if (!request.body) return new Uint8Array();
  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.byteLength;
    if (total > limit) {
      await reader.cancel().catch(() => undefined);
      return null;
    }
    chunks.push(value);
  }
  const out = new Uint8Array(total);
  let at = 0;
  for (const c of chunks) {
    out.set(c, at);
    at += c.byteLength;
  }
  return out;
}

async function readForm(request: Request): Promise<FormData | Response> {
  const tooBig = () =>
    wantsJson(request)
      ? problem(413, 'payload_too_large')
      : redirect('/workspace/media?m=refused&r=size');
  // A missing or malformed Content-Length is refused before a byte is read (N3): browsers always
  // send it for a form upload, and an unbounded chunked body must not be buffered.
  const raw = request.headers.get('content-length');
  const len = raw !== null && /^\d+$/.test(raw) ? Number(raw) : NaN;
  if (!Number.isFinite(len)) {
    return wantsJson(request)
      ? problem(411, 'length_required')
      : redirect('/workspace/media?m=failed');
  }
  if (len > MAX_REQUEST_BYTES) return tooBig();
  try {
    const bytes = await readCapped(request, MAX_REQUEST_BYTES);
    if (!bytes) return tooBig();
    const type = request.headers.get('content-type') ?? '';
    return await new Response(bytes as BodyInit, { headers: { 'content-type': type } }).formData();
  } catch {
    return wantsJson(request) ? problem(400, 'bad_request') : redirect('/workspace/media?m=failed');
  }
}

const str = (form: FormData, name: string, max: number) => {
  const v = form.get(name);
  return typeof v === 'string' ? v.slice(0, max) : '';
};

/** `POST /workspace/media/upload` → `POST /owner/media`. */
export async function handleUpload(request: Request, deps: Deps): Promise<Response> {
  const form = await readForm(request);
  if (form instanceof Response) return form;
  const file = form.get('file');
  const out = new FormData();
  if (file instanceof File && file.size > 0) out.set('file', file, file.name);
  // Rights is the owner's own statement: never filled in on their behalf. Missing is a 400.
  const rights = str(form, 'rights', 200).trim();
  if (!rights) {
    return wantsJson(request)
      ? problem(400, 'rights_required')
      : redirect('/workspace/media?m=rights-required');
  }
  out.set('rights', rights);
  for (const k of TEXT_FIELDS) {
    const v = str(form, k, 600);
    if (v) out.set(k, v);
  }
  const csrf = str(form, 'csrf', 64);
  const r = await deps.forward('POST', '/owner/media', deps.incoming, {
    formData: out,
    csrfToken: csrf || undefined,
    timeoutMs: UPLOAD_TIMEOUT_MS,
  });
  return wantsJson(request) ? json(r, uploadJson) : redirect(afterUpload(r));
}

/** `POST /workspace/media/{id}/replace` → `POST /owner/media/{id}/replace`. */
export async function handleReplace(
  request: Request,
  rawId: string,
  deps: Deps,
): Promise<Response> {
  const id = mediaId(rawId);
  if (!id) return redirect('/workspace/media?m=gone');
  const form = await readForm(request);
  if (form instanceof Response) return form;
  const file = form.get('file');
  const out = new FormData();
  if (file instanceof File && file.size > 0) out.set('file', file, file.name);
  out.set('version', str(form, 'version', 12));
  const csrf = str(form, 'csrf', 64);
  const r = await deps.forward('POST', `/owner/media/${id}/replace`, deps.incoming, {
    formData: out,
    csrfToken: csrf || undefined,
    timeoutMs: UPLOAD_TIMEOUT_MS,
  });
  return wantsJson(request) ? json(r, uploadJson) : redirect(afterReplace(r, id));
}
