import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Forwarded } from '../workspace/forward-core.ts';
import {
  classify,
  errorsById,
  fieldDomId,
  inputName,
  problemKind,
  transitionOutcome,
} from './problems.ts';
import { direction, featuredPlan, featuredSlots, moved } from './reorder.ts';

const r = (status: number, body: unknown): Forwarded => ({
  status,
  unavailable: false,
  setCookies: [],
  retryAfter: null,
  csrfToken: null,
  body,
});
const P = (suffix: string, extra: object = {}) => ({ type: `about:blank#${suffix}`, ...extra });

test('problems are told apart by type, not status alone', () => {
  assert.equal(
    classify(r(409, P('content-changed-elsewhere', { currentVersion: 7 }))).kind,
    'conflict',
  );
  assert.equal(
    classify(r(409, P('invalid-transition', { state: 'draft' }))).kind,
    'invalidTransition',
  );
  assert.equal(
    classify(r(409, P('in-use', { usedBy: [{ id: 'a', kind: 'project', title: 'A' }] }))).kind,
    'inUse',
  );
  assert.equal(
    classify(
      r(
        422,
        P('publish-invalid', {
          problems: [{ field: 'title', locale: 'vi', code: 'missing-locale', message: 'm' }],
        }),
      ),
    ).kind,
    'publishInvalid',
  );
  assert.equal(
    classify(
      r(
        422,
        P('invalid-input', { problems: [{ field: 'slug', code: 'slug-taken', message: 'm' }] }),
      ),
    ).kind,
    'invalidInput',
  );
});

test('the old 400 and slug-taken 409/422 shapes still work', () => {
  assert.equal(transitionOutcome(r(400, { code: 'bad_request' })).kind, 'invalidTransition');
  assert.equal(classify(r(400, { code: 'bad_request' })).kind, 'bad');
  // code instead of type, snake_case
  assert.equal(problemKind({ code: 'content_changed_elsewhere' }), 'content-changed-elsewhere');
  assert.equal(
    classify(r(409, { code: 'content_changed_elsewhere', currentVersion: 3 })).kind,
    'conflict',
  );
  // no type at all: shape decides
  assert.equal(classify(r(409, { currentVersion: 2 })).kind, 'conflict');
  assert.equal(classify(r(409, { usedBy: [] })).kind, 'inUse');
  assert.equal(classify(r(409, {})).kind, 'invalidTransition');
  assert.equal(
    classify(r(422, { problems: [{ field: 'slug', code: 'slug-taken', message: 'x' }] })).kind,
    'invalidInput',
  );
});

test('transport and session outcomes', () => {
  assert.equal(classify({ ...r(0, null), unavailable: true }).kind, 'unavailable');
  assert.equal(classify(r(401, null)).kind, 'expired');
  assert.equal(classify(r(403, null)).kind, 'forbidden');
  assert.equal(classify(r(404, null)).kind, 'gone');
  assert.equal(classify(r(429, null)).kind, 'rate');
  assert.equal(classify(r(200, { ok: 1 })).kind, 'ok');
  assert.equal(classify(r(500, null)).kind, 'failed');
});

test('malformed problem lists are dropped, not trusted', () => {
  const o = classify(
    r(
      422,
      P('publish-invalid', {
        problems: [
          null,
          { field: 1 },
          { field: 'summary', locale: 'xx', code: 'missing-locale', message: 'm' },
        ],
      }),
    ),
  );
  assert.equal(o.kind, 'publishInvalid');
  assert.ok(o.kind === 'publishInvalid');
  assert.deepEqual(o.problems, [
    { field: 'summary', locale: null, code: 'missing-locale', message: 'm' },
  ]);
});

test('field problems map to the control ids the editor renders', () => {
  assert.equal(fieldDomId('title', 'vi'), 'pf-title-vi');
  assert.equal(fieldDomId('slug'), 'pf-slug');
  assert.equal(fieldDomId('caseStudy.context[2]', 'en'), 'pf-caseStudy-context-en');
  assert.equal(
    fieldDomId('caseStudy.results[1].evidenceUrl'),
    'pf-caseStudy-results-1-evidenceUrl',
  );
  assert.equal(fieldDomId('links[0].url'), 'pf-links-0-url');
  assert.equal(
    fieldDomId('caseStudy.challenges[0].solution', 'vi'),
    'pf-caseStudy-challenges-0-solution-vi',
  );
  assert.equal(fieldDomId('results[1]'), 'pf-results-1');
  assert.equal(inputName('summary', 'en'), 'summaryEn');
  assert.deepEqual(
    errorsById([
      { field: 'title', locale: 'vi', code: 'missing-locale', message: 'first' },
      { field: 'title', locale: 'vi', code: 'x', message: 'second' },
    ]),
    { 'pf-title-vi': 'first' },
  );
});

test('moving swaps neighbours and refuses the edges', () => {
  assert.deepEqual(moved(['a', 'b', 'c'], 'b', 'up'), ['b', 'a', 'c']);
  assert.deepEqual(moved(['a', 'b', 'c'], 'b', 'down'), ['a', 'c', 'b']);
  assert.equal(moved(['a', 'b'], 'a', 'up'), null);
  assert.equal(moved(['a', 'b'], 'b', 'down'), null);
  assert.equal(moved(['a'], 'zzz', 'up'), null);
  assert.equal(direction('sideways'), null);
});

test('featured slots: three slots, no duplicates, only known projects', () => {
  const items = [
    { id: 'a', featured: 2 },
    { id: 'b', featured: null },
    { id: 'c', featured: 1 },
  ];
  assert.deepEqual(
    featuredSlots(items).map((x) => x?.id ?? null),
    ['c', 'a', null],
  );
  const known = new Set(['a', 'b', 'c']);
  const ok = featuredPlan(['b', '', 'a'], known);
  assert.ok(ok.ok);
  assert.equal(ok.byProject.get('b'), 1);
  assert.equal(ok.byProject.get('a'), 3);
  assert.equal(featuredPlan(['a', 'a', ''], known).ok, false);
  assert.equal(featuredPlan(['x', '', ''], known).ok, false);
});
