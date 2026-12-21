import assert from 'node:assert/strict';
import { test } from 'node:test';

import { fixtures } from '../../../content/fixtures/index.ts';
import { emptySet } from '../../../content/model.ts';
import { canonicalOrigin, indexable, pageMeta, personLd, sitemapEntries, workLd } from './index.ts';

const origin = 'https://example.test';

test('production is indexable only with a valid SITE_URL; elsewhere the request origin is used', () => {
  assert.equal(indexable('production', 'https://example.test'), true);
  assert.equal(indexable('production', undefined), false);
  assert.equal(indexable('production', 'http://example.test'), false);
  assert.equal(indexable('development', 'https://example.test'), false);
  assert.equal(
    canonicalOrigin('production', 'https://example.test/', 'http://localhost:8080'),
    origin,
  );
  assert.equal(
    canonicalOrigin('test', 'https://example.test', 'http://localhost:8080'),
    'http://localhost:8080',
  );
});

test('page metadata: canonical, alternates with x-default /en, Open Graph locale and robots', () => {
  const m = pageMeta({
    origin,
    locale: 'vi',
    path: '/about',
    title: 'Giới thiệu',
    description: 'Mô tả',
    siteName: 'Alex Example',
    index: false,
  });
  assert.equal(m.alternates?.canonical, `${origin}/vi/about`);
  assert.deepEqual(m.alternates?.languages, {
    en: `${origin}/en/about`,
    vi: `${origin}/vi/about`,
    'x-default': `${origin}/en/about`,
  });
  assert.equal(m.description, 'Mô tả');
  assert.deepEqual(
    {
      locale: (m.openGraph as { locale?: string }).locale,
      url: (m.openGraph as { url?: string }).url,
    },
    { locale: 'vi_VN', url: `${origin}/vi/about` },
  );
  assert.deepEqual(m.robots, { index: false, follow: false });
  const home = pageMeta({
    origin,
    locale: 'en',
    path: '',
    description: 'd',
    siteName: 'n',
    index: true,
  });
  assert.equal(home.alternates?.canonical, `${origin}/en`);
  assert.equal(home.robots, undefined);
  const only = pageMeta({
    origin,
    locale: 'en',
    path: '/x',
    description: 'd',
    siteName: 'n',
    index: true,
    locales: ['en'],
  });
  assert.deepEqual(Object.keys(only.alternates?.languages ?? {}), ['en', 'x-default']);
});

test('JSON-LD uses verified fields only', () => {
  const person = personLd(fixtures!, 'en', origin)!;
  assert.equal(person['@type'], 'ProfilePage');
  const entity = person.mainEntity as Record<string, unknown>;
  assert.equal(entity['@type'], 'Person');
  assert.equal(entity.name, 'Alex Example');
  assert.equal(entity.jobTitle, 'Fictional software engineer');
  assert.deepEqual(entity.sameAs, ['https://example.com/alex-example']);
  assert.equal('email' in entity, false);
  const set = structuredClone(fixtures!);
  set.social[0]!.link.verified = false;
  assert.equal('sameAs' in (personLd(set, 'en', origin)!.mainEntity as object), false);
  assert.equal(personLd(emptySet(), 'en', origin), undefined);
  const work = workLd(fixtures!.projects[0]!, 'vi', origin, 'Alex Example');
  assert.equal(work['@type'], 'CreativeWork');
  assert.equal(work.name, 'Nền tảng mẫu');
  assert.equal(work.url, `${origin}/vi/projects/sample-platform`);
  assert.equal(work.inLanguage, 'vi');
});

test('sitemap lists every available public route in both languages, nothing else', () => {
  const entries = sitemapEntries(fixtures!, origin);
  const urls = entries.map((e) => e.url);
  assert.ok(urls.includes(`${origin}/en`));
  assert.ok(urls.includes(`${origin}/vi/projects/sample-platform`));
  assert.ok(urls.includes(`${origin}/en/contact`));
  assert.ok(
    !urls.some((u) => /\/(dev|status|api|media)|sample-long-vietnamese-title|resume\/file/.test(u)),
  );
  assert.equal(urls.length, new Set(urls).size);
  // 6 routes and 2 case studies, in 2 languages.
  assert.equal(entries.length, 16);
  const home = entries.find((e) => e.url === `${origin}/en`)!;
  assert.deepEqual(home.alternates?.languages, { en: `${origin}/en`, vi: `${origin}/vi` });
  assert.match(String(home.lastModified), /^\d{4}-\d{2}-\d{2}$/);
  assert.deepEqual(sitemapEntries(emptySet(), origin), []);
});

test('a share image becomes the Open Graph image and a large Twitter card', () => {
  const image = { url: `${origin}/media/assets/share.png`, width: 1200, height: 630, alt: 'Alt' };
  const m = pageMeta({
    origin,
    locale: 'en',
    path: '',
    description: 'd',
    siteName: 'n',
    index: true,
    image,
  });
  assert.deepEqual((m.openGraph as { images?: unknown }).images, [image]);
  assert.equal((m.twitter as { card?: string }).card, 'summary_large_image');
  const none = pageMeta({
    origin,
    locale: 'en',
    path: '',
    description: 'd',
    siteName: 'n',
    index: true,
  });
  assert.equal((none.openGraph as { images?: unknown }).images, undefined);
  assert.equal((none.twitter as { card?: string }).card, 'summary');
});
