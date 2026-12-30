// T025 (Feature 005 US3): the media library end to end. UNRUN: authored against the shipped UI
// (features/media, features/admin DropZone and MediaPicker), contracts/cms-api.md and research R8,
// not yet executed on a stack; expect selector tuning on the first run.
// Runs only on an isolated stack with E2E_OWNER_RESET=1 (resets the e2e owner; the owner's own
// stacks are never touched).
//
// Covered: upload accepted (rights required first) · refused uploads name their reason (client
// SVG check, server sniff, PDF active content, dimensions, corrupt, size) · camera, GPS and PDF
// metadata gone from every stored and served file · alt text per language and the decorative
// switch · served-byte headers (nosniff, CSP, CORP, Content-Disposition, cache, noindex) on
// /media, /files and the inline /files/…/view route, and their indistinguishable 404s · replace
// keeps the id, alt text and usages · the picker (dialog and no-JavaScript link) · delete refused
// while in use (UI and API) · delete of an unused draft.
import { readFileSync } from 'node:fs';

import { expect, test, type APIRequestContext, type Browser, type Page } from '@playwright/test';

import {
  PASSWORD,
  enabled,
  enroll,
  freshCode,
  freshOwner,
  resetThrottles,
  signInPassword,
} from './owner-support.ts';

test.skip(!enabled, 'needs E2E_OWNER_RESET=1 (resets the e2e owner of the running stack)');
test.describe.configure({ mode: 'serial', timeout: 180_000 });

const FX = new URL('../../apps/api/tests/fixtures/media/', import.meta.url);
type Entry = {
  file: string;
  outcome: 'accept' | 'refuse';
  reason?: string;
  mustNotSurvive?: string[];
};
const MANIFEST: Entry[] = JSON.parse(readFileSync(new URL('manifest.json', FX), 'utf8'));
const markers = (file: string) => MANIFEST.find((e) => e.file === file)?.mustNotSurvive ?? [];
const fixture = (file: string) => readFileSync(new URL(file, FX));

const run = Date.now().toString(36);
/** Every upload is renamed so this run's files are easy to find (and never collide). */
const named = (file: string, mimeType: string) => ({
  name: `e2e-${run}-${file.split('/').pop()}`,
  mimeType,
  buffer: fixture(file),
});
const RIGHTS = 'E2E fixture (synthetic, no rights holder)';
const CSP = "default-src 'none'; sandbox";
const VIEW_CSP = "default-src 'none'; frame-ancestors 'none'";

let key = '';
let photoId = '';
let pdfId = '';
/** T046 N2: the published, public project whose case study shows the photo (removed later). */
let showcase = { id: '', version: 0 };

test.beforeAll(async ({ browser }) => {
  test.setTimeout(150_000);
  freshOwner();
  resetThrottles();
  const p = await browser.newPage();
  await p.goto('/workspace/sign-in');
  await signInPassword(p);
  key = await enroll(p);
  await p.close();
});
test.beforeEach(() => resetThrottles());

async function signedIn(browser: Browser): Promise<Page> {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/workspace/sign-in');
  await signInPassword(page, PASSWORD);
  await page.getByLabel('Code').fill(await freshCode(key));
  await page.getByRole('button', { name: 'Verify' }).click();
  await expect(page.getByRole('heading', { name: 'Overview' })).toBeVisible();
  return page;
}

/** The owner JSON API through the edge, with the page's cookies, Origin and CSRF token. */
async function ownerApi(page: Page) {
  const origin = new URL(page.url()).origin;
  const session = await page.request.get('/api/v1/auth/session');
  expect(session.status()).toBe(200);
  const csrf = ((await session.json()) as { csrfToken: string }).csrfToken;
  const headers = { Origin: origin, 'X-CSRF-Token': csrf };
  return {
    get: (path: string) => page.request.get(`/api/v1${path}`),
    send: (method: 'POST' | 'PUT' | 'DELETE', path: string, data?: unknown) =>
      page.request.fetch(`/api/v1${path}`, { method, headers, data }),
    multipart: (
      path: string,
      multipart: NonNullable<Parameters<APIRequestContext['post']>[1]>['multipart'],
    ) => page.request.post(`/api/v1${path}`, { headers, multipart }),
  };
}
type Media = {
  id: string;
  version: number;
  width: number | null;
  height: number | null;
  altEn: string | null;
  altVi: string | null;
  variants: number[];
  publicUrl: string | null;
  rawUrl: string;
  usedBy?: { kind: string; id: string; title: string }[];
};
/**
 * T046 N2: a file is served publicly only while a published, public item uses it. These put the
 * photo on a live project's case study and the PDF on the published English résumé.
 */
