// T022/T030: the pure logic behind the shared admin components, and EN/VI copy parity.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { adminCopy, fill } from './copy.ts';
import { counterLevel, countChars, counterText, shouldAnnounce } from './bilingual.ts';
import { interceptable, saveIsPrimary, saveStatus, statusText } from './editor.ts';
import { en } from './locales/en.ts';
import { vi } from './locales/vi.ts';
import { panelActions, problemTarget, scheduleIsPast, slugRedirects } from './publish.ts';
import { badgeModel } from './status.ts';
import { canReorder, filterHref, movedPosition, pickerHref } from './table.ts';
import { formatSize, milestone, precheck, refusalMessage, retryable } from './upload.ts';

test('copy: Vietnamese has every English key, with the same placeholders', () => {
  assert.deepEqual(Object.keys(vi).sort(), Object.keys(en).sort());
  const ph = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join();
  for (const k of Object.keys(en) as (keyof typeof en)[]) {
    assert.ok(vi[k].length > 0, k);
    assert.equal(ph(vi[k]), ph(en[k]), k);
  }
  assert.equal(adminCopy('vi'), vi);
  assert.equal(adminCopy('en'), en);
  assert.equal(fill('{a} of {b}', { a: 1, b: 'x' }), '1 of x');
});

test('StatusBadge: success tint only for Published · Public; the rest say not on the website', () => {
  for (const state of ['draft', 'scheduled', 'published', 'archived'] as const)
    for (const visibility of ['public', 'private'] as const) {
      const m = badgeModel(state, visibility);
      const live = state === 'published' && visibility === 'public';
      assert.equal(m.tone === 'ok', live, `${state}/${visibility}`);
      assert.equal(m.onSite, live);
    }
  assert.equal(badgeModel('scheduled', 'public').tone, 'info');
  assert.equal(badgeModel('draft', 'private').icon, 'Draft');
  assert.equal(badgeModel('published', 'private').visibilityIcon, 'VisibilityPrivate');
});

test('BilingualField counters: announce at 90% and at the limit, error over it', () => {
  assert.equal(counterLevel(100, 240), 'ok');
  assert.equal(counterLevel(215, 240), 'ok');
  assert.equal(counterLevel(216, 240), 'near');
  assert.equal(counterLevel(240, 240), 'at');
  assert.equal(counterLevel(241, 240), 'over');
  assert.equal(counterText(112, 240), '112 / 240');
  assert.equal(shouldAnnounce('ok', 'near'), true);
  assert.equal(shouldAnnounce('near', 'near'), false);
  assert.equal(shouldAnnounce('near', 'ok'), false);
  assert.equal(shouldAnnounce('at', 'over'), true);
  assert.equal(countChars('Việt😀'), 5);
});

test('upload: early refusals, copy names the rule and limit, retry only when interrupted', () => {
  const ok = { name: 'a.jpg', type: 'image/jpeg', size: 1000 };
  assert.equal(precheck(ok), null);
  assert.equal(precheck({ ...ok, name: 'd.svg', type: 'image/svg+xml' })?.code, 'svg');
  assert.equal(precheck({ ...ok, name: 'd.svg', type: '' })?.code, 'svg');
  assert.equal(precheck({ ...ok, type: 'text/html' })?.code, 'type');
  const big = precheck({ ...ok, size: 14.2 * 1048576 })!;
  assert.equal(refusalMessage(big, en), '14.2 MB is over the 10 MB limit.');
  assert.equal(
    refusalMessage({ code: 'edge', params: { px: '9,600', limit: '8,000' } }, en),
    '9,600 px is over the 8,000 px limit.',
  );
  assert.match(
    refusalMessage({ code: 'rate', params: { count: 60, minutes: 10, time: '14:32 GMT+7' } }, vi),
    /14:32 GMT\+7/,
  );
  assert.equal(retryable({ code: 'interrupted' }), true);
  assert.equal(retryable({ code: 'size' }), false);
  assert.equal(formatSize(4.1 * 1048576), '4.1 MB');
  assert.equal(formatSize(412 * 1024), '412 KB');
});

test('upload milestones: started, 50%, done — never every percent', () => {
  assert.equal(milestone(-1, 0), 'started');
  assert.equal(milestone(0, 30), null);
  assert.equal(milestone(30, 55), 'half');
  assert.equal(milestone(55, 70), null);
  assert.equal(milestone(70, 100), 'done');
  assert.equal(milestone(10, 100), 'done');
});

