// T093 (FR-044, W3, W4): only working modules are listed; the bottom bar needs three of them.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { MODULES, current, hasBottomBar, sidebarState, working, type Module } from './nav.ts';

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
