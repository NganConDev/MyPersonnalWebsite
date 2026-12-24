import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { fixtures } from './fixtures/index.ts';
import type { ContentSet } from './model.ts';
import { trackedFileIssues, validate, type Options } from './validate.ts';

const dir = new URL('./', import.meta.url);
const real = (file: string) => {
  try {
    return new Uint8Array(readFileSync(new URL(file, dir)));
  } catch {
    return undefined;
  }
};

/** Fixtures with the fixture flag removed: a complete, valid content set. */
function valid(): ContentSet {
  return JSON.parse(JSON.stringify(fixtures), (key, value) =>
    key === 'fixture' ? undefined : value,
  );
}
const options = (extra: Partial<Options> = {}): Options => ({
  release: true,
  siteUrl: 'https://portfolio.example',
  today: '2026-12-21',
  readAsset: real,
  ...extra,
});
const rules = (set: ContentSet, extra?: Partial<Options>) =>
  validate(set, options(extra)).filter((i) => i.severity === 'error');
function fails(set: ContentSet, rule: number, pattern: RegExp, extra?: Partial<Options>) {
  const errors = rules(set, extra);
  assert.ok(
    errors.some((e) => e.rule === rule && pattern.test(e.path + ' ' + e.message)),
    `expected rule ${rule} ${pattern}, got ${JSON.stringify(errors)}`,
  );
}
const bytes = (text: string) => new TextEncoder().encode(text);

test('a complete, approved set passes release mode', () => {
  assert.deepEqual(rules(valid()), []);
});

test('rule 1: drafts, fixtures and placeholders are rejected', () => {
  const draft = valid();
  draft.experience[0]!.status = 'draft';
  fails(draft, 1, /experience\[0\].*draft/);
  fails(fixtures, 1, /fixture/);
  const media = valid();
  media.projects[0]!.caseStudy!.screenshots![0]!.approvedOn = undefined;
  fails(media, 1, /screenshots\[0\].*approv/);
  for (const marker of ['TODO', 'TBD', 'Lorem ipsum', '[…]']) {
    const set = valid();
    set.profile!.bioShort.en = 'Bio ' + marker;
    fails(set, 1, /profile\.bioShort\.en.*placeholder/);
  }
});

test('rule 2: a missing locale or required field is rejected unless omitted', () => {
  const set = valid();
  delete set.projects[0]!.summary.vi;
  fails(set, 2, /projects\[0\]\.summary\.vi/);
  set.projects[0]!.omit = ['vi'];
  assert.ok(!rules(set).some((e) => e.path === 'projects[0]!.summary.vi'));
  const contact = valid();
  contact.contact!.address = '';
  fails(contact, 2, /contact\.address/);
  const role = valid();
  role.profile!.role = {};
  fails(role, 2, /profile\.role/);
});

test('rule 3: links must be https, verified and checked within 180 days', () => {
  const http = valid();
  http.projects[0]!.links[0]!.url = 'http://example.com/';
  fails(http, 3, /links\[0\].*https/);
  const unverified = valid();
  unverified.social[0]!.link.verified = false;
  fails(unverified, 3, /social\[0\]\.link.*verified/);
  const stale = valid();
  stale.projects[0]!.links[0]!.checkedOn = '2026-01-01';
  fails(stale, 3, /links\[0\].*180/);
  const missing = valid();
  delete missing.projects[0]!.links[0]!.checkedOn;
  fails(missing, 3, /links\[0\].*checked/);
});

test('rule 4: media needs alt text, rights and matching dimensions', () => {
  const alt = valid();
  delete alt.projects[0]!.caseStudy!.screenshots![0]!.alt.vi;
  fails(alt, 4, /screenshots\[0\]\.alt\.vi/);
  const rights = valid();
  rights.projects[0]!.caseStudy!.screenshots![0]!.rights = '';
  fails(rights, 4, /screenshots\[0\]\.rights/);
  const size = valid();
  size.projects[0]!.caseStudy!.screenshots![0]!.width = 1200;
  fails(size, 4, /screenshots\[0\].*dimensions/);
  const gone = valid();
  gone.projects[0]!.caseStudy!.screenshots![0]!.file = 'assets/missing.png';
  fails(gone, 4, /screenshots\[0\].*missing/);
});

test('rule 4: rasters carrying EXIF, GPS or XMP metadata are rejected', () => {
  const png = real('fixtures/assets/screenshot-dashboard.png')!;
  // Insert an eXIf chunk after IHDR (8-byte signature + 25-byte IHDR chunk).
  const exif = new Uint8Array([0, 0, 0, 4, ...bytes('eXIfMM\0*'), 0, 0, 0, 0]);
  const tainted = new Uint8Array([...png.slice(0, 33), ...exif, ...png.slice(33)]);
  const set = valid();
  const file = set.projects[0]!.caseStudy!.screenshots![0]!.file;
  fails(set, 4, /screenshots\[0\].*metadata/, {
    readAsset: (f) => (f === file ? tainted : real(f)),
  });
});

