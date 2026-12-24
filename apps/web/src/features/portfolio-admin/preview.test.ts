import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  isPreviewProject,
  previewHref,
  previewLang,
  previewOutcome,
  previewPath,
  previewType,
} from './preview.ts';

const project = {
  slug: 'alpha',
  skills: [],
  links: [],
  caseStudy: {
    architecture: [],
    challenges: [],
    context: [],
    diagrams: [],
    results: [],
    screenshots: [],
  },
};

test('only known types and languages are previewed; paths are fixed', () => {
  assert.equal(previewType('projects'), 'projects');
  assert.equal(previewType('posts'), null);
  assert.equal(previewType('__proto__'), null);
  assert.equal(previewLang('vi', 'en'), 'vi');
  assert.equal(previewLang('fr', 'en'), 'en');
  assert.equal(previewLang(['vi'], 'en'), 'en');
  assert.equal(previewPath('projects', 'abc', 'vi'), '/owner/projects/abc/preview?locale=vi');
  assert.equal(previewHref('projects', 'abc', 'en'), '/workspace/preview/projects/abc?lang=en');
});

test('a malformed preview body is never rendered', () => {
  assert.equal(isPreviewProject(project), true);
  assert.equal(isPreviewProject({ ...project, caseStudy: null }), false);
  assert.equal(isPreviewProject({ slug: 'x' }), false);
  assert.equal(isPreviewProject(null), false);
});

test('outcomes: ok, omitted language, missing item, endpoint not served yet, API down', () => {
  const ok = previewOutcome({ status: 200, unavailable: false, body: project }, null, 'en');
  assert.equal(ok.kind, 'ok');
  const item = (omitted: string[]) => ({ status: 200, body: { omittedLocales: omitted } });
  const nf = { status: 404, unavailable: false, body: null };
  assert.equal(previewOutcome(nf, item(['vi']), 'vi').kind, 'omitted');
  assert.equal(previewOutcome(nf, item(['vi']), 'en').kind, 'notReady');
  assert.equal(previewOutcome(nf, { status: 404, body: null }, 'en').kind, 'gone');
  assert.equal(previewOutcome(nf, null, 'en').kind, 'gone');
  assert.equal(
    previewOutcome({ status: 0, unavailable: true, body: null }, null, 'en').kind,
    'unavailable',
  );
  assert.equal(
    previewOutcome({ status: 500, unavailable: false, body: null }, null, 'en').kind,
    'failed',
  );
  assert.equal(
    previewOutcome({ status: 200, unavailable: false, body: {} }, null, 'en').kind,
    'failed',
  );
});
