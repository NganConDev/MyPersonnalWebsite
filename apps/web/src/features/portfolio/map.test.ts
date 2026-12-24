import assert from 'node:assert/strict';
import { test } from 'node:test';

import { resultEvidenceHref } from './result-evidence.ts';
import { available } from './pages.ts';
import {
  hasCaseStudy,
  toContentSet,
  toProject,
  type PublicPortfolio,
  type PublicProject,
} from './map.ts';

const media = {
  id: 'm1',
  url: '/media/m1/abcd1234/original.png',
  width: 1600,
  height: 900,
  alt: 'A chart',
  caption: null,
  variants: [
    { width: 960, url: '/media/m1/abcd1234/960.webp' },
    { width: 320, url: '/media/m1/abcd1234/320.webp' },
  ],
};
const rust = { id: 'rust', name: 'Rust' };

const summary = {
  slug: 'alpha',
  title: 'Alpha',
  summary: 'An example',
  role: 'Lead',
  startMonth: '2024-01',
  endMonth: null,
  featured: 1,
  skills: [rust],
  hasCaseStudy: true,
  links: [{ url: 'https://example.test/alpha', label: 'Repo' }],
  updatedAt: '2026-03-04T10:00:00Z',
};

const portfolio = (over: Partial<PublicPortfolio> = {}): PublicPortfolio => ({
  locale: 'vi',
  profile: {
    name: 'Ten',
    role: 'Ky su',
    positioning: 'p',
    bioShort: 'b',
    bioLong: [],
    nameConfirmed: true,
    updatedAt: '2026-05-01T00:00:00Z',
    portrait: media,
  },
  contact: { address: 'me@example.test', responseTime: null },
  social: [{ id: 's', platform: 'github', label: null, url: 'https://github.com/x' }],
  experience: [
    {
      id: 'e',
      kind: 'full-time',
      organization: 'Org',
      title: 'Dev',
      startMonth: '2022-01',
      endMonth: null,
      remote: true,
      contributions: ['Did it'],
      skills: [rust],
      projects: ['alpha'],
    },
  ],
  education: [],
  skills: [{ id: 'g', area: 'Languages', skills: [rust] }],
  featured: [summary],
  projects: [summary],
  sample: false,
  resumes: [
    {
      locale: 'vi',
      filename: 'cv.pdf',
      updatedOn: '2026-01-02',
      bytes: 2048,
      url: '/files/r1/ab12cd34/cv.pdf',
      viewUrl: '/files/r1/ab12cd34/cv.pdf?inline=1',
    },
    {
      locale: 'fr',
      filename: 'x.pdf',
      updatedOn: '2026-01-02',
      bytes: 1,
      url: '/files/r2/ab12cd34/x.pdf',
      viewUrl: '/files/r2/ab12cd34/x.pdf?inline=1',
    },
  ],
  ...over,
});

const detail = (over: Partial<PublicProject> = {}): PublicProject => ({
  ...summary,
  caseStudy: {
    team: null,
    context: ['Why'],
    architecture: [],
    diagrams: [media],
    challenges: [],
    screenshots: [],
    results: [{ text: 'Faster', evidenceUrl: null }],
  },
  ...over,
});

test('profile, contact, social, resumes and roles map into the page model', () => {
  const set = toContentSet(portfolio());
  assert.equal(set.profile?.name.vi, 'Ten');
  assert.equal(set.profile?.name.en, 'Ten');
  assert.equal(set.profile?.portrait?.url, media.url);
  assert.deepEqual(
    set.profile?.portrait?.variants?.map((x) => x.width),
    [320, 960],
  );
  assert.equal(set.profile?.approvedOn, '2026-05-01');
  assert.equal(set.contact?.address, 'me@example.test');
  assert.equal(set.social[0]?.link.label.vi, 'github');
  assert.equal(set.experience[0]?.remote, true);
  assert.deepEqual(set.experience[0]?.skills, ['rust']);
  assert.deepEqual(set.experience[0]?.period, { start: '2022-01' });
  // View is inline, download is the attachment; the size comes from the API; an unknown language is not offered.
  assert.deepEqual(
    set.resumes.map((r) => [r.locale, r.file, r.downloadUrl, r.bytes]),
    [['vi', '/files/r1/ab12cd34/cv.pdf?inline=1', '/files/r1/ab12cd34/cv.pdf', 2048]],
  );
});

