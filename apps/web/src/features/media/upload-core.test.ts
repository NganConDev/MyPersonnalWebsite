import assert from 'node:assert/strict';
import { test } from 'node:test';

import { forward, type Incoming } from '../workspace/forward-core.ts';
import { handleReplace, handleUpload, readCapped, type Deps } from './upload-core.ts';

const ID = '0a1b2c3d-1111-4222-8333-444455556666';
const incoming: Incoming = {
  cookie: 'ws_session=abc',
  origin: 'https://nnk.test',
  secFetchSite: 'same-origin',
  forwardedFor: '1.1.1.1',
  userAgent: 'ua',
};

function rig(status = 201, body: unknown = null, headers: Record<string, string> = {}) {
  const calls: { url: string; init: RequestInit }[] = [];
  const fetchImpl = (async (url: string, init: RequestInit) => {
    calls.push({ url, init });
    return new Response(body === null ? null : JSON.stringify(body), {
      status,
      headers: { 'content-type': 'application/problem+json', ...headers },
    });
  }) as unknown as typeof fetch;
  const deps: Deps = {
    incoming,
    forward: (method, path, inc, options) =>
      forward('http://api:8080', method, path, inc, { ...options, fetchImpl }),
  };
  return { calls, deps };
}

function post(fields: Record<string, string | File>, headers: Record<string, string> = {}) {
  const form = new FormData();
  for (const [k, v] of Object.entries(fields)) form.set(k, v);
  return new Request('https://nnk.test/workspace/media/upload', {
    method: 'POST',
    body: form,
    // A browser always sends the length; the handler refuses a request without it (N3).
    headers: { 'content-length': '1000', ...headers },
  });
}
const jpeg = () => new File([new Uint8Array([0xff, 0xd8, 0xff])], 'a.jpg', { type: 'image/jpeg' });
const sent = (c: { init: RequestInit }) => c.init.body as FormData;
const header = (c: { init: RequestInit }, n: string) => new Headers(c.init.headers).get(n);

test('the form’s csrf field becomes the header and never the body (F2)', async () => {
  const { calls, deps } = rig();
  await handleUpload(post({ csrf: 'tok-123', rights: 'Own work', file: jpeg() }), deps);
  const [c] = calls;
  assert.ok(c);
  assert.equal(c.url, 'http://api:8080/api/v1/owner/media');
  assert.equal(header(c, 'x-csrf-token'), 'tok-123');
  assert.equal(sent(c).get('csrf'), null);
  assert.equal(header(c, 'origin'), 'https://nnk.test');
  assert.equal(header(c, 'cookie'), 'ws_session=abc');
});

test('a missing csrf field sends no token; the API refuses and the owner is told', async () => {
  const { calls, deps } = rig(403, { code: 'forbidden', status: 403 });
  const res = await handleUpload(post({ rights: 'r', file: jpeg() }), deps);
  assert.equal(header(calls[0]!, 'x-csrf-token'), null);
  assert.equal(res.status, 303);
  assert.equal(res.headers.get('location'), '/workspace/media?m=failed');
});

test('a foreign token is passed as-is and the API’s 403 is never turned into success', async () => {
  const { calls, deps } = rig(403, { code: 'csrf', status: 403 });
  const res = await handleUpload(
    post({ csrf: 'someone-elses', rights: 'r', file: jpeg() }, { accept: 'application/json' }),
    deps,
  );
  assert.equal(header(calls[0]!, 'x-csrf-token'), 'someone-elses');
  assert.equal(res.status, 403);
});

test('a token supplied in a header is ignored: only the form field counts', async () => {
  const { calls, deps } = rig();
  await handleUpload(post({ rights: 'r', file: jpeg() }, { 'x-csrf-token': 'from-header' }), deps);
  assert.equal(header(calls[0]!, 'x-csrf-token'), null);
});

test('the owner’s rights text is forwarded as typed; other fields are copied, unknown ones dropped', async () => {
  const { calls, deps } = rig();
  await handleUpload(
    post({
      csrf: 't',
      rights: 'Licensed from A',
      file: jpeg(),
      altEn: 'A cat',
      evil: 'x',
      version: '9',
    }),
    deps,
  );
  const f = sent(calls[0]!);
  assert.equal(f.get('rights'), 'Licensed from A');
  assert.equal(f.get('altEn'), 'A cat');
  assert.equal(f.get('evil'), null);
  assert.equal(f.get('version'), null);
  assert.ok(f.get('file') instanceof File);
});

