// T022/T030: the pure logic behind the shared admin components, and EN/VI copy parity.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { adminCopy, fill } from './copy.ts';
import {
  counterLevel,
  counterMessageKey,
  countChars,
  counterText,
  shouldAnnounce,
} from './bilingual.ts';
import { interceptable, saveIsPrimary, saveStatus, statusText } from './editor.ts';
import { en } from './locales/en.ts';
import { vi } from './locales/vi.ts';
import {
  panelActions,
  problemTarget,
  resolveIntent,
  scheduleIsPast,
  panelOpen,
  panelVisibility,
  slugRedirects,
} from './publish.ts';
import { badgeModel } from './status.ts';
import {
  canReorder,
  filterHref,
  moveFocusTarget,
  movedPosition,
  pickerHref,
  safeReturnPath,
} from './table.ts';
import {
  formatSize,
  milestone,
  precheck,
  refusalFromResponse,
  refusalMessage,
  retryable,
  withoutReserved,
} from './upload.ts';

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
  // Only rising changes announce: typing past the limit says "over", not "near"; falling is quiet.
  assert.equal(shouldAnnounce('ok', 'over'), true);
  assert.equal(shouldAnnounce('over', 'at'), false);
  assert.equal(shouldAnnounce('at', 'near'), false);
  assert.equal(counterMessageKey('near'), 'counterNear');
  assert.equal(counterMessageKey('at'), 'counterAt');
  assert.equal(counterMessageKey('over'), 'counterOverLive');
  assert.equal(counterMessageKey('ok'), null);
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
  assert.match(refusalMessage({ code: 'dimensions' }, en), /dimensions/);
  assert.match(refusalMessage({ code: 'rate', params: { minutes: 10 } }, vi), /10 phút/);
  assert.equal(retryable({ code: 'interrupted' }), true);
  assert.equal(retryable({ code: 'size' }), false);
  assert.equal(formatSize(4.1 * 1048576), '4.1 MB');
  assert.equal(formatSize(412 * 1024), '412 KB');
});

test('F5: the API refusal shape maps to a refusal and never throws', () => {
  const ctx = { sizeMb: '14.2', limitMb: 10 };
  for (const reason of ['type', 'dimensions', 'pdf-unsafe', 'corrupt'])
    assert.equal(refusalFromResponse(415, { code: 'media_refused', reason }, ctx).code, reason);
  assert.equal(
    refusalMessage(refusalFromResponse(413, { code: 'media_refused', reason: 'size' }, ctx), en),
    '14.2 MB is over the 10 MB limit.',
  );
  assert.deepEqual(refusalFromResponse(429, { code: 'rate_limited' }, { retryAfterSecs: 130 }), {
    code: 'rate',
    params: { minutes: 3 },
  });
  assert.equal(refusalFromResponse(503, { code: 'busy' }).code, 'busy');
  assert.equal(retryable({ code: 'busy' }), true);
  for (const body of [
    null,
    'x',
    {},
    { code: 7 },
    { code: 'media_refused' },
    { code: 'media_refused', reason: 'zip' },
  ])
    for (const lang of [en, vi])
      assert.ok(refusalMessage(refusalFromResponse(500, body), lang).length > 0);
  // Every client code has copy in both languages, and a hostile code string falls back.
  for (const code of [
    'type',
    'svg',
    'size',
    'dimensions',
    'pdf-unsafe',
    'corrupt',
    'rate',
    'busy',
    'interrupted',
    'unknown',
  ] as const)
    assert.ok(refusalMessage({ code, params: { size: 1, limit: 1, minutes: 1 } }, vi).length > 0);
  assert.equal(
    refusalMessage({ code: '__proto__' as never }, en),
    refusalMessage({ code: 'unknown' }, en),
  );
});

