import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Forwarded } from '../workspace/forward-core.ts';
import {
  afterDelete,
  afterReplace,
  afterUpload,
  altStatus,
  isMediaDetail,
  interpretSave,
  isMediaPage,
  libraryHref,
  listPath,
  mediaId,
  metadataFromForm,
  parseListQuery,
  parsePicked,
  pickedHref,
  previewUrl,
  refusalFromQuery,
  refusalLines,
  splitOwner,
  submittedValues,
  uploadJson,
} from './media-flow.ts';

const ID = '0a1b2c3d-1111-4222-8333-444455556666';
const asset = (over: Record<string, unknown> = {}) => ({
  id: ID,
  originalName: 'hero.jpg',
  contentType: 'image/jpeg',
  rawUrl: `/api/v1/owner/media/${ID}/raw/original`,
  thumbnailUrl: `/api/v1/owner/media/${ID}/raw/320`,
  rights: 'Own work',
  state: 'draft',
  visibility: 'private',
  updatedAt: '2026-12-24T00:00:00Z',
  createdAt: '2026-12-24T00:00:00Z',
  kind: 'image',
  version: 1,
  bytes: 1000,
  decorative: false,
  omittedLocales: [],
  variants: [320, 960, 1600],
  attention: [],
  ...over,
});
const res = (status: number, body: unknown = null, extra: Partial<Forwarded> = {}): Forwarded => ({
  status,
  unavailable: false,
  setCookies: [],
  retryAfter: null,
  csrfToken: null,
  body,
  ...extra,
});

test('media ids are UUIDs only', () => {
  assert.equal(mediaId(ID), ID);
  assert.equal(mediaId('../x'), null);
  assert.equal(mediaId(`${ID}/raw`), null);
});

test('list query keeps only known values', () => {
  const q = parseListQuery({
    kind: 'script',
    q: '  hello\u0000 world ',
    cursor: 'not-a-cursor',
    view: 'list',
  });
  assert.deepEqual(q, {
    kind: undefined,
    q: 'hello  world',
    cursor: undefined,
    view: 'list',
    pick: undefined,
  });
  assert.equal(parseListQuery({ kind: 'image' }).kind, 'image');
  assert.equal(
    parseListQuery({ cursor: `1766473350000000.${ID}` }).cursor,
    `1766473350000000.${ID}`,
  );
  assert.equal(parseListQuery({ q: 'x'.repeat(300) }).q?.length, 100);
});

test('the forwarded list path encodes spaces as %20 and omits empty parts', () => {
  assert.equal(listPath(parseListQuery({})), '/owner/media');
  assert.equal(
    listPath(parseListQuery({ kind: 'document', q: 'my cv' })),
    '/owner/media?kind=document&q=my%20cv',
  );
});

test('pick mode accepts only a workspace return path and a plain field name', () => {
  const ok = parseListQuery({ pick: 'heroImage', return: '/workspace/portfolio/projects/1?x=1' });
  assert.deepEqual(ok.pick, {
    field: 'heroImage',
    returnTo: '/workspace/portfolio/projects/1?x=1',
  });
  assert.equal(parseListQuery({ pick: 'hero', return: 'https://evil.test/' }).pick, undefined);
  assert.equal(parseListQuery({ pick: 'hero', return: '//evil.test/' }).pick, undefined);
  assert.equal(parseListQuery({ pick: 'bad field!', return: '/workspace/x' }).pick, undefined);
  assert.equal(parseListQuery({ return: '/workspace/x' }).pick, undefined);
});

test('a picked tile returns to the page with the field and id', () => {
  const pick = { field: 'heroImage', returnTo: '/workspace/portfolio/p/1' };
  assert.equal(pickedHref(pick, ID), `/workspace/portfolio/p/1?picked=heroImage&mediaId=${ID}`);
  assert.equal(
    pickedHref({ ...pick, returnTo: '/workspace/portfolio/p/1?lang=vi' }, ID),
    `/workspace/portfolio/p/1?lang=vi&picked=heroImage&mediaId=${ID}`,
  );
  // A tampered return path falls back to the library, never off-site.
  assert.ok(
    pickedHref({ field: 'x', returnTo: 'https://evil.test' }, ID).startsWith('/workspace/media?'),
  );
});

test('library links keep filters, view and pick mode, and drop the cursor on change', () => {
  const q = parseListQuery({
    kind: 'image',
    view: 'list',
    pick: 'f',
    return: '/workspace/a',
    cursor: `1.${ID}`,
  });
  const href = libraryHref(q, { cursor: null, kind: 'document' });
  const p = new URL(href, 'http://x').searchParams;
  assert.equal(p.get('kind'), 'document');
  assert.equal(p.get('view'), 'list');
  assert.equal(p.get('pick'), 'f');
  assert.equal(p.get('return'), '/workspace/a');
  assert.equal(p.get('cursor'), null);
});

