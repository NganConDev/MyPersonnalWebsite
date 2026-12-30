import assert from 'node:assert/strict';
import { test } from 'node:test';

import { defaultSchedule, localToUtc, utcToLocal } from './schedule.ts';

test('a local time in the workspace zone becomes UTC', () => {
  assert.equal(localToUtc('2026-12-26', '09:00', 'Asia/Ho_Chi_Minh'), '2026-12-26T02:00:00.000Z');
  assert.equal(localToUtc('2026-12-26', '09:00', 'UTC'), '2026-12-26T09:00:00.000Z');
  assert.equal(localToUtc('2026-12-26', '09:00', undefined), '2026-12-26T09:00:00.000Z');
});

test('daylight saving is honoured', () => {
  assert.equal(localToUtc('2026-07-01', '12:00', 'Europe/Paris'), '2026-07-01T10:00:00.000Z');
  assert.equal(localToUtc('2026-12-01', '12:00', 'Europe/Paris'), '2026-12-01T11:00:00.000Z');
});

test('garbage is refused', () => {
  for (const [d, t] of [
    ['', ''],
    ['2026-02-31', '10:00'],
    ['2026-13-01', '10:00'],
    ['2026-12-01', '25:00'],
    ['x', '10:00'],
  ])
    assert.equal(localToUtc(d as string, t as string, 'UTC'), null);
});

test('prefill and parse round-trip', () => {
  const l = utcToLocal('2026-12-26T02:00:00.000Z', 'Asia/Ho_Chi_Minh');
  assert.deepEqual(l, { date: '2026-12-26', time: '09:00' });
  assert.equal(localToUtc(l.date, l.time, 'Asia/Ho_Chi_Minh'), '2026-12-26T02:00:00.000Z');
  const d = defaultSchedule(Date.UTC(2026, 11, 24, 5, 42), 'UTC');
  assert.deepEqual(d, { date: '2026-12-24', time: '06:00' });
});
