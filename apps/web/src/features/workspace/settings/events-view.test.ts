// T084 (US7): only contract-shaped pages render; only well-formed cursors are forwarded.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { eventPage, eventsQuery, groupOf, inGroup, pageHref, relative } from './events-view.ts';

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

const ID = '11111111-1111-1111-1111-111111111111';
const content = { ...item, type: 'content_published', details: { kind: 'project', id: ID } };

test('content events are accepted; the item title comes from the subject, else "gone"', () => {
  const page = eventPage({
    items: [
      { ...content, id: '1', subject: { kind: 'project', title: ' Alpha ' } },
      { ...content, id: '2', subject: { kind: 'project' } },
      { ...content, id: '3' },
      { ...item, id: '4', type: 'media_upload_refused' },
    ],
  })!;
  assert.deepEqual(
    page.items.map((e) => e.subject),
    [{ kind: 'project', title: 'Alpha' }, { kind: 'project' }, { kind: 'project' }, undefined],
  );
  for (const bad of [
    { ...content, subject: { kind: 'made_up' } },
    { ...content, subject: { kind: 'project', title: 5 } },
    { ...content, subject: 'x' },
  ])
    assert.equal(eventPage({ items: [bad] }), null);
});

test('the Content filter is forwarded, kept by the pager, and enforced on the page', () => {
  assert.equal(groupOf({ group: 'content' }), 'content');
  assert.equal(groupOf({ group: 'x' }), 'all');
  assert.equal(eventsQuery({ group: 'content' }), '?limit=25&group=content');
  assert.equal(
    eventsQuery({ before: '1.2', group: 'content' }),
    '?limit=25&before=1.2&group=content',
  );
  assert.equal(eventsQuery({ group: 'evil&x=1' }), '?limit=25');
  assert.equal(pageHref('/b', { before: '1.2' }, 'content'), '/b?before=1.2&group=content');
  assert.equal(pageHref('/b', {}, 'all'), '/b');
  const items = eventPage({ items: [content, item] })!.items;
  assert.equal(inGroup(items, 'content').length, 1);
  assert.equal(inGroup(items, 'all').length, 2);
});