test('response guards reject malformed bodies', () => {
  assert.equal(isMediaPage({ items: [asset()], nextCursor: null }), true);
  assert.equal(isMediaPage({ items: [asset({ id: 'nope' })] }), false);
  assert.equal(isMediaPage({ items: [asset()], nextCursor: '../x' }), false);
  assert.equal(isMediaPage(null), false);
  assert.equal(
    isMediaDetail({ ...asset(), usedBy: [{ id: 'a', kind: 'project', title: 'Alpha' }] }),
    true,
  );
  assert.equal(isMediaDetail({ ...asset(), usedBy: [{ id: 1 }] }), false);
  assert.equal(isMediaDetail(asset()), false);
});

test('alt status', () => {
  const base: Parameters<typeof altStatus>[0] = {
    kind: 'image',
    decorative: false,
    altEn: 'x',
    altVi: 'y',
    omittedLocales: [],
  };
  assert.equal(altStatus(base), 'ok');
  assert.equal(altStatus({ ...base, altVi: '' }), 'missing');
  assert.equal(altStatus({ ...base, altVi: null, omittedLocales: ['vi'] }), 'ok');
  assert.equal(altStatus({ ...base, decorative: true, altEn: null, altVi: null }), 'decorative');
  assert.equal(altStatus({ ...base, kind: 'document', altEn: null }), 'na');
});

test('upload JSON for the progress bar', () => {
  const m = asset({ altEn: 'a', altVi: 'b' }) as never;
  assert.deepEqual(uploadJson(m), {
    id: ID,
    name: 'hero.jpg',
    thumbUrl: `/api/v1/owner/media/${ID}/raw/320`,
    hasAlt: true,
  });
  assert.equal(uploadJson(asset() as never).hasAlt, false);
});

test('no-JavaScript upload outcomes', () => {
  assert.equal(afterUpload(res(201, asset())), `/workspace/media?m=uploaded&id=${ID}`);
  assert.equal(afterUpload(res(401)), '/workspace/sign-in?m=expired');
  assert.equal(
    afterUpload(res(415, { code: 'media_refused', reason: 'type' })),
    '/workspace/media?m=refused&r=type',
  );
  assert.equal(
    afterUpload(res(429, { code: 'rate_limited' }, { retryAfter: '300' })),
    '/workspace/media?m=refused&r=rate&s=300',
  );
  assert.equal(afterUpload(res(503, { code: 'busy' })), '/workspace/media?m=refused&r=busy');
  assert.equal(afterUpload(res(413)), '/workspace/media?m=refused&r=size');
  assert.equal(afterUpload(res(403)), '/workspace/media?m=failed');
  assert.equal(afterUpload(res(0)), '/workspace/media?m=failed');
});

test('refusal from the query never trusts unknown reasons', () => {
  assert.deepEqual(refusalFromQuery({ r: 'pdf-unsafe' }), {
    code: 'pdf-unsafe',
    seconds: undefined,
  });
  assert.deepEqual(refusalFromQuery({ r: '<script>' }), { code: 'unknown', seconds: undefined });
  assert.equal(refusalFromQuery({ r: 'rate', s: '999999' }).seconds, 86400);
});

test('replace and delete outcomes', () => {
  assert.equal(afterReplace(res(200, asset()), ID), `/workspace/media/${ID}?m=replaced`);
  assert.equal(afterReplace(res(409), ID), `/workspace/media/${ID}?m=conflict`);
  assert.equal(afterDelete(res(204), ID), '/workspace/media?m=deleted');
  assert.equal(afterDelete(res(409, { code: 'in_use' }), ID), `/workspace/media/${ID}?m=in-use`);
  assert.equal(afterDelete(res(400), ID), `/workspace/media/${ID}?m=unpublish-first`);
  assert.equal(afterDelete(res(500), ID), `/workspace/media/${ID}?m=failed`);
});

test('metadata body: decorative drops alt text, blanks become null, omitted languages are kept', () => {
  const form: Record<string, string> = {
    altEn: ' A cat ',
    altVi: '',
    captionEn: '',
    captionVi: 'Mèo',
    rights: ' Own work ',
    version: '3',
    omitted: 'vi,xx',
  };
  const get = (n: string) => form[n] ?? '';
  assert.deepEqual(metadataFromForm(get, 'image'), {
    altEn: 'A cat',
    altVi: null,
    captionEn: null,
    captionVi: 'Mèo',
    decorative: false,
    omittedLocales: ['vi'],
    rights: 'Own work',
    version: 3,
  });
  form.decorative = 'on';
  const deco = metadataFromForm(get, 'image');
  assert.equal(deco?.decorative, true);
  assert.equal(deco?.altEn, null);
  assert.equal(metadataFromForm(get, 'document')?.decorative, false);
  form.version = 'abc';
  assert.equal(metadataFromForm(get, 'image'), null);
});