test('the progress-bar path gets the API’s refusal body, status and Retry-After', async () => {
  const { deps } = rig(429, { code: 'rate_limited', status: 429 }, { 'retry-after': '120' });
  const res = await handleUpload(
    post({ csrf: 't', rights: 'r', file: jpeg() }, { accept: 'application/json' }),
    deps,
  );
  assert.equal(res.status, 429);
  assert.equal(res.headers.get('retry-after'), '120');
  assert.equal(((await res.json()) as { code: string }).code, 'rate_limited');
});

test('success to the progress bar is the small upload summary', async () => {
  const asset = {
    id: ID,
    originalName: 'a.jpg',
    contentType: 'image/jpeg',
    rawUrl: `/api/v1/owner/media/${ID}/raw/original`,
    thumbnailUrl: `/api/v1/owner/media/${ID}/raw/320`,
    rights: 'Own work',
    state: 'draft',
    visibility: 'private',
    updatedAt: 'x',
    kind: 'image',
    version: 1,
    bytes: 3,
    decorative: false,
    omittedLocales: [],
  };
  const { deps } = rig(201, asset, { 'content-type': 'application/json' });
  const res = await handleUpload(
    post({ csrf: 't', rights: 'r', file: jpeg() }, { accept: 'application/json' }),
    deps,
  );
  assert.equal(res.status, 201);
  const body = (await res.json()) as { id: string; name: string; hasAlt: boolean };
  assert.deepEqual([body.id, body.name, body.hasAlt], [ID, 'a.jpg', false]);
});

test('an oversized request is refused before anything is forwarded', async () => {
  const { calls, deps } = rig();
  const big = post(
    { csrf: 't' },
    { 'content-length': String(50 * 1024 * 1024), accept: 'application/json' },
  );
  const res = await handleUpload(big, deps);
  assert.equal(res.status, 413);
  assert.equal(calls.length, 0);
});

test('an unreachable API is "busy", not a silent success', async () => {
  const deps: Deps = {
    incoming,
    forward: (method, path, inc, options) =>
      forward('http://api:8080', method, path, inc, {
        ...options,
        fetchImpl: (async () => {
          throw new Error('down');
        }) as unknown as typeof fetch,
      }),
  };
  const res = await handleUpload(
    post({ csrf: 't', rights: 'r', file: jpeg() }, { accept: 'application/json' }),
    deps,
  );
  assert.equal(res.status, 503);
});

test('replace forwards the version and the form’s token to the asset’s own path only', async () => {
  const { calls, deps } = rig(200, null);
  await handleReplace(post({ csrf: 'tok', version: '4', file: jpeg() }), ID, deps);
  const c = calls[0]!;
  assert.equal(c.url, `http://api:8080/api/v1/owner/media/${ID}/replace`);
  assert.equal(header(c, 'x-csrf-token'), 'tok');
  assert.equal(sent(c).get('version'), '4');
  const bad = await handleReplace(post({ csrf: 'tok', file: jpeg() }), '../auth/x', deps);
  assert.equal(bad.status, 303);
  assert.equal(calls.length, 1);
});

test('a missing or blank rights field is refused, never filled in, and nothing is forwarded', async () => {
  const { calls, deps } = rig();
  const json = await handleUpload(
    post({ csrf: 't', file: jpeg() }, { accept: 'application/json' }),
    deps,
  );
  assert.equal(json.status, 400);
  assert.equal(((await json.json()) as { code: string }).code, 'rights_required');
  const blank = await handleUpload(post({ csrf: 't', rights: '   ', file: jpeg() }), deps);
  assert.equal(blank.status, 303);
  assert.equal(blank.headers.get('location'), '/workspace/media?m=rights-required');
  assert.equal(calls.length, 0);
});

test('a request without a Content-Length is refused before reading (N3)', async () => {
  const { calls, deps } = rig();
  const req = new Request('https://nnk.test/workspace/media/upload', {
    method: 'POST',
    body: new FormData(),
    headers: { accept: 'application/json' },
  });
  req.headers.delete('content-length');
  const res = await handleUpload(req, deps);
  assert.equal(res.status, 411);
  assert.equal(calls.length, 0);
});

test('a body larger than it claims is cut off at the cap, not buffered (N3)', async () => {
  const chunk = new Uint8Array(1024);
  let sent = 0;
  const body = new ReadableStream<Uint8Array>({
    pull(c) {
      sent += chunk.length;
      c.enqueue(chunk);
    },
  });
  const req = new Request('https://nnk.test/x', {
    method: 'POST',
    body,
    duplex: 'half',
  } as RequestInit);
  assert.equal(await readCapped(req, 10 * 1024), null);
  assert.ok(sent < 100 * 1024, `read ${sent} bytes`);
  const ok = new Request('https://nnk.test/x', { method: 'POST', body: 'abc' });
  assert.equal((await readCapped(ok, 10))?.byteLength, 3);
});