test('F13: caller fields can never carry csrf', () => {
  assert.deepEqual(
    withoutReserved({ id: '1', csrf: 'x', CSRF: 'y', ' Csrf ': 'z', version: '3' }),
    {
      id: '1',
      version: '3',
    },
  );
  assert.deepEqual(withoutReserved(undefined), {});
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
  assert.equal(resolveIntent('publish', 'schedule'), 'schedule');
  assert.equal(resolveIntent('publish', 'now'), 'publish');
  assert.equal(resolveIntent('update', 'schedule'), 'update');
  assert.equal(panelActions('archived').primary, 'restore');
  assert.equal(panelActions('archived').showFields, false);
  for (const s of ['scheduled', 'published'] as const)
    assert.ok(!panelActions(s).secondary.some((a) => a.action === 'delete'), s);
  assert.ok(panelActions('draft').secondary.some((a) => a.action === 'delete'));
});

test('slug redirect note and past schedule', () => {
  assert.equal(slugRedirects('published', 'old', 'new'), true);
  assert.equal(slugRedirects('published', 'old', 'old'), false);
  assert.equal(slugRedirects('scheduled', 'old', 'new'), true);
  assert.equal(slugRedirects('draft', 'old', 'new'), false);
  assert.equal(slugRedirects('archived', 'old', 'new'), false);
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

test('F8: safeReturnPath accepts workspace paths only, and re-validates what pickerHref builds', () => {
  assert.equal(
    safeReturnPath('/workspace/portfolio/projects/1?x=1#a'),
    '/workspace/portfolio/projects/1?x=1#a',
  );
  for (const bad of [
    undefined,
    null,
    '',
    'https://evil.example/phish',
    '//evil.example',
    '/\\evil.example',
    '/workspace\\x',
    '/workspace/\tx',
    '/workspace/x\ny',
    '/workspace/x\u0000',
    '/workspace/../etc',
    '/workspace',
    '/other',
    'javascript:alert(1)',
    'workspace/x',
    '/workspace/' + 'a'.repeat(3000),
  ])
    assert.equal(safeReturnPath(bad), '/workspace/media', String(bad));
  assert.equal(safeReturnPath('/x', '/workspace/portfolio'), '/workspace/portfolio');
  assert.equal(pickerHref('hero', '/workspace/x\ty'), null);
});

test('move focus stays on the moved row and flips when the button is now disabled', () => {
  assert.equal(moveFocusTarget('up', 3, 9), 'up');
  assert.equal(moveFocusTarget('up', 0, 9), 'down');
  assert.equal(moveFocusTarget('down', 3, 9), 'down');
  assert.equal(moveFocusTarget('down', 8, 9), 'up');
});

test('a pending "private" choice never changes what the status shows (server stays public)', () => {
  const v = panelVisibility('published', 'public', 'private');
  assert.deepEqual(v, { badge: 'public', radios: 'private', hint: 'publicLink' });
  // The "published but private" hint appears only when the server says private.
  assert.equal(panelVisibility('published', 'private', 'public').hint, 'publishedPrivate');
  assert.equal(panelVisibility('draft', 'private', 'private').hint, null);
  // Without a pending choice (résumé cards) the radios follow the server value.
  assert.equal(panelVisibility('published', 'public').radios, 'public');
});

test('the publish panel stays open while a refused publish has problems to show (C9)', () => {
  assert.equal(panelOpen(true, false), true);
  assert.equal(panelOpen(false, true), true);
  assert.equal(panelOpen(false, false), false);
});

test('the picker never drops a click that lands before its dialog is portalled', () => {
  const src = readFileSync(new URL('./components/MediaPicker.tsx', import.meta.url), 'utf8');
  // The trigger remembers the click when the dialog does not exist yet...
  assert.match(
    src,
    /if \(dialog\.current\) dialog\.current\.showModal\(\);\s*else wantOpen\.current = true;/,
  );
  // ...and opens it as soon as the host (and so the dialog) is mounted.
  assert.match(
    src,
    /if \(host && wantOpen\.current\) \{\s*wantOpen\.current = false;\s*dialog\.current\?\.showModal\(\);/,
  );
  // No bare optional-chained showModal remains on the click path.
  assert.doesNotMatch(src, /preventDefault\(\);\s*dialog\.current\?\.showModal\(\)/);
});
