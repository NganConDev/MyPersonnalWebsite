// T036 (R10): the export never carries fixtures and keeps unapproved items marked as such.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { buildExport, buildFixturesExport } from './export.ts';
import { fixtures } from './fixtures/index.ts';
import { emptySet, type ContentSet } from './model.ts';

const verified = { status: 'verified', approvedOn: '2026-12-20' } as const;
const noFixture = { fixture: undefined };

function owner(): ContentSet {
  const set = emptySet();
  set.education = [{ ...fixtures.education[0]!, ...verified, ...noFixture }];
  set.projects = [
    {
      ...fixtures.projects[0]!,
      ...verified,
      ...noFixture,
      slug: 'alpha',
      caseStudy: {
        screenshots: [
          {
            ...fixtures.projects[0]!.caseStudy!.screenshots![0]!,
            ...verified,
            ...noFixture,
            file: 'local/a.png',
          },
        ],
      },
    },
  ];
  return set;
}

test('fixtures are never exported, even when passed in as published or local content', () => {
  const out = buildExport(fixtures, fixtures, 't');
  for (const entries of Object.values(out.types)) assert.equal(entries.length, 0);
  assert.equal(out.assets.length, 0);
  const mixed = buildExport(owner(), { projects: [fixtures.projects[0]!] }, 't');
  assert.deepEqual(
    mixed.types.projects.map((p) => p.importKey),
    ['projects:alpha'],
  );
});

test('an unapproved item is exported with approved=false, an approved one with true', () => {
  const local: Partial<ContentSet> = {
    projects: [{ ...owner().projects[0]!, slug: 'beta', status: 'draft', approvedOn: undefined }],
    experience: [{ ...fixtures.experience[0]!, status: 'draft', fixture: undefined }],
  };
  const out = buildExport(owner(), local, 't');
  const byKey = Object.fromEntries(out.types.projects.map((p) => [p.importKey, p]));
  assert.equal(byKey['projects:alpha']!.approved, true);
  assert.equal(byKey['projects:alpha']!.source, 'published');
  assert.equal(byKey['projects:beta']!.approved, false);
  assert.equal(byKey['projects:beta']!.source, 'local');
  assert.equal(out.types.experience[0]!.approved, false);
  assert.equal(out.types.education[0]!.approved, true);
});

test('published wins over a local draft with the same key; keys are stable', () => {
  const out = buildExport(
    owner(),
    { projects: [{ ...owner().projects[0]!, status: 'draft' }] },
    't',
  );
  assert.equal(out.types.projects.length, 1);
  assert.equal(out.types.projects[0]!.source, 'published');
  assert.deepEqual(buildExport(owner(), undefined, 't'), buildExport(owner(), undefined, 't'));
});

test('assets list paths relative to their root with who uses them', () => {
  const out = buildExport(owner(), undefined, 't');
  assert.deepEqual(out.assets, [
    {
      root: 'local',
      file: 'a.png',
      format: 'png',
      kind: out.assets[0]!.kind,
      approved: true,
      usedBy: ['projects:alpha'],
    },
  ]);
});

test('the fixtures export holds only fixtures, with their assets, approved as the test stack shows them', () => {
  const out = buildFixturesExport(fixtures, 't');
  const all = Object.values(out.types).flat();
  assert.ok(all.length > 0);
  for (const e of all) {
    assert.equal(e.source, 'fixtures');
    assert.equal((e.item as { fixture?: boolean }).fixture, true);
    assert.equal(e.approved, true);
  }
  assert.ok(out.types.projects.some((p) => p.importKey === 'projects:sample-platform'));
  // The diagram is a raster the API accepts, and it is listed with the other files.
  const files = out.assets.map((a) => a.file);
  assert.ok(files.includes('fixtures/assets/architecture.png'));
  assert.ok(!out.assets.some((a) => a.format === 'svg'));
  // Real content passed in alongside is ignored: only fixtures count.
  const mixed = buildFixturesExport(
    { ...owner(), projects: [...owner().projects, ...fixtures.projects] },
    't',
  );
  assert.ok(!mixed.types.projects.some((p) => p.importKey === 'projects:alpha'));
  assert.equal(mixed.types.education.length, 0);
});

test('the normal export is unchanged by the fixtures mode: still no fixtures', () => {
  const out = buildExport(owner(), { projects: [fixtures.projects[0]!] }, 't');
  assert.deepEqual(
    out.types.projects.map((p) => p.importKey),
    ['projects:alpha'],
  );
  assert.ok(out.assets.every((a) => !a.file.startsWith('fixtures/')));
});
