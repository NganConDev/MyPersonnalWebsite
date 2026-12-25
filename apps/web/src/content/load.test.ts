import assert from 'node:assert/strict';
import { test } from 'node:test';

import { fixtures } from './fixtures/index.ts';
import { byRecency, featuredFirst, localize, mediaFiles, select, shown } from './load.ts';
import { emptySet, type ContentSet } from './model.ts';

const verified = { status: 'verified', approvedOn: '2026-12-20' } as const;
function published(): ContentSet {
  const set = emptySet();
  set.profile = { ...fixtures.profile!, ...verified, fixture: undefined };
  set.education = [
    { ...fixtures.education[0]!, ...verified, fixture: undefined },
    { ...fixtures.education[0]!, status: 'draft' },
  ];
  return set;
}

test('production loads verified published content only, never fixtures or drafts', () => {
  const { set, sample } = select('production', {
    published: published(),
    fixtures,
    local: fixtures,
  });
  assert.equal(sample, false);
  assert.equal(set.education.length, 1);
  assert.equal(set.projects.length, 0);
  assert.equal(set.contact, undefined);
  const leaked = select('production', { published: fixtures, fixtures: null });
  assert.equal(leaked.set.profile, undefined, 'fixture-marked items are dropped even if published');
  assert.equal(leaked.set.projects.length, 0);
});

test('production drops unverified media and links inside published items', () => {
  const set = published();
  set.projects = [
    {
      ...fixtures.projects[0]!,
      ...verified,
      fixture: undefined,
      links: [{ ...fixtures.projects[0]!.links[0]!, verified: false }],
      caseStudy: {
        ...fixtures.projects[0]!.caseStudy,
        architecture: { text: [], diagrams: [] },
        screenshots: [{ ...fixtures.projects[0]!.caseStudy!.screenshots![0]!, status: 'draft' }],
      },
    },
  ];
  const project = select('production', { published: set, fixtures: null }).set.projects[0]!;
  assert.equal(project.links.length, 0);
  assert.equal(project.caseStudy!.screenshots!.length, 0);
});

test('test mode loads fixtures; development layers published, local drafts, then fixtures', () => {
  assert.equal(select('test', { published: published(), fixtures }).set.projects.length, 10);
  const local = { projects: [{ ...fixtures.projects[2]!, status: 'draft' as const }] };
  const dev = select('development', { published: published(), local, fixtures });
  assert.equal(dev.set.profile!.status, 'verified');
  assert.equal(dev.set.education.length, 2, 'development shows published drafts');
  assert.deepEqual(
    dev.set.projects.map((p) => p.slug),
    ['sample-long-vietnamese-title'],
  );
  assert.equal(dev.set.contact?.address, 'alex@example.com');
  assert.equal(dev.sample, true);
  assert.equal(select('development', { published: published(), fixtures: null }).sample, false);
});

test('localize falls back to English and marks the language; omitted locales hide items', () => {
  assert.deepEqual(localize({ en: 'Hi', vi: 'Chào' }, 'vi'), { text: 'Chào', lang: 'vi' });
  assert.deepEqual(localize({ en: 'Hi' }, 'vi'), { text: 'Hi', lang: 'en' });
  assert.equal(shown({ ...verified, omit: ['vi'] }, 'vi'), false);
  assert.equal(shown({ ...verified }, 'vi'), true);
});

test('projects order featured first, then by start date; roles by start date', () => {
  const order = featuredFirst(fixtures.projects).map((p) => p.slug);
  assert.deepEqual(order.slice(0, 3), [
    'sample-platform',
    'sample-reporting-tool',
    'sample-long-vietnamese-title',
  ]);
  assert.equal(order[3]!, 'sample-minor-7');
  assert.deepEqual(
    byRecency([{ period: { start: '2020-01' } }, { period: { start: '2024-05' } }]).map(
      (e) => e.period.start,
    ),
    ['2024-05', '2020-01'],
  );
});

test('media files are exactly the images the loaded content shows, never documents', () => {
  const files = mediaFiles(fixtures!);
  assert.deepEqual([...files].sort(), [
    'fixtures/assets/architecture.png',
    'fixtures/assets/screenshot-dashboard.png',
    'fixtures/assets/screenshot-report.png',
  ]);
  assert.equal(mediaFiles(emptySet()).size, 0);
});
