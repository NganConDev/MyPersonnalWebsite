// T093 (FR-044, W3, W4): only working modules are listed; the bottom bar needs three of them.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import {
  MODULES,
  barCells,
  current,
  hasBottomBar,
  moreModules,
  sections,
  sidebarState,
  working,
  type Module,
} from './nav.ts';

const set = (ready: Module['key'][]) =>
  MODULES.map((m) => ({ ...m, ready: ready.includes(m.key) }));

test('navigation lists only working modules', () => {
  assert.deepEqual(
    working(set(['overview'])).map((m) => m.key),
    ['overview'],
  );
  assert.deepEqual(
    working(set(['overview', 'sessions'])).map((m) => m.key),
    ['overview', 'sessions'],
  );
});

test('the bottom bar appears only with three or more working modules', () => {
  assert.equal(hasBottomBar(set(['overview'])), false);
  assert.equal(hasBottomBar(set(['overview', 'account'])), false);
  assert.equal(hasBottomBar(set(['overview', 'account', 'sessions'])), true);
});

test('the current module never points at a hidden one', () => {
  const two = set(['overview', 'sessions']);
  assert.equal(current('/workspace', two)?.key, 'overview');
  assert.equal(current('/workspace/settings/sessions', two)?.key, 'sessions');
  assert.equal(current('/workspace/settings/account', two), null);
  assert.equal(current('/workspace/settings/sessionsx', two), null);
});

test('ws_sidebar accepts only expanded or collapsed', () => {
  assert.equal(sidebarState('collapsed'), 'collapsed');
  assert.equal(sidebarState('expanded'), 'expanded');
  for (const bad of [null, undefined, '', 'COLLAPSED', 'collapsed;x'])
    assert.equal(sidebarState(bad), null);
});

const all = () => MODULES.map((m) => ({ ...m, ready: true }));

test('the phone bar is Overview, Portfolio, Media and the rest sits in More (C2)', () => {
  assert.deepEqual(
    barCells(all()).map((m) => m.key),
    ['overview', 'portfolio', 'media'],
  );
  assert.deepEqual(
    moreModules(all()).map((m) => m.key),
    ['account', 'sessions', 'security'],
  );
});

test('C2: a later daily-task module takes a slot and pushes Media, then Portfolio, into More', () => {
  const post: Module = {
    key: 'overview',
    href: '/workspace/posts/new',
    icon: 'Overview',
    ready: true,
    group: 'content',
    bar: 1.5,
  };
  const withPost = [...all(), post];
  assert.deepEqual(
    barCells(withPost).map((m) => m.href),
    ['/workspace', '/workspace/posts/new', '/workspace/portfolio'],
  );
  assert.ok(moreModules(withPost).some((m) => m.key === 'media'));
  const two = [...withPost, { ...post, href: '/workspace/log', bar: 1.6 }];
  const keys = barCells(two).map((m) => m.href);
  assert.equal(keys.length, 3);
  assert.ok(!keys.includes('/workspace/portfolio'));
  assert.ok(moreModules(two).some((m) => m.key === 'portfolio'));
});

test('rail groups are labelled only with two working modules (C1)', () => {
  const s = sections(all());
  assert.deepEqual(
    s.map((x) => [x.group, x.labelled]),
    [
      ['top', false],
      ['content', true],
      ['settings', true],
    ],
  );
  const one = sections(set(['overview', 'portfolio', 'account']));
  assert.deepEqual(
    one.map((x) => [x.group, x.labelled]),
    [
      ['top', false],
      ['content', false],
      ['settings', false],
    ],
  );
});

test('the shared preview route belongs to Portfolio', () => {
  assert.equal(current('/workspace/portfolio/projects/x', all())?.key, 'portfolio');
  assert.equal(current('/workspace/preview/projects/x', all())?.key, 'portfolio');
  assert.equal(current('/workspace/portfolios', all()), null);
});