async function showOnProject(page: Page, imageId: string) {
  const api = await ownerApi(page);
  const created = await api.send('POST', '/owner/projects', {
    version: 0,
    slug: `e2e-media-${run}`,
    titleEn: `Media showcase ${run}`,
    titleVi: `Trưng bày ${run}`,
    summaryEn: 'A project that shows the photo.',
    summaryVi: 'Một dự án hiển thị ảnh.',
    roleEn: 'Engineer',
    roleVi: 'Kỹ sư',
    startMonth: '2024-01',
    omittedLocales: [],
    links: [],
    skillIds: [],
    caseStudy: {
      context: [{ en: 'Why it exists.', vi: 'Vì sao có nó.' }],
      screenshots: [imageId],
    },
  });
  expect(created.status(), await created.text()).toBe(201);
  const c = (await created.json()) as { id: string; version: number };
  const pub = await api.send('POST', `/owner/projects/${c.id}/publish`, {
    version: c.version,
    visibility: 'public',
  });
  expect(pub.status(), await pub.text()).toBe(200);
  showcase = { id: c.id, version: ((await pub.json()) as { version: number }).version };
}
async function removeShowcase(page: Page) {
  const api = await ownerApi(page);
  const archived = await api.send('POST', `/owner/projects/${showcase.id}/archive`, {
    version: showcase.version,
  });
  expect(archived.status(), await archived.text()).toBe(200);
  const deleted = await api.send('DELETE', `/owner/projects/${showcase.id}`);
  expect(deleted.status(), await deleted.text()).toBe(204);
}
async function showOnResume(page: Page, documentId: string) {
  const api = await ownerApi(page);
  const all = (await (await api.get('/owner/resumes')).json()) as {
    locale: string;
    version: number;
  }[];
  const put = await api.send('PUT', '/owner/resumes/en', {
    version: all.find((r) => r.locale === 'en')?.version ?? 0,
    mediaId: documentId,
    filename: `e2e-${run}.pdf`,
    updatedOn: '2026-01-01',
  });
  expect(put.status(), await put.text()).toBeLessThan(300);
  const r = (await put.json()) as {
    id: string;
    version: number;
    state: string;
    visibility: string;
  };
  if (r.state !== 'published' || r.visibility !== 'public') {
    const pub = await api.send('POST', `/owner/resumes/${r.id}/publish`, {
      version: r.version,
      visibility: 'public',
    });
    expect(pub.status(), await pub.text()).toBe(200);
  }
}

async function media(page: Page, id: string): Promise<Media> {
  const r = await (await ownerApi(page)).get(`/owner/media/${id}`);
  expect(r.status()).toBe(200);
  return (await r.json()) as Media;
}

function expectNoMarkers(bytes: Buffer, file: string, where: string) {
  for (const m of markers(file)) expect(bytes.includes(m), `${m} in ${where}`).toBe(false);
}

/** The R8 header set every served byte response carries (hits and misses alike). */
function expectSecurityHeaders(h: Record<string, string>, csp = CSP) {
  expect(h['x-content-type-options']).toBe('nosniff');
  expect(h['content-security-policy']).toBe(csp);
}

async function dropZone(page: Page) {
  // The library's drop zone: the rights field first, then the file input under the drop label.
  return {
    rights: page.getByLabel('Rights holder'),
    input: page.getByLabel(/^Drop JPEG, PNG, WebP or PDF here/),
    rows: page.locator('.adm-uploads .adm-upload-row'),
  };
}

