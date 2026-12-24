// T084 (US7): only contract-shaped pages render; only well-formed cursors are forwarded.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { eventPage, eventsQuery, relative } from './events-view.ts';

const item = {
  id: '7',
  occurredAt: '2026-12-23T07:02:30Z',
  type: 'signed_out',
  outcome: 'success',
};

test('a contract-shaped page is accepted; anything else is an error', () => {
  assert.deepEqual(eventPage({ items: [item], nextCursor: '1766473350000000.7' })?.items.length, 1);
  assert.equal(eventPage({ items: [] })?.items.length, 0);
  for (const bad of [
    null,
    '<html>',
    { items: 'x' },
    { items: [{ ...item, type: 'made_up' }] },
    { items: [{ ...item, outcome: 'ok' }] },
    { items: [{ ...item, occurredAt: 'soon' }] },
    { items: [item], nextCursor: 'x&limit=50' },
  ]) {
    assert.equal(eventPage(bad), null, JSON.stringify(bad));
  }
});

test('only one well-formed cursor reaches the API, always with limit 25', () => {
  assert.equal(eventsQuery({}), '?limit=25');
  assert.equal(
    eventsQuery({ before: '1766473350000000.7' }),
    '?limit=25&before=1766473350000000.7',
  );
  assert.equal(eventsQuery({ after: '1766473350000000.7' }), '?limit=25&after=1766473350000000.7');
  for (const bad of ['1&limit=50', '../x', '', '1.2.3'])
    assert.equal(eventsQuery({ before: bad }), '?limit=25');
});

test('relative times', () => {
  const now = Date.parse('2026-12-23T07:07:30Z');
  assert.equal(relative('2026-12-23T07:02:30Z', now, 'en'), '5 minutes ago');
  assert.equal(relative('2026-12-22T07:07:30Z', now, 'en'), 'yesterday');
});
