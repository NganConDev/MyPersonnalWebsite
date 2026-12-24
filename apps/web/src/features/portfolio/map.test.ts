import assert from 'node:assert/strict';
import { test } from 'node:test';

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

const summary = {
  slug: 'alpha',
  title: 'Alpha',
  summary: 'An example',
  role: 'Lead',
  startMonth: '2024-01',
  endMonth: null,
  featured: 1,
  skills: ['Rust'],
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
      skills: ['Rust'],
      projects: ['alpha'],
    },
  ],
  education: [],
  skills: [{ id: 'g', area: 'Languages', skills: [{ id: 'rust', name: 'Rust' }] }],
  featured: [summary],
  projects: [summary],
  resumes: [
    { locale: 'vi', filename: 'cv.pdf', updatedOn: '2026-01-02', url: '/files/r1/ab12cd34/cv.pdf' },
    { locale: 'fr', filename: 'x.pdf', updatedOn: '2026-01-02', url: '/files/r2/ab12cd34/x.pdf' },
  ],
  ...over,
});

const detail = (over: Partial<PublicProject> = {}): PublicProject => ({
  ...summary,
  links: [{ url: 'https://example.test/alpha', label: 'Repo' }],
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
  // A résumé in a language the site does not have is not offered.
  assert.deepEqual(
    set.resumes.map((r) => [r.locale, r.file]),
    [['vi', '/files/r1/ab12cd34/cv.pdf']],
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
  const pages = available(set, 'vi');
  assert.deepEqual(pages, {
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
  });
  assert.equal(bare.caseStudy, undefined);
  assert.deepEqual(bare.summary, {});
  assert.equal('featured' in bare, false);
});

test('a project uses its record: links, case study, skill ids, no image without alt claims', () => {
  const set = toContentSet(portfolio(), new Map([['alpha', detail()]]));
  const p = set.projects[0]!;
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

test('a summary alone shows no links or case study', () => {
  const p = toContentSet(portfolio()).projects[0]!;
  assert.deepEqual(p.links, []);
  assert.equal(p.caseStudy, undefined);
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
