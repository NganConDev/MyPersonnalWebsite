import assert from 'node:assert/strict';
import { test } from 'node:test';

import { portfolioCopy } from './copy.ts';
import { attentionOf, countText, isEmpty, total } from './overview.ts';

const p = portfolioCopy('en');
const c = (o: Partial<Record<'published' | 'draft' | 'scheduled' | 'archived', number>>) => ({
  type: 'projects',
  published: 0,
  draft: 0,
  scheduled: 0,
  archived: 0,
  ...o,
});

test('counts read as one sentence without zero parts', () => {
  assert.equal(
    countText(c({ published: 6, draft: 2, scheduled: 1 }), p),
    '6 published · 2 drafts · 1 scheduled',
  );
  assert.equal(countText(c({ draft: 1 }), p), '1 draft');
  assert.equal(countText(c({}), p), 'Nothing yet');
  assert.equal(countText(undefined, p), 'Nothing yet');
  assert.equal(countText(c({ archived: 3 }), portfolioCopy('vi')), '3 đã lưu trữ');
});

test('an overview with nothing anywhere is empty; attention filters by type', () => {
  const o = {
    counts: [c({}), { ...c({ draft: 1 }), type: 'education' }],
    attention: [
      { id: 'a', title: 'A', type: 'projects', problems: [] },
      { id: 'b', title: 'B', type: 'education', problems: [] },
    ],
  };
  assert.equal(isEmpty(o), false);
  assert.equal(isEmpty({ counts: [c({})], attention: [] }), true);
  assert.equal(total(c({ published: 1, draft: 2 })), 3);
  assert.deepEqual(
    attentionOf(o, 'projects').map((x) => x.id),
    ['a'],
  );
});
