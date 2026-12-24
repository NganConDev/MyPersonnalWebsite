import assert from 'node:assert/strict';
import { test } from 'node:test';

import { moved } from './reorder.ts';
import { ADD_FIELDS, IMAGE_MAX, PICKABLE, addId, parseIds, removeId, toCsv } from './image-list.ts';

const A = '11111111-1111-1111-1111-111111111111';
const B = '22222222-2222-2222-2222-222222222222';
const C = '33333333-3333-3333-3333-333333333333';

test('ids are validated as uuids on the way in', () => {
  assert.deepEqual(parseIds(`${A}, ../x ,${B},`), [A, B]);
  assert.deepEqual(parseIds(undefined), []);
});

test('add appends once, remove drops, reorder swaps neighbours', () => {
  let ids = addId(addId([], A), B);
  assert.deepEqual(addId(ids, A), [A, B]);
  assert.deepEqual(addId(ids, 'nope'), [A, B]);
  ids = addId(ids, C);
  assert.deepEqual(moved(ids, C, 'up'), [A, C, B]);
  assert.deepEqual(removeId(ids, B), [A, C]);
  assert.equal(toCsv(ids), `${A},${B},${C}`);
});

test('the list is capped', () => {
  const full = Array.from(
    { length: IMAGE_MAX },
    (_, i) => `00000000-0000-0000-0000-${String(i).padStart(12, '0')}`,
  );
  assert.equal(addId(full, A).length, IMAGE_MAX);
});

test('pick-mode allow-list covers every image field on the editor', () => {
  assert.deepEqual([...PICKABLE], ['portraitId', 'shareImageId', 'addScreenshot', 'addDiagram']);
  assert.equal(ADD_FIELDS.screenshots, 'addScreenshot');
});