test('upload: rights are asked first, then a photo is accepted and cleaned', async ({
  browser,
}) => {
  const page = await signedIn(browser);
  await page.goto('/workspace/media');
  await expect(page.getByRole('heading', { level: 1, name: 'Media' })).toBeVisible();
  const zone = await dropZone(page);

  // Without a rights holder nothing is sent: the field says why and takes focus.
  await zone.input.setInputFiles(named('accepted/exif-gps.jpg', 'image/jpeg'));
  // Shown on the field (as its description) and announced through the live region.
  const needRights = 'Enter who holds the rights before uploading.';
  await expect(zone.rights).toHaveAccessibleDescription(new RegExp(needRights.replace('.', '\\.')));
  await expect(page.locator('.adm-field-error', { hasText: needRights })).toBeVisible();
  await expect(page.getByRole('status').filter({ hasText: needRights })).toHaveCount(1);
  await expect(zone.rights).toBeFocused();
  await expect(zone.rows).toHaveCount(0);

  await zone.rights.fill(RIGHTS);
  await zone.input.setInputFiles(named('accepted/exif-gps.jpg', 'image/jpeg'));
  const row = zone.rows.filter({ hasText: `e2e-${run}-exif-gps.jpg` });
  await expect(row.getByText('Uploaded. Location and camera data removed.')).toBeVisible();
  const addAlt = row.getByRole('link', { name: 'Add alt text' });
  photoId = (await addAlt.getAttribute('href'))!.match(
    /\/workspace\/media\/([0-9a-f-]{36})#alt$/,
  )![1]!;

  // A PDF with author and producer details.
  await zone.input.setInputFiles(named('accepted/metadata.pdf', 'application/pdf'));
  const pdfRow = zone.rows.filter({ hasText: `e2e-${run}-metadata.pdf` });
  await expect(pdfRow.getByText('Uploaded. Author and software details removed.')).toBeVisible();

  // Both are in the library, as drafts, under this run's names.
  await page.goto(`/workspace/media?q=e2e-${run}`);
  await expect(
    page.getByRole('link', { name: new RegExp(`e2e-${run}-exif-gps\\.jpg`) }),
  ).toBeVisible();
  const list = (await (await (await ownerApi(page)).get(`/owner/media?q=e2e-${run}`)).json()) as {
    items: (Media & { originalName: string; kind: string })[];
  };
  pdfId = list.items.find((m) => m.originalName.endsWith('metadata.pdf'))!.id;
  expect(pdfId).toMatch(/^[0-9a-f-]{36}$/);
});

test('refused uploads name the reason and store nothing', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto('/workspace/media');
  const zone = await dropZone(page);
  await zone.rights.fill(RIGHTS);
  const cases: [file: string, mime: string, message: string][] = [
    // Declared type and name are ignored: an SVG named .png is refused by the server's sniff.
    ['refused/svg-named.png', 'image/png', 'The file’s contents aren’t JPEG, PNG, WebP or PDF.'],
    ['refused/js.pdf', 'application/pdf', 'This PDF contains active content or is encrypted'],
    [
      'refused/encrypted.pdf',
      'application/pdf',
      'This PDF contains active content or is encrypted',
    ],
    ['refused/bomb-30000px.png', 'image/png', 'The image’s dimensions are over the allowed limit.'],
    ['refused/truncated-scan.jpg', 'image/jpeg', 'The file couldn’t be read. It may be damaged.'],
    // Never sent: the client refuses SVG before any request.
    ['refused/image.svg', 'image/svg+xml', 'SVG files aren’t accepted. Use PNG or WebP.'],
  ];
  for (const [file, mime, message] of cases) {
    await zone.input.setInputFiles(named(file, mime));
    const row = zone.rows.filter({ hasText: `e2e-${run}-${file.split('/').pop()}` });
    await expect(row.getByText(/^Refused: /)).toContainText(message);
  }
  // Over 10 MB: refused in the browser, and by the API while streaming (never buffered).
  const big = Buffer.concat([fixture('accepted/exif-gps.jpg'), Buffer.alloc(10 * 1024 * 1024)]);
  await zone.input.setInputFiles({
    name: `e2e-${run}-big.jpg`,
    mimeType: 'image/jpeg',
    buffer: big,
  });
  await expect(
    zone.rows.filter({ hasText: `e2e-${run}-big.jpg` }).getByText(/^Refused: /),
  ).toBeVisible();
  const api = await ownerApi(page);
  const r = await api.multipart('/owner/media', {
    rights: RIGHTS,
    file: { name: `e2e-${run}-big-api.jpg`, mimeType: 'image/jpeg', buffer: big },
  });
  expect(r.status()).toBe(413);
  expect(((await r.json()) as { reason?: string }).reason).toBe('size');

  // Nothing refused was stored: only the two accepted uploads carry this run's prefix.
  const list = (await (await api.get(`/owner/media?q=e2e-${run}`)).json()) as {
    items: { originalName: string }[];
  };
  expect(list.items.map((m) => m.originalName).sort()).toEqual(
    [`e2e-${run}-exif-gps.jpg`, `e2e-${run}-metadata.pdf`].sort(),
  );
});

