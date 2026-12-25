/** Schedule inputs: the owner types a date and a time in the workspace zone; the API wants UTC. */
import { validZone, UTC } from '../workspace/time.ts';

const DATE = /^(\d{4})-(\d{2})-(\d{2})$/;
const TIME = /^(\d{2}):(\d{2})$/;

/** Milliseconds the zone is ahead of UTC at `at` (epoch ms). */
function offsetMs(at: number, zone: string): number {
  const p = new Intl.DateTimeFormat('en-US', {
    timeZone: zone,
    hourCycle: 'h23',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  }).formatToParts(new Date(at));
  const n = (t: string) => Number(p.find((x) => x.type === t)?.value);
  return (
    Date.UTC(n('year'), n('month') - 1, n('day'), n('hour'), n('minute'), n('second')) -
    Math.floor(at / 1000) * 1000
  );
}

/** `2026-12-26` + `09:00` in `zone` → an ISO UTC string, or null for anything unparseable. */
export function localToUtc(
  date: string,
  time: string,
  rawZone: string | null | undefined,
): string | null {
  const d = DATE.exec(date);
  const t = TIME.exec(time);
  if (!d || !t) return null;
  const zone = validZone(rawZone) ?? UTC;
  const [y, mo, da, h, mi] = [d[1], d[2], d[3], t[1], t[2]].map(Number) as [
    number,
    number,
    number,
    number,
    number,
  ];
  if (mo < 1 || mo > 12 || da < 1 || da > 31 || h > 23 || mi > 59) return null;
  const wall = Date.UTC(y, mo - 1, da, h, mi);
  if (new Date(wall).getUTCMonth() !== mo - 1) return null; // 31 Feb and friends
  // Two passes settle the offset across a DST change.
  let guess = wall - offsetMs(wall, zone);
  guess = wall - offsetMs(guess, zone);
  return new Date(guess).toISOString();
}

/** The date and time fields' default: the next whole hour after `now`, in the zone. */
export function defaultSchedule(
  now: number,
  rawZone: string | null | undefined,
): { date: string; time: string } {
  const zone = validZone(rawZone) ?? UTC;
  const next = Math.ceil((now + 60_000) / 3_600_000) * 3_600_000;
  const p = new Intl.DateTimeFormat('en-CA', {
    timeZone: zone,
    hourCycle: 'h23',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  }).formatToParts(new Date(next));
  const g = (t: string) => p.find((x) => x.type === t)?.value ?? '00';
  return { date: `${g('year')}-${g('month')}-${g('day')}`, time: `${g('hour')}:${g('minute')}` };
}

/** The `date` and `time` fields of an ISO instant, in the zone (to prefill "Change time"). */
export function utcToLocal(
  iso: string,
  rawZone: string | null | undefined,
): { date: string; time: string } {
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return defaultSchedule(Date.now(), rawZone);
  const zone = validZone(rawZone) ?? UTC;
  const p = new Intl.DateTimeFormat('en-CA', {
    timeZone: zone,
    hourCycle: 'h23',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  }).formatToParts(new Date(t));
  const g = (k: string) => p.find((x) => x.type === k)?.value ?? '00';
  return { date: `${g('year')}-${g('month')}-${g('day')}`, time: `${g('hour')}:${g('minute')}` };
}