test('preview picks a ~960 px variant, never the master of an image with variants', () => {
  const m: Parameters<typeof previewUrl>[0] = {
    kind: 'image',
    rawUrl: `/api/v1/owner/media/${ID}/raw/original`,
    variants: [1600, 320, 960],
  };
  assert.equal(previewUrl(m), `/api/v1/owner/media/${ID}/raw/960`);
  assert.equal(previewUrl({ ...m, variants: [320] }), `/api/v1/owner/media/${ID}/raw/320`);
  assert.equal(previewUrl({ ...m, variants: [] }), m.rawUrl);
  assert.equal(previewUrl({ ...m, kind: 'document', variants: [] }), null);
});

test('a 409 is a conflict that names when the latest version was saved; nothing is thrown away', () => {
  const latest = { updatedAt: '2026-12-24T07:05:00Z' };
  assert.deepEqual(interpretSave(res(409, { code: 'content_changed_elsewhere' }), latest), {
    status: 'conflict',
    changedAt: '2026-12-24T07:05:00Z',
  });
  assert.deepEqual(interpretSave(res(409, { code: 'content_changed_elsewhere' }), null), {
    status: 'conflict',
    changedAt: null,
  });
  assert.equal(interpretSave(res(200, asset()), null).status, 'saved');
  assert.equal(interpretSave(res(400), null).status, 'invalid');
  assert.equal(interpretSave(res(404), null).status, 'gone');
  assert.equal(interpretSave(res(401), null).status, 'expired');
  assert.equal(interpretSave(res(500), null).status, 'failed');
  assert.equal(interpretSave(res(0), null).status, 'failed');
});

test('submitted values are returned exactly as typed (a refused save restores them)', () => {
  const form: Record<string, string> = {
    altEn: ' keep  me ',
    altVi: 'Mèo',
    captionEn: '',
    captionVi: 'x',
    rights: 'Licensed from A',
    decorative: 'on',
  };
  assert.deepEqual(
    submittedValues((n) => form[n] ?? ''),
    {
      altEn: ' keep  me ',
      altVi: 'Mèo',
      captionEn: '',
      captionVi: 'x',
      rights: 'Licensed from A',
      decorative: true,
    },
  );
});

test('picked values are validated against the page’s own field names and a UUID', () => {
  const ok = { picked: 'heroImage', mediaId: ID };
  assert.deepEqual(parsePicked(ok, ['heroImage', 'thumb']), { field: 'heroImage', id: ID });
  assert.equal(parsePicked(ok, ['thumb']), null);
  assert.equal(parsePicked({ ...ok, mediaId: '../x' }, ['heroImage']), null);
  assert.equal(parsePicked({ picked: 'heroImage' }, ['heroImage']), null);
  assert.equal(parsePicked({ ...ok, picked: ['heroImage'] }, ['heroImage']), null);
});

const PID = '9a1b2c3d-1111-4222-8333-444455556666';

test('a 422 publish-invalid save is "refused" with its problems; other 422s stay "invalid" (N1)', () => {
  const body = {
    type: 'about:blank#publish-invalid',
    problems: [{ field: `project[${PID}].caseStudy.screenshots[0]`, code: 'alt-required' }],
  };
  const r = interpretSave({ status: 422, body } as unknown as Forwarded, null);
  assert.equal(r.status, 'refused');
  if (r.status === 'refused') assert.equal(r.problems[0]?.field.startsWith('project['), true);
  assert.equal(
    interpretSave({ status: 422, body: { code: 'invalid_input' } } as never, null).status,
    'invalid',
  );
});

test('live-item problems read as the item kind, an editor link and the inner field (N1)', () => {
  assert.deepEqual(splitOwner(`project[${PID}].a.b`), { kind: 'project', id: PID, rest: 'a.b' });
  assert.equal(splitOwner('summary'), null);
  const lines = refusalLines(
    [
      {
        field: `project[${PID}].caseStudy.results[0].text`,
        locale: 'vi',
        code: 'missing-locale',
        message: '',
      },
      { field: `profile[${PID}].photo`, locale: null, code: 'alt-required', message: '' },
    ],
    (k) => `L:${k}`,
    (p) => `msg:${p.field}`,
  );
  assert.deepEqual(lines, [
    {
      kind: 'L:ownerProject',
      href: `/workspace/portfolio/projects/${PID}`,
      message: 'msg:caseStudy.results[0].text',
    },
    { kind: 'L:ownerProfile', href: '/workspace/portfolio/profile', message: 'msg:photo' },
  ]);
});

test('picker tiles are named from their visible content, not an aria-label (WCAG 2.5.3)', async () => {
  const { readFileSync } = await import('node:fs');
  for (const f of ['components/MediaTile.tsx', '../admin/components/MediaPicker.tsx']) {
    const src = readFileSync(new URL(f, import.meta.url), 'utf8');
    assert.doesNotMatch(src, /aria-label=\{fill\(t\.(pickUse|pickerSelect)/, f);
    assert.match(src, /adm-sr/, f);
  }
});