test('stored files carry no camera, GPS or author metadata', async ({ browser }) => {
  const page = await signedIn(browser);
  const photo = await media(page, photoId);
  const original = await page.request.get(photo.rawUrl.replace(/\/raw.*$/, '/raw/original'));
  expect(original.status()).toBe(200);
  expect(original.headers()['cache-control']).toContain('no-store');
  expectNoMarkers(await original.body(), 'accepted/exif-gps.jpg', 'the stored original');
  for (const w of photo.variants) {
    const v = await page.request.get(`/api/v1/owner/media/${photoId}/raw/${w}`);
    expect(v.status()).toBe(200);
    expect(v.headers()['content-type']).toBe('image/webp');
    expectNoMarkers(await v.body(), 'accepted/exif-gps.jpg', `the ${w} px variant`);
  }
  const pdf = await page.request.get(`/api/v1/owner/media/${pdfId}/raw/original`);
  expect(pdf.status()).toBe(200);
  expectNoMarkers(await pdf.body(), 'accepted/metadata.pdf', 'the stored PDF');
});

test('alt text per language; decorative turns it off', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto(`/workspace/media/${photoId}`);
  await expect(
    page.getByRole('heading', { level: 1, name: `e2e-${run}-exif-gps.jpg` }),
  ).toBeVisible();
  // Uploaded without alt text: the library says so.
  await expect(page.locator('#med-alt-en')).toHaveValue('');
  await page.locator('#med-alt-en').fill('A grey test square.');
  await page.locator('#med-alt-vi').fill('Một ô vuông xám để kiểm thử.');
  await expect(page.locator('#med-alt-vi')).toHaveAttribute('lang', 'vi');
  // Decorative disables both alt fields (screen readers skip the image).
  const deco = page.getByLabel('Decorative image');
  await deco.check();
  await expect(page.locator('#med-alt-en')).toBeDisabled();
  await expect(page.locator('#med-alt-vi')).toBeDisabled();
  await deco.uncheck();
  await page.getByRole('button', { name: 'Save changes' }).click();
  // Saved in place: the action bar status reads "Saved <time>" (no redirect notice).
  await expect(page.getByRole('status').filter({ hasText: /^Saved \d/ })).toBeVisible();
  await page.reload();
  await expect(page.locator('#med-alt-en')).toHaveValue('A grey test square.');
  await expect(page.locator('#med-alt-vi')).toHaveValue('Một ô vuông xám để kiểm thử.');
  const m = await media(page, photoId);
  expect([m.altEn, m.altVi]).toEqual(['A grey test square.', 'Một ô vuông xám để kiểm thử.']);
  // The preview's alt is the saved text in the workspace language.
  await expect(page.locator('.med-preview img')).toHaveAttribute('alt', 'A grey test square.');
});

