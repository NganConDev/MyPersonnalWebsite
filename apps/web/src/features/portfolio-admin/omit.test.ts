import assert from 'node:assert/strict';
import { test } from 'node:test';

import { capture, localeOf, shownPrefixes, toggle, valueOf } from './omit.ts';

test('controls are assigned to their language, checkboxes and others to none', () => {
  assert.equal(localeOf('titleEn'), 'en');
  assert.equal(localeOf('summaryVi'), 'vi');
  assert.equal(localeOf('ch.0.challengeEn'), 'en');
  assert.equal(localeOf('res.2.vi'), 'vi');
  assert.equal(localeOf('omitEn'), null);
  assert.equal(localeOf('startMonth'), null);
  assert.equal(localeOf('platform'), null);
  assert.equal(localeOf('link.0.url'), null);
});

test('toggling a language off and on keeps what was typed', () => {
  const form: [string, string][] = [
    ['titleEn', 'Alpha'],
    ['titleVi', 'Alpha vi'],
    ['res.0.vi', 'Nhanh hơn'],
    ['slug', 'alpha'],
  ];
  const off = toggle({}, form, 'vi', true);
  assert.deepEqual(off, { titleVi: 'Alpha vi', 'res.0.vi': 'Nhanh hơn' });
  // The column is hidden; the saved value would be empty but the kept text wins on the way back.
  assert.equal(valueOf(off, { titleVi: '' }, 'titleVi'), 'Alpha vi');
  assert.equal(valueOf(off, { titleEn: 'x' }, 'titleEn'), 'x');
  // Toggling back on changes nothing in what was kept.
  assert.deepEqual(toggle(off, [], 'vi', false), off);
  // A second capture refreshes only that language.
  assert.deepEqual(
    capture(
      [
        ['titleVi', 'new'],
        ['titleEn', 'e'],
      ],
      'vi',
    ),
    { titleVi: 'new' },
  );
});

test('the slug redirect note lists only the languages the item shows', () => {
  const p = ['/en/projects/', '/vi/projects/'];
  assert.deepEqual(shownPrefixes(p, { en: false, vi: false }), p);
  assert.deepEqual(shownPrefixes(p, { en: false, vi: true }), ['/en/projects/']);
  assert.deepEqual(shownPrefixes(p, { en: true, vi: false }), ['/vi/projects/']);
  assert.equal(shownPrefixes(undefined, { en: false, vi: false }), undefined);
});
