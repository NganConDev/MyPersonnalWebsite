/**
 * Security activity (US7): validates the API page and builds the pager links. Pure, so tested.
 */
import { EVENT_TYPES, type EventType } from '../locales/events.ts';

export type EventItem = {
  id: string;
  occurredAt: string;
  type: EventType;
  outcome: 'success' | 'failure' | 'info';
  browser?: string;
  source?: string;
};
export type EventPage = { items: EventItem[]; nextCursor?: string; prevCursor?: string };

const CURSOR = /^\d{1,19}\.\d{1,19}$/;
const str = (v: unknown) => typeof v === 'string';

/** The API page, or null when anything in it is not what the contract says. */
export function eventPage(body: unknown): EventPage | null {
  if (!body || typeof body !== 'object') return null;
  const b = body as Record<string, unknown>;
  if (!Array.isArray(b.items)) return null;
  for (const c of [b.nextCursor, b.prevCursor])
    if (c !== undefined && !(str(c) && CURSOR.test(c as string))) return null;
  const items: EventItem[] = [];
  for (const raw of b.items) {
    if (!raw || typeof raw !== 'object') return null;
    const e = raw as Record<string, unknown>;
    if (!str(e.id) || !str(e.occurredAt) || Number.isNaN(Date.parse(e.occurredAt as string)))
      return null;
    if (!(EVENT_TYPES as readonly unknown[]).includes(e.type)) return null;
    if (e.outcome !== 'success' && e.outcome !== 'failure' && e.outcome !== 'info') return null;
    if ((e.browser !== undefined && !str(e.browser)) || (e.source !== undefined && !str(e.source)))
      return null;
    items.push({
      id: e.id as string,
      occurredAt: e.occurredAt as string,
      type: e.type as EventType,
      outcome: e.outcome,
      browser: e.browser as string | undefined,
      source: e.source as string | undefined,
    });
  }
  return {
    items,
    nextCursor: b.nextCursor as string | undefined,
    prevCursor: b.prevCursor as string | undefined,
  };
}

/** The query forwarded to the API: only a well-formed `before` or `after` survives. */
export function eventsQuery(sp: Record<string, string | string[] | undefined>): string {
  const before = typeof sp.before === 'string' && CURSOR.test(sp.before) ? sp.before : null;
  const after = typeof sp.after === 'string' && CURSOR.test(sp.after) ? sp.after : null;
  if (before) return `?limit=25&before=${before}`;
  if (after) return `?limit=25&after=${after}`;
  return '?limit=25';
}

/** "5 minutes ago", "yesterday" (UX, §5.5). */
export function relative(iso: string, now: number, lang: 'en' | 'vi'): string {
  const s = Math.round((Date.parse(iso) - now) / 1000);
  const f = new Intl.RelativeTimeFormat(lang, { numeric: 'auto' });
  const a = Math.abs(s);
  if (a < 60) return f.format(s, 'second');
  if (a < 3600) return f.format(Math.round(s / 60), 'minute');
  if (a < 86400) return f.format(Math.round(s / 3600), 'hour');
  return f.format(Math.round(s / 86400), 'day');
}
