import assert from 'node:assert/strict';
import { test } from 'node:test';

import { adminCopy } from '../admin/copy.ts';
import { portfolioCopy } from './copy.ts';
import { fieldLabel, inlineErrors, summaryProblems } from './summary.ts';

const t = adminCopy('en');
const p = portfolioCopy('en');

test('a refused publish reads as sentences with a link target per problem', () => {
  const out = summaryProblems(
    [
      { field: 'summary', locale: 'vi', code: 'missing-locale', message: 'x' },
      { field: 'caseStudy.results[1].evidenceUrl', code: 'evidence-required', message: 'x' },
      { field: 'caseStudy.context[0]', locale: 'en', code: 'missing-locale', message: 'x' },
      { field: 'something', code: 'odd-code', message: 'Server words' },
    ],
    t,
    p,
  );
  assert.deepEqual(
    out.map((x) => [x.message, x.fieldId]),
    [
      ['Vietnamese summary is empty', 'pf-summary-vi'],
      ['The Result 2 evidence link is required', 'pf-caseStudy-results-1-evidenceUrl'],
      ['English Context paragraph 1 is empty', 'pf-caseStudy-context-en'],
      ['Server words', 'pf-something'],
    ],
  );
  assert.equal(new Set(out.map((x) => x.id)).size, 4);
});

test('Vietnamese problems use the Vietnamese copy', () => {
  const [one] = summaryProblems(
    [{ field: 'title', locale: 'en', code: 'missing-locale', message: 'x' }],
    adminCopy('vi'),
    portfolioCopy('vi'),
  );
  assert.match(one?.message ?? '', /tiêu đề/i);
});

test('inline errors key by control id, first wins', () => {
  const e = inlineErrors(
    [
      { field: 'slug', code: 'slug-taken', message: 'x' },
      { field: 'slug', code: 'invalid-slug', message: 'x' },
    ],
    t,
    p,
  );
  assert.deepEqual(e, { 'pf-slug': 'That slug is already used by another project' });
});

test('field labels for list rows', () => {
  assert.equal(fieldLabel('links[0].url', p), 'Address 1');
  assert.equal(fieldLabel('unknownField', p), 'unknownField');
});

test('D6 missing-locale problems name the field and language and link to the control', () => {
  const out = summaryProblems(
    [
      { field: 'notes', locale: 'vi', code: 'missing-locale', message: 'x' },
      { field: 'bioLong', locale: 'vi', code: 'missing-locale', message: 'x' },
      { field: 'caseStudy.overview.team', locale: 'vi', code: 'missing-locale', message: 'x' },
      {
        field: 'caseStudy.architecture.text[1]',
        locale: 'en',
        code: 'missing-locale',
        message: 'x',
      },
      { field: 'links[0].label', locale: 'vi', code: 'missing-locale', message: 'x' },
    ],
    t,
    p,
  );
  assert.deepEqual(
    out.map((x) => [x.message, x.fieldId]),
    [
      ['Vietnamese notes is empty', 'pf-notes-vi'],
      ['Vietnamese long bio is empty', 'pf-bioLong-vi'],
      ['Vietnamese team is empty', 'pf-caseStudy-overview-team-vi'],
      ['English Architecture paragraph 2 is empty', 'pf-caseStudy-architecture-text-en'],
      ['Vietnamese Link label 1 is empty', 'pf-links-0-label-vi'],
    ],
  );
});
