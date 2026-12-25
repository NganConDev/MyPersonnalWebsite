import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  bodyOf,
  caseStudyOf,
  paras,
  projectWithFeatured,
  rowCount,
  titleOf,
  valuesFromForm,
  valuesOf,
} from './forms.ts';
import type { Project } from './wire.ts';

const project: Project = {
  id: 'p1',
  slug: 'alpha',
  titleEn: 'Alpha',
  titleVi: 'Alpha vi',
  summaryEn: 'S',
  summaryVi: null,
  startMonth: '2024-03',
  endMonth: null,
  featured: 2,
  position: 0,
  state: 'draft',
  visibility: 'private',
  version: 4,
  attention: [],
  omittedLocales: ['vi'],
  links: [
    {
      id: 'l1',
      url: 'https://x.example',
      labelEn: 'Site',
      verified: true,
      checkedOn: '2024-05-01',
    },
  ],
  skillIds: ['s1', 's2'],
  caseStudy: {
    overview: { team: { en: 'Solo' } },
    context: [{ en: 'One' }, { en: 'Two', vi: 'Hai' }],
    architecture: { text: [{ en: 'Arch' }], diagrams: ['d1'] },
    challenges: [{ challenge: { en: 'C' }, solution: { en: 'S' } }],
    screenshots: ['i1', 'i2'],
    results: [
      { text: { en: 'Faster' }, evidenceUrl: 'https://e.example', evidenceNote: 'Audit 2026' },
    ],
  },
};

test('a project round-trips through the form unchanged', () => {
  const v = valuesOf('projects', project);
  const r = bodyOf('projects', v, 4);
  assert.ok(r.ok);
  assert.equal(r.body.version, 4);
  assert.equal(r.body.slug, 'alpha');
  assert.deepEqual(r.body.omittedLocales, ['vi']);
  assert.equal(r.body.featured, 2);
  assert.deepEqual(r.body.skillIds, ['s1', 's2']);
  assert.deepEqual(r.body.links, [
    {
      url: 'https://x.example',
      labelEn: 'Site',
      labelVi: null,
      verified: true,
      checkedOn: '2024-05-01',
    },
  ]);
  const cs = r.body.caseStudy as ReturnType<typeof caseStudyOf>;
  assert.deepEqual(cs?.screenshots, ['i1', 'i2']);
  assert.deepEqual(cs?.architecture?.diagrams, ['d1']);
  assert.equal(cs?.results?.[0]?.evidenceUrl, 'https://e.example');
  assert.equal(cs?.results?.[0]?.evidenceNote, 'Audit 2026');
  assert.deepEqual(cs?.overview, { team: { en: 'Solo' } });
});

test('blank optional text becomes null and the body is camelCase', () => {
  const r = bodyOf('projects', { slug: ' a ', startMonth: '2024-01', titleEn: '  ' }, 1);
  assert.ok(r.ok);
  assert.equal(r.body.titleEn, null);
  assert.equal(r.body.slug, 'a');
  assert.equal(r.body.caseStudy, null);
  assert.ok(!('title_en' in r.body));
});

test('a missing or malformed month is refused before the API', () => {
  const missing = bodyOf('education', {}, 0);
  assert.ok(!missing.ok);
  assert.deepEqual(missing.errors, [{ id: 'startMonth', code: 'required' }]);
  const bad = bodyOf('experience', { startMonth: '2024-13' }, 0);
  assert.ok(!bad.ok);
  assert.equal(bad.errors[0]?.code, 'month');
});

test('blank rows are dropped and a removed row disappears', () => {
  const v = {
    slug: 'a',
    startMonth: '2024-01',
    'link.0.url': 'https://a.example',
    'link.1.url': 'https://b.example',
    'link.1.remove': '1',
    'link.2.url': '',
    'res.0.en': 'x',
    'res.1.en': '',
  };
  const r = bodyOf('projects', v, 0);
  assert.ok(r.ok);
  assert.equal((r.body.links as unknown[]).length, 1);
  assert.equal((r.body.caseStudy as { results: unknown[] }).results.length, 1);
});

test('rowCount shows existing rows plus one blank row, capped', () => {
  assert.equal(rowCount({}, 'link'), 1);
  assert.equal(rowCount({ 'link.0.url': 'x' }, 'link'), 2);
  assert.equal(rowCount({ 'link.0.url': '', 'link.1.url': 'x' }, 'link'), 3);
  assert.equal(rowCount({ 'link.30.url': 'x' }, 'link'), 20);
});

test('experience contributions are one per line, profile bio one per paragraph', () => {
  const e = bodyOf(
    'experience',
    { startMonth: '2024-01', contributionsEn: 'a\n\n b \n', remote: '1' },
    0,
  );
  assert.ok(e.ok);
  assert.deepEqual(e.body.contributionsEn, ['a', 'b']);
  assert.equal(e.body.remote, true);
  const p = bodyOf('profile', { bioLongEn: 'One\nstill one\n\nTwo' }, 0);
  assert.ok(p.ok);
  assert.deepEqual(p.body.bioLongEn, ['One\nstill one', 'Two']);
  assert.deepEqual(paras('  '), []);
});

test('both languages can be flagged omitted and are sent as omittedLocales', () => {
  const r = bodyOf('contact', { omitEn: '1', omitVi: '1', address: 'me@example.com' }, 3);
  assert.ok(r.ok);
  assert.deepEqual(r.body.omittedLocales, ['en', 'vi']);
  assert.equal(r.body.version, 3);
});

test('a singleton not yet saved posts version 0 and an empty form', () => {
  const v = valuesOf('profile', null);
  assert.equal(v.nameEn, '');
  const r = bodyOf('profile', v, 0);
  assert.ok(r.ok);
  assert.equal(r.body.version, 0);
  assert.equal(r.body.portraitId, null);
});

test('skills keep their ids so renames do not drop usages', () => {
  const r = bodyOf(
    'skills',
    { 'sk.0.id': 'k1', 'sk.0.name': ' Rust ', 'sk.1.name': 'Go', 'sk.2.name': '' },
    2,
  );
  assert.ok(r.ok);
  assert.deepEqual(r.body.skills, [{ id: 'k1', name: 'Rust' }, { name: 'Go' }]);
});

test('valuesFromForm drops control fields and joins checkbox groups', () => {
  const fd = new FormData();
  fd.append('csrf', 'x');
  fd.append('version', '3');
  fd.append('titleEn', 'T');
  fd.append('skillId', 'a');
  fd.append('skillId', 'b');
  const v = valuesFromForm(fd.entries());
  assert.deepEqual(v, { titleEn: 'T', skillIds: 'a,b' });
});

test('only featured changes when a project moves between slots', () => {
  const body = projectWithFeatured(project, 3);
  assert.equal(body?.featured, 3);
  assert.equal(body?.slug, 'alpha');
  assert.equal(body?.version, 4);
  assert.equal(projectWithFeatured(project, null)?.featured, null);
});

test('titles fall back to the other language and to the slug', () => {
  assert.equal(titleOf('projects', { ...project, titleVi: '' }, 'vi'), 'Alpha');
  assert.equal(titleOf('projects', { ...project, titleEn: '', titleVi: '' }, 'en'), 'alpha');
});