test('published image: served bytes are clean, with the R8 headers; misses look the same', async ({
  browser,
  playwright,
}) => {
  const page = await signedIn(browser);
  const api = await ownerApi(page);
  const before = await media(page, photoId);
  expect(before.publicUrl).toBeNull();
  const pub = await api.send('POST', `/owner/media/${photoId}/publish`, {
    version: before.version,
    visibility: 'public',
  });
  expect(pub.status()).toBe(200);
  // Published but used by nothing public: no public address (T046 N2).
  expect((await media(page, photoId)).publicUrl).toBeNull();
  await showOnProject(page, photoId);
  const m = await media(page, photoId);
  expect(m.publicUrl).toMatch(new RegExp(`^/media/${photoId}/[0-9a-f]{8}/original\\.jpg$`));

  // A visitor: no cookie at all.
  const visitor = await playwright.request.newContext({ baseURL: new URL(page.url()).origin });
  const hit = await visitor.get(m.publicUrl!);
  expect(hit.status()).toBe(200);
  const h = hit.headers();
  expectSecurityHeaders(h);
  expect(h['cross-origin-resource-policy']).toBe('same-origin');
  expect(h['content-disposition']).toBe('inline');
  expect(h['content-type']).toBe('image/jpeg');
  expect(h['cache-control']).toBe('public, max-age=31536000, immutable');
  expectNoMarkers(await hit.body(), 'accepted/exif-gps.jpg', 'the served original');
  for (const w of m.variants) {
    const v = await visitor.get(m.publicUrl!.replace(/original\.jpg$/, `${w}.webp`));
    expect(v.status()).toBe(200);
    expect(v.headers()['content-type']).toBe('image/webp');
    expectSecurityHeaders(v.headers());
    expectNoMarkers(await v.body(), 'accepted/exif-gps.jpg', `the served ${w} px variant`);
  }
  // A wrong hash, an unknown id and a non-public asset (the PDF, still a draft) are all a plain
  // 404 with the same security headers: nothing tells them apart (FR-019, F4).
  const sha = m.publicUrl!.split('/')[3]!;
  const misses = [
    m.publicUrl!.replace(sha, sha === '00000000' ? '11111111' : '00000000'),
    m.publicUrl!.replace(photoId, '00000000-0000-4000-8000-000000000000'),
    `/files/${pdfId}/${sha}/x.pdf`,
    `/files/${pdfId}/${sha}/view/x.pdf`,
  ];
  for (const path of misses) {
    const r = await visitor.get(path);
    expect(r.status(), path).toBe(404);
    expectSecurityHeaders(r.headers());
    expect(r.headers()['cache-control']).toBe('no-store');
  }
  await visitor.dispose();
});

test('published PDF: /files downloads, /files/…/view opens inline; both clean', async ({
  browser,
  playwright,
}) => {
  const page = await signedIn(browser);
  const api = await ownerApi(page);
  const before = await media(page, pdfId);
  expect(
    (
      await api.send('POST', `/owner/media/${pdfId}/publish`, {
        version: before.version,
        visibility: 'public',
      })
    ).status(),
  ).toBe(200);
  expect((await media(page, pdfId)).publicUrl).toBeNull();
  await showOnResume(page, pdfId);
  const m = await media(page, pdfId);
  expect(m.publicUrl).toMatch(new RegExp(`^/files/${pdfId}/[0-9a-f]{8}/[^/]+\\.pdf$`));
  const visitor = await playwright.request.newContext({ baseURL: new URL(page.url()).origin });

  const download = await visitor.get(m.publicUrl!);
  expect(download.status()).toBe(200);
  const d = download.headers();
  expectSecurityHeaders(d);
  expect(d['content-type']).toBe('application/pdf');
  expect(d['content-disposition']).toMatch(/^attachment; filename="[^"]+\.pdf"/);
  expect(d['x-robots-tag']).toBe('noindex');
  expectNoMarkers(await download.body(), 'accepted/metadata.pdf', 'the served PDF');

  // The inline view (résumé "View", 003 parity): no sandbox, which breaks Chromium's PDF
  // viewer, but nothing may frame it.
  // Served only as a published résumé's file (T046 N2), so the view names it after the résumé,
  // as 003 did and T039 asserts: inline, with the résumé's file name.
  const resumeName = `e2e-${run}.pdf`;
  const resumeInline = `inline; filename="${resumeName}"; filename*=UTF-8''${resumeName}`;
  const viewPath = m.publicUrl!.replace(/\/([^/]+\.pdf)$/, '/view/$1');
  const view = await visitor.get(viewPath);
  expect(view.status()).toBe(200);
  const v = view.headers();
  expectSecurityHeaders(v, VIEW_CSP);
  expect(v['content-type']).toBe('application/pdf');
  expect(v['content-disposition']).toBe(resumeInline);
  expect(v['x-robots-tag']).toBe('noindex');
  expect(Buffer.compare(await view.body(), await download.body())).toBe(0);
  // And a browser opens it in place rather than downloading it.
  const tab = await page.context().newPage();
  const res = await tab.goto(viewPath);
  expect(res?.status()).toBe(200);
  expect(res?.headers()['content-disposition']).toBe(resumeInline);
  await tab.close();
  await visitor.dispose();
});