test('real or absent: missing parts stay missing', () => {
  const set = toContentSet(
    portfolio({
      profile: null,
      contact: { address: null },
      resumes: [],
      projects: [],
      experience: [],
      skills: [],
      social: [],
    }),
  );
  assert.equal(set.profile, undefined);
  assert.equal(set.contact, undefined);
  assert.deepEqual(available(set, 'vi'), {
    home: false,
    about: false,
    experience: false,
    projects: false,
    resume: false,
    contact: false,
  });
  const bare = toProject({
    ...summary,
    title: null,
    summary: null,
    role: null,
    featured: null,
    skills: [],
    links: [],
    hasCaseStudy: false,
  });
  assert.equal(bare.caseStudy, undefined);
  assert.deepEqual(bare.summary, {});
  assert.equal('featured' in bare, false);
});

test('a project record maps links, case study and skill ids', () => {
  const p = toProject(detail());
  assert.deepEqual(p.technologies, ['rust']);
  assert.equal(p.links[0]?.verified, true);
  assert.equal(p.caseStudy?.context?.[0]?.vi, 'Why');
  assert.equal(p.caseStudy?.architecture?.diagrams[0]?.alt.vi, 'A chart');
  assert.equal(p.caseStudy?.results?.[0]?.verified, true);
  assert.equal(p.featured, 1);
  const undecorated = toProject(
    detail({ caseStudy: { ...detail().caseStudy, diagrams: [{ ...media, alt: null }] } }),
  );
  assert.equal(undecorated.caseStudy?.architecture?.diagrams[0]?.decorative, true);
});

test('a summary carries its links and whether a case study exists, with no second request', () => {
  const p = toContentSet(portfolio()).projects[0]!;
  assert.equal(p.links[0]?.url, 'https://example.test/alpha');
  assert.deepEqual(p.technologies, ['rust']);
  assert.ok(p.caseStudy);
  const none = toContentSet(portfolio({ projects: [{ ...summary, hasCaseStudy: false }] }))
    .projects[0]!;
  assert.equal(none.caseStudy, undefined);
});

test('an empty case study is not a case study', () => {
  const empty = {
    team: null,
    context: [],
    architecture: [],
    diagrams: [],
    challenges: [],
    screenshots: [],
    results: [],
  };
  assert.equal(hasCaseStudy(empty), false);
  assert.equal(hasCaseStudy({ ...empty, team: 'Two' }), true);
  assert.equal(toProject(detail({ caseStudy: empty })).caseStudy, undefined);
});

test('every case-study section of the detail response maps onto the page model', () => {
  const full = detail({
    caseStudy: {
      team: 'Two engineers',
      context: ['Why', 'Where'],
      architecture: ['Browser to API'],
      diagrams: [media],
      challenges: [{ challenge: 'Hard', solution: 'Solved' }],
      screenshots: [media, { ...media, id: 'm2' }],
      results: [{ text: 'Faster', evidenceUrl: 'https://e.example/r' }],
    },
  });
  const cs = toProject(full).caseStudy!;
  assert.equal(cs.overview?.team?.vi, 'Two engineers');
  assert.equal(cs.context?.length, 2);
  assert.equal(cs.architecture?.text.length, 1);
  assert.equal(cs.architecture?.diagrams.length, 1);
  assert.equal(cs.challenges?.[0]?.solution.vi, 'Solved');
  assert.equal(cs.screenshots?.length, 2);
  assert.equal(cs.results?.[0]?.evidence, 'https://e.example/r');
});

test('a public result links its evidence only when there is an https link; the note never appears', () => {
  assert.equal(resultEvidenceHref('https://e.example/r'), 'https://e.example/r');
  for (const bad of ['', undefined, 'http://e.example', 'javascript:alert(1)', 'a note about it'])
    assert.equal(resultEvidenceHref(bad), undefined);
  // The public result shape has no note field, so the mapping cannot carry one.
  const withNote = { text: 'Faster', evidenceUrl: null, evidenceNote: 'private' } as never;
  const cs = toProject(
    detail({ caseStudy: { ...detail().caseStudy, results: [withNote] } }),
  ).caseStudy!;
  assert.equal(JSON.stringify(cs).includes('private'), false);
  assert.equal(cs.results?.[0]?.evidence, '');
});
