// T093 (FR-052, W5): every time states its zone; anything but a valid IANA zone means UTC.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { validZone, zoned } from './time.ts';

const at = '2026-12-23T07:02:30Z';

test('a valid IANA zone gives local time and its offset label', () => {
  const z = zoned(at, 'Asia/Ho_Chi_Minh', 'en')!;
  assert.equal(z.text, '23 Dec 2026, 14:02');
  assert.equal(z.label, 'GMT+7');
  assert.equal(z.iso, '2026-12-23T07:02:30.000Z');
  assert.equal(zoned(at, 'Europe/London', 'en')!.label, 'GMT+0');
  assert.equal(zoned(at, 'America/New_York', 'en')!.label, 'GMT-5');
});

test('invalid, empty or oversized zones fall back to UTC, labelled UTC', () => {
  for (const bad of [
    null,
    undefined,
    '',
    'Mars/Olympus',
    'Asia/Ho_Chi_Minh;',
    '../etc',
    'x'.repeat(65),
    '<b>',
  ]) {
    const z = zoned(at, bad, 'en')!;
    assert.equal(z.zone, 'UTC', String(bad));
    assert.equal(z.label, 'UTC');
    assert.equal(z.text, '23 Dec 2026, 07:02');
  }
  assert.equal(validZone('UTC'), 'UTC');
  assert.equal(validZone('Asia/Saigon'), 'Asia/Saigon');
});

test('seconds, Vietnamese and unparseable input', () => {
  assert.equal(zoned(at, 'UTC', 'en', { seconds: true, timeOnly: true })!.text, '07:02:30');
  assert.match(zoned(at, 'Asia/Ho_Chi_Minh', 'vi')!.text, /14:02/);
  assert.equal(zoned('not a date', 'UTC', 'en'), null);
});