test('replace keeps the id, the alt text and the usages; the old URL stops working', async ({
  browser,
  playwright,
}) => {
  const page = await signedIn(browser);
  const before = await media(page, photoId);
  await page.goto(`/workspace/media/${photoId}`);
  await page
    .getByLabel(/^Drop a JPEG, PNG or WebP image here/)
    .setInputFiles(named('accepted/text-chunk.png', 'image/png'));
  // The page refreshes with the new file's facts (64 × 48 PNG).
  await expect(page.getByText('64 × 48')).toBeVisible();
  const after = await media(page, photoId);
  expect(after.id).toBe(photoId);
  expect([after.width, after.height]).toEqual([64, 48]);
  expect([after.altEn, after.altVi]).toEqual([before.altEn, before.altVi]);
  expect(after.publicUrl).not.toBe(before.publicUrl);
  const visitor = await playwright.request.newContext({ baseURL: new URL(page.url()).origin });
  expect((await visitor.get(before.publicUrl!)).status()).toBe(404);
  const fresh = await visitor.get(after.publicUrl!);
  expect(fresh.status()).toBe(200);
  expectNoMarkers(await fresh.body(), 'accepted/text-chunk.png', 'the replaced file');
  expect((await fresh.body()).includes('NNK-FIXTURE-PNG-AUTHOR')).toBe(false);
  await visitor.dispose();
  // The picker test below expects the profile as the photo's only use.
  await removeShowcase(page);
});

test('picker: the no-JavaScript link returns the chosen id to the editor', async ({ browser }) => {
  const page = await signedIn(browser);
  const ret = '/workspace/portfolio/profile';
  await page.goto(`/workspace/media?pick=portraitId&return=${encodeURIComponent(ret)}`);
  await expect(
    page.getByText('Choose an image. Select one to go back to what you were editing.'),
  ).toBeVisible();
  const tile = page.getByRole('link', { name: `Use e2e-${run}-exif-gps.jpg` });
  await expect(tile).toHaveAttribute('href', `${ret}?picked=portraitId&mediaId=${photoId}`);
  // An address outside the workspace is never used as the way back.
  await page.goto(
    `/workspace/media?pick=portraitId&return=${encodeURIComponent('https://example.com/x')}`,
  );
  await expect(page.getByText('Choose an image.', { exact: false })).toHaveCount(0);
});

test('picker dialog: choose the image for the portrait, then deleting it is refused', async ({
  browser,
}) => {
  const page = await signedIn(browser);
  await page.goto('/workspace/portfolio/profile');
  const portrait = page.getByRole('group', { name: 'Portrait' });
  // The shared profile may already have a portrait (an earlier run): Choose or Change.
  await portrait.getByRole('link', { name: /^(Choose|Change) image$/ }).click();
  const dialog = page.getByRole('dialog', { name: 'Choose an image' });
  await expect(dialog).toBeVisible();
  await dialog.getByLabel('Filter by name').fill(`e2e-${run}`);
  await dialog.getByRole('button', { name: `Use e2e-${run}-exif-gps.jpg` }).click();
  await expect(dialog).toBeHidden();
  await expect(portrait.getByText(`Selected image: e2e-${run}-exif-gps.jpg`)).toBeVisible();
  await expect(portrait.getByText('Alt text set')).toBeVisible();
  await page.getByRole('button', { name: 'Save', exact: true }).click();
  // The profile saves in place: the action bar status reads "Saved <time>".
  await expect(page.getByRole('status').filter({ hasText: /^Saved \d/ })).toBeVisible();
  await page.reload();
  await expect(portrait.getByText(`Selected image: e2e-${run}-exif-gps.jpg`)).toBeVisible();

  // The media page lists the usage and refuses the delete, naming what uses it.
  await page.goto(`/workspace/media/${photoId}`);
  await expect(page.getByRole('region', { name: 'Used by' }).getByRole('listitem')).toHaveCount(1);
  await page.getByRole('link', { name: 'Delete file…' }).click();
  await expect(page.getByText('Can’t delete: used by 1 item')).toBeVisible();
  await expect(page.getByText('Remove it from these items first, then delete it.')).toBeVisible();
  // The API refuses as well. This photo was published earlier in the spec, and the state check
  // comes first: a published item is never deleted (contracts/cms-api.md, invalid-transition).
  const api = await ownerApi(page);
  const published = await api.send('DELETE', `/owner/media/${photoId}`);
  expect(published.status()).toBe(409);
  const p = (await published.json()) as { code?: string; state?: string };
  expect([p.code, p.state]).toEqual(['invalid_transition', 'published']);
  // As a draft it is still refused, now because the profile uses it (409 in-use, naming it).
  const unpublished = await api.send('POST', `/owner/media/${photoId}/unpublish`, {
    version: (await media(page, photoId)).version,
  });
  expect(unpublished.status(), await unpublished.text()).toBe(200);
  const r = await api.send('DELETE', `/owner/media/${photoId}`);
  expect(r.status()).toBe(409);
  const body = (await r.json()) as { code?: string; usedBy?: { kind: string }[] };
  expect([body.code, body.usedBy?.map((u) => u.kind)]).toEqual(['in_use', ['profile']]);
  expect((await media(page, photoId)).id).toBe(photoId);
});