test('rule 4: unsafe SVG constructs are rejected', () => {
  const svg = (body: string) =>
    bytes(`<svg xmlns="http://www.w3.org/2000/svg" width="960" height="400">${body}</svg>`);
  const cases = [
    '<script>alert(1)</script>',
    '<rect onload="x()"/>',
    '<a href="javascript:x()"/>',
    '<image href="data:image/png;base64,AAAA"/>',
    '<foreignObject/>',
    '<iframe/>',
    '<embed/>',
    '<object/>',
    '<image href="https://tracker.example/x.png"/>',
    '<use xlink:href="other.svg#a"/>',
    '<style>@import url(x.css)</style>',
    '<rect style="fill:url(https://x.example/p)"/>',
  ];
  const set = valid();
  // The fixture diagram is a PNG now (the API refuses SVG); the SVG rules still guard source files.
  const diagram = set.projects[0]!.caseStudy!.architecture!.diagrams[0]!;
  diagram.file = 'fixtures/assets/architecture.svg';
  const file = diagram.file;
  for (const body of cases)
    fails(set, 4, /diagrams\[0\].*unsafe SVG/, {
      readAsset: (f) => (f === file ? svg(body) : real(f)),
    });
  const doctype = bytes('<!DOCTYPE svg [<!ENTITY x "y">]><svg width="960" height="400"/>');
  fails(set, 4, /diagrams\[0\].*unsafe SVG/, {
    readAsset: (f) => (f === file ? doctype : real(f)),
  });
});

test('rule 4: PDFs with active content or an unreviewed metadata report are rejected', () => {
  const set = valid();
  const file = set.resumes[0]!.file;
  for (const name of [
    '/JavaScript',
    '/JS (x)',
    '/OpenAction',
    '/Launch',
    '/EmbeddedFile',
    '/RichMedia',
    '/AcroForm',
    '/XFA',
  ])
    fails(set, 4, /resumes\[0\].*active content/, {
      readAsset: (f) =>
        f === file ? bytes(`%PDF-1.4\n1 0 obj << ${name} >> endobj\n%%EOF`) : real(f),
    });
  const reviewed = valid();
  reviewed.resumes[0]!.metadataReviewed = false;
  fails(reviewed, 4, /resumes\[0\].*metadataReviewed/);
  const info = validate(valid(), {
    ...options(),
    readAsset: (f) =>
      f === file ? bytes('%PDF-1.4\n<< /Author (Someone) /Producer (Tool) >>\n%%EOF') : real(f),
  });
  assert.ok(info.some((i) => i.severity === 'info' && /Author/.test(i.message)));
});

test('rule 5: slugs, featured order, references, periods and counts', () => {
  const dup = valid();
  dup.projects[1]!.slug = dup.projects[0]!.slug;
  fails(dup, 5, /projects\[1\]\.slug.*duplicate/);
  const kebab = valid();
  kebab.projects[0]!.slug = 'Not Kebab';
  fails(kebab, 5, /projects\[0\]\.slug/);
  const featured = valid();
  featured.projects[1]!.featured = 1;
  fails(featured, 5, /projects\[1\]\.featured/);
  featured.projects[1]!.featured = 4;
  fails(featured, 5, /projects\[1\]\.featured/);
  const skill = valid();
  skill.experience[0]!.skills.push('cobol');
  fails(skill, 5, /experience\[0\]\.skills.*cobol/);
  const project = valid();
  project.experience[0]!.projects = ['nope'];
  fails(project, 5, /experience\[0\]\.projects.*nope/);
  const period = valid();
  period.education[0]!.period = { start: '2023-06', end: '2019-09' };
  fails(period, 5, /education\[0\]\.period/);
  const format = valid();
  format.projects[0]!.period = { start: 'June 2020' };
  fails(format, 5, /projects\[0\]\.period/);
  const many = valid();
  many.experience[0]!.contributions = Array(6).fill({ en: 'x', vi: 'x' });
  fails(many, 5, /experience\[0\]\.contributions/);
  const thin = valid();
  thin.projects[1]!.caseStudy = { context: [{ en: 'x', vi: 'x' }] };
  fails(thin, 5, /projects\[1\]\.caseStudy.*two sections/);
  const kind = valid();
  (kind.experience[0] as { type: string }).type = 'volunteer';
  fails(kind, 5, /experience\[0\]\.type/);
});

test('rule 5: results publish only when verified with evidence', () => {
  const set = valid();
  set.projects[0]!.caseStudy!.results![0]!.evidence = '';
  fails(set, 5, /results\[0\].*evidence/);
  (set.projects[0]!.caseStudy!.results![0] as { verified: boolean }).verified = false;
  fails(set, 5, /results\[0\].*verified/);
});

test('rule 6: SITE_URL, the confirmed name (D4) and a contact channel are required', () => {
  fails(valid(), 6, /SITE_URL/, { siteUrl: undefined });
  fails(valid(), 6, /SITE_URL/, { siteUrl: 'http://portfolio.example' });
  const name = valid();
  delete name.profile!.nameConfirmed;
  fails(name, 6, /profile\.name.*D4/);
  const contact = valid();
  delete contact.contact;
  fails(contact, 6, /contact/);
  const profile = valid();
  delete profile.profile;
  fails(profile, 6, /profile/);
  const english = valid();
  english.resumes[0]!.locale = 'vi';
  fails(english, 6, /English résumé/);
});

test('report mode reports the same problems without the release-only rules', () => {
  const issues = validate(valid(), options({ release: false, siteUrl: undefined }));
  assert.ok(!issues.some((i) => i.severity === 'error'));
  assert.ok(validate(fixtures, options({ release: false })).every((i) => i.rule !== 1));
});

test('rule 7: drafts must never be tracked', () => {
  const ok = {
    tracked: ['apps/web/src/content/published/index.ts'],
    ignored: true,
    read: () => '',
  };
  assert.deepEqual(trackedFileIssues(ok), []);
  assert.match(
    trackedFileIssues({ ...ok, tracked: ['apps/web/content.local/content.json'] })[0]!.message,
    /tracked/,
  );
  assert.match(trackedFileIssues({ ...ok, ignored: false })[0]!.message, /ignore/);
  assert.match(
    trackedFileIssues({ ...ok, read: () => "{ status: 'draft' }" })[0]!.message,
    /draft/,
  );
});
