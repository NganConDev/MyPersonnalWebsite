import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { movedTo, publicPath, slugFromLocation, trustCache } from './source.ts';

const here = path.dirname(fileURLToPath(import.meta.url));
const src = path.resolve(here, '../..');

test('every request path is a public read-only endpoint', () => {
  const paths = [publicPath.portfolio('vi'), publicPath.project('en', 'a-b'), publicPath.sitemap()];
  for (const p of paths) assert.match(p, /^\/api\/v1\/public\/(portfolio|projects\/|sitemap)/);
  assert.equal(publicPath.portfolio('vi'), '/api/v1/public/portfolio?locale=vi');
  assert.equal(publicPath.project('en', 'a/../b'), '/api/v1/public/projects/a%2F..%2Fb?locale=en');
});

test('an old slug 308 yields only a well-formed current slug', () => {
  assert.equal(slugFromLocation('/api/v1/public/projects/new-name?locale=en'), 'new-name');
  assert.equal(slugFromLocation('/api/v1/public/projects/New_Name'), undefined);
  assert.equal(slugFromLocation('https://evil.example/x'), undefined);
  assert.equal(slugFromLocation(null), undefined);
});

test('the fetch layer calls only public GET endpoints, with the 30 s cache and no cookies', () => {
  const raw = readFileSync(path.join(here, 'api.ts'), 'utf8');
  assert.match(raw, /import 'server-only'/);
  // Comments may say "no cookie"; only code counts.
  const api = raw.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
  assert.doesNotMatch(
    api,
    /\/owner|\/auth|\/csrf|cookie|credentials|'POST'|'PUT'|'DELETE'|'PATCH'/i,
  );
  assert.equal(api.match(/\bfetch\(/g)?.length, 1);
  assert.match(api, /revalidate: REVALIDATE_SECONDS/);
  // Never during the image build, which has no API: every read waits for a request first,
  // without force-dynamic (which would drop the data cache).
  assert.match(api, /await connection\(\);[\s\S]*fetch\(/);
  // `no-store` appears once, only for lookups of slugs that left the listing (a cached 200 would
  // outlive a rename); never force-dynamic.
  assert.doesNotMatch(api, /force-dynamic/);
  assert.equal(api.match(/no-store/g)?.length, 1);
  assert.match(api, /fresh: !trustCache\(/);
  // Paths come from source.ts only.
  assert.doesNotMatch(api, /['"`]\/api\/v1/);
});

function walk(dir: string, out: string[] = []) {
  for (const name of readdirSync(dir)) {
    const f = path.join(dir, name);
    if (statSync(f).isDirectory()) walk(f, out);
    else if (/\.(ts|tsx)$/.test(name) && !/\.test\.ts$/.test(name)) out.push(f);
  }
  return out;
}

test('public pages never read the file content set or its media', () => {
  const files = [
    ...walk(path.join(src, 'features/portfolio')),
    ...walk(path.join(src, 'app/[locale]/(public)')),
    path.join(src, 'app/sitemap.ts'),
  ];
  for (const f of files) {
    const code = readFileSync(f, 'utf8');
    assert.doesNotMatch(code, /from '@\/content'|content\/(index|published|fixtures)/, f);
    assert.doesNotMatch(code, /\/media\/\$\{|assetPath|readFile/, f);
  }
});

test('the project page renders its body from the full record, never from a list summary', () => {
  const page = readFileSync(
    path.join(src, 'app/[locale]/(public)/projects/[slug]/page.tsx'),
    'utf8',
  );
  assert.match(page, /toProject\(found\)/);
  assert.doesNotMatch(page, /set\.projects\.find/);
});

test('a record answering for another slug is a redirect, even if the 308 was followed', () => {
  assert.equal(movedTo('old-name', 'new-name'), 'new-name');
  assert.equal(movedTo('same', 'same'), undefined);
  assert.equal(movedTo('a', 'Not A Slug'), undefined);
  assert.equal(movedTo('a', undefined), undefined);
});

test('the data cache may answer only for slugs the listing still shows with a case study', () => {
  const listed = [
    { slug: 'a', hasCaseStudy: true },
    { slug: 'b', hasCaseStudy: false },
  ];
  assert.equal(trustCache(listed, 'a'), true);
  assert.equal(trustCache(listed, 'old-name'), false);
  assert.equal(trustCache(listed, 'b'), false);
  assert.equal(trustCache([], 'a'), false);
});