test('action bar status and primary button', () => {
  assert.equal(saveStatus({ dirty: true }), 'unsaved');
  assert.equal(saveStatus({ dirty: true, saving: true }), 'saving');
  assert.equal(saveStatus({ dirty: false, savedAt: '14:02 GMT+7' }), 'saved');
  assert.equal(saveStatus({ dirty: false }), 'clean');
  assert.equal(saveStatus({ dirty: true, loading: true }), 'loading');
  assert.equal(statusText('saved', en, '14:02 GMT+7'), 'Saved 14:02 GMT+7');
  assert.equal(saveIsPrimary('unsaved'), true);
  assert.equal(saveIsPrimary('saved'), false);
});

test('unsaved guard intercepts only same-origin plain navigations', () => {
  const here = { origin: 'https://x.test', pathname: '/workspace/portfolio/a', search: '' };
  const click = { button: 0, metaKey: false, ctrlKey: false, shiftKey: false, altKey: false };
  assert.ok(interceptable({ href: '/workspace/media' }, click, here));
  assert.equal(interceptable({ href: 'https://evil.test/' }, click, here), null);
  assert.equal(interceptable({ href: '/workspace/media', target: '_blank' }, click, here), null);
  assert.equal(
    interceptable({ href: '/workspace/media' }, { ...click, ctrlKey: true }, here),
    null,
  );
  assert.equal(interceptable({ href: '/workspace/media' }, { ...click, button: 1 }, here), null);
  assert.equal(interceptable({ href: '/workspace/portfolio/a#top' }, click, here), null);
  assert.equal(interceptable({ href: '/workspace/media', download: true }, click, here), null);
});

test('publish panel actions follow §5.4 and delete is never offered for published items', () => {
  assert.equal(panelActions('draft').primary, 'publish');
  assert.equal(panelActions('draft', true).primary, 'schedule');
  assert.deepEqual(
    panelActions('scheduled').secondary.map((s) => s.action),
    ['changeTime', 'cancelSchedule'],
  );
  assert.deepEqual(
    panelActions('published').secondary.map((s) => s.action),
    ['unpublish', 'archive'],
  );
  assert.equal(panelActions('archived').primary, 'restore');
  assert.equal(panelActions('archived').showFields, false);
  for (const s of ['scheduled', 'published'] as const)
    assert.ok(!panelActions(s).secondary.some((a) => a.action === 'delete'), s);
  assert.ok(panelActions('draft').secondary.some((a) => a.action === 'delete'));
});

test('slug redirect note and past schedule', () => {
  assert.equal(slugRedirects('published', 'old', 'new'), true);
  assert.equal(slugRedirects('published', 'old', 'old'), false);
  assert.equal(slugRedirects('draft', 'old', 'new'), false);
  assert.equal(scheduleIsPast(1000, 2000), true);
  assert.equal(scheduleIsPast(3000, 2000), false);
  assert.equal(scheduleIsPast(NaN, 2000), false);
  assert.equal(
    problemTarget({ id: 'p', message: 'm', fieldId: 'f' }, (id) => id === 'f', 'form'),
    'f',
  );
  assert.equal(
    problemTarget({ id: 'p', message: 'm', fieldId: 'gone' }, () => false, 'form'),
    'form',
  );
});

test('table helpers: filters keep other params, ordering only unfiltered, picker link is safe', () => {
  assert.equal(
    filterHref('/workspace/media', { kind: 'image', cursor: 'abc' }, 'needs', 'alt'),
    '/workspace/media?kind=image&needs=alt',
  );
  assert.equal(filterHref('/workspace/media', { kind: 'image' }, 'kind', null), '/workspace/media');
  assert.equal(canReorder({}), true);
  assert.equal(canReorder({ state: 'draft' }), false);
  assert.equal(canReorder({ cursor: 'x' }), true);
  assert.equal(movedPosition(1, 'up', 9), 1);
  assert.equal(movedPosition(1, 'down', 9), 2);
  assert.equal(movedPosition(9, 'down', 9), 9);
  assert.equal(
    pickerHref('hero', '/workspace/portfolio/projects/1'),
    '/workspace/media?pick=hero&return=%2Fworkspace%2Fportfolio%2Fprojects%2F1',
  );
  for (const bad of [
    'https://evil.test/',
    '//evil.test',
    '/other',
    '/workspace/\\evil',
    '/workspace/x\ny',
  ])
    assert.equal(pickerHref('hero', bad), null, bad);
  assert.equal(pickerHref('he ro', '/workspace/x'), null);
});