// T042: the visual references draw the dialog with `overflow: clip` (screenshot-only CSS), so they
// never show it scrolling. This pins that a dialog taller than a small screen scrolls for the user
// (the wheel, not a programmatic scroll), and that the last image can be reached and chosen.
test('picker dialog scrolls at 320: the last image can be reached and chosen', async ({
  browser,
}) => {
  const page = await signedIn(browser);
  await page.setViewportSize({ width: 320, height: 568 });
  await page.goto('/workspace/portfolio/profile');
  const portrait = page.getByRole('group', { name: 'Portrait' });
  await portrait.getByRole('link', { name: /^(Choose|Change) image$/ }).click();
  const dialog = page.getByRole('dialog', { name: 'Choose an image' });
  await expect(dialog).toBeVisible();
  const metrics = () =>
    dialog.evaluate((d) => ({ scrollTop: d.scrollTop, overflow: d.scrollHeight - d.clientHeight }));
  const before = await metrics();
  expect(before.overflow, 'the dialog is taller than the screen').toBeGreaterThan(0);
  expect(before.scrollTop).toBe(0);
  // The dialog's last control sits below the fold until the user scrolls to the end.
  const end = dialog.locator('.adm-dialog-actions button');
  await expect(end).not.toBeInViewport({ ratio: 1 });
  await dialog.hover();
  await page.mouse.wheel(0, before.overflow + 200);
  await expect.poll(async () => (await metrics()).scrollTop).toBe(before.overflow);
  await expect(end).toBeInViewport({ ratio: 1 });
  const last = dialog.locator('.adm-tile').last();
  const name = (await last.locator('.adm-tile-name').getAttribute('title'))!;
  await last.click();
  await expect(dialog).toBeHidden();
  await expect(portrait.getByText(`Selected image: ${name}`)).toBeVisible();
});

test('an unused draft can be deleted after confirming', async ({ browser }) => {
  const page = await signedIn(browser);
  await page.goto('/workspace/media');
  const zone = await dropZone(page);
  await zone.rights.fill(RIGHTS);
  await zone.input.setInputFiles(named('accepted/pixel.webp', 'image/webp'));
  const row = zone.rows.filter({ hasText: `e2e-${run}-pixel.webp` });
  const href = await row.getByRole('link', { name: 'Add alt text' }).getAttribute('href');
  const id = href!.match(/\/workspace\/media\/([0-9a-f-]{36})#alt$/)![1]!;
  await page.goto(`/workspace/media/${id}`);
  await expect(page.getByText('Not used anywhere. You can delete it.')).toBeVisible();
  // InlineConfirm: the <summary> opens a confirm group, whose button deletes.
  await page.locator('summary', { hasText: 'Delete file' }).click();
  const confirm = page.getByRole('group', {
    name: 'Delete this file permanently? This can’t be undone.',
  });
  await expect(confirm).toBeVisible();
  await confirm.getByRole('button', { name: 'Delete file' }).click();
  await expect(page).toHaveURL(/\/workspace\/media\?m=deleted$/);
  await expect(page.getByText('File deleted.')).toBeVisible();
  expect((await (await ownerApi(page)).get(`/owner/media/${id}`)).status()).toBe(404);
});
