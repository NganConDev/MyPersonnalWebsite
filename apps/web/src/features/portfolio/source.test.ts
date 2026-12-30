import assert from 'node:assert/strict';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

import { lookupProject, movedTo, publicPath, slugFromLocation, trustCache } from './source.ts';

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
  assert.match(api, /fresh: \(\) => read\(path, \{ manual: true, fresh: true \}\)/);
  assert.match(api, /lookupProject\(/);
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

test('the listing and the cached project read start before either resolves', async () => {
  const log: string[] = [];
  let release!: () => void;
  const gate = new Promise<void>((r) => (release = r));
  const run = lookupProject('a', {
    listing: async () => {
      log.push('listing');
      await gate;
      return [{ slug: 'a', hasCaseStudy: true }];
    },
    cached: async () => {
      log.push('cached');
      await gate;
      return 'cached';
    },
    fresh: async () => 'fresh',
  });
  assert.deepEqual(log, ['listing', 'cached']);
  release();
  assert.equal(await run, 'cached');
});

test('an unlisted slug discards the cached read and uses the uncached one', async () => {
  let freshCalls = 0;
  const out = await lookupProject('old', {
    listing: async () => [{ slug: 'new', hasCaseStudy: true }],
    cached: async () => 'stale 200',
    fresh: async () => {
      freshCalls += 1;
      return '308';
    },
  });
  assert.deepEqual([out, freshCalls], ['308', 1]);
  // The uncached read is never started for a trusted slug.
  let fresh = 0;
  await lookupProject('new', {
    listing: async () => [{ slug: 'new', hasCaseStudy: true }],
    cached: async () => 'ok',
    fresh: async () => {
      fresh += 1;
      return 'fresh';
    },
  });
  assert.equal(fresh, 0);
});

test('a discarded cached read that rejects is not an unhandled rejection', async () => {
  const seen: unknown[] = [];
  const onUnhandled = (e: unknown) => seen.push(e);
  process.on('unhandledRejection', onUnhandled);
  const out = await lookupProject('old', {
    listing: async () => [],
    cached: () => Promise.reject(new Error('api down')),
    fresh: async () => 'fresh',
  });
  await new Promise((r) => setTimeout(r, 20));
  process.off('unhandledRejection', onUnhandled);
  assert.equal(out, 'fresh');
  assert.deepEqual(seen, []);
});

test('the site marker comes from the API flag, not from the environment alone', () => {
  const site = readFileSync(path.join(src, 'features/portfolio/site.ts'), 'utf8');
  assert.match(site, /showSample\(appEnv\(\), api\.sample\)/);
  assert.doesNotMatch(site, /appEnv\(\) === 'test'/);
});
