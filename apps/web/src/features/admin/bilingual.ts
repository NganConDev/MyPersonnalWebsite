export type CounterLevel = 'ok' | 'near' | 'at' | 'over';

/** Characters are counted as the API counts them: Unicode code points, not UTF-16 units. */
export function countChars(value: string): number {
  return Array.from(value).length;
}

/** §6.3: announced politely only at 90% and at the limit; over the limit is an error. */
export function counterLevel(count: number, limit: number): CounterLevel {
  if (count > limit) return 'over';
  if (count === limit) return 'at';
  if (count >= Math.ceil(limit * 0.9)) return 'near';
  return 'ok';
}

export function counterText(count: number, limit: number): string {
  return `${count} / ${limit}`;
}

const RANK: Record<CounterLevel, number> = { ok: 0, near: 1, at: 2, over: 3 };

/** Announce only rising changes into near, at or over (never on every keystroke or on the way back). */
export function shouldAnnounce(prev: CounterLevel, next: CounterLevel): boolean {
  return next !== 'ok' && RANK[next] > RANK[prev];
}

/** Each level has its own message key; `ok` has none. */
export function counterMessageKey(
  level: CounterLevel,
): 'counterNear' | 'counterAt' | 'counterOverLive' | null {
  return level === 'near'
    ? 'counterNear'
    : level === 'at'
      ? 'counterAt'
      : level === 'over'
        ? 'counterOverLive'
        : null;
}
