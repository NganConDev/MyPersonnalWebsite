/**
 * Security activity (US7): validates the API page and builds the pager links. Pure, so tested.
 */
import {
  CONTENT_KINDS,
  CONTENT_TYPES,
  EVENT_TYPES,
  type ContentKindName,
  type EventType,
} from '../locales/events.ts';

export type EventItem = {
  id: string;
  occurredAt: string;
  type: EventType;
  outcome: 'success' | 'failure' | 'info';
  browser?: string;
  source?: string;
  /**
   * What a content event is about. `title` is the item's current title, looked up when the page is
   * built; absent means the row is gone ("Deleted <kind>"). Backend contract: see T040.
   */
  subject?: { kind: ContentKindName; title?: string };
};
export type EventPage = { items: EventItem[]; nextCursor?: string; prevCursor?: string };

const CURSOR = /^\d{1,19}\.\d{1,19}$/;
const str = (v: unknown) => typeof v === 'string';
const KIND = (v: unknown): v is ContentKindName =>
  (CONTENT_KINDS as readonly unknown[]).includes(v);

/** `subject` of the page item, else the `kind` the event's `details` names (R11). */
function subjectOf(e: Record<string, unknown>): EventItem['subject'] | null | undefined {
  const s = e.subject;
  if (s !== undefined && s !== null) {
    if (typeof s !== 'object') return null;
    const o = s as Record<string, unknown>;
    if (!KIND(o.kind)) return null;
    if (
      o.title !== undefined &&
      o.title !== null &&
      !(str(o.title) && (o.title as string).length <= 300)
    )
      return null;
    return {
      kind: o.kind,
      ...(str(o.title) && (o.title as string).trim() && { title: (o.title as string).trim() }),
    };
  }
  const d = e.details;
  if (d && typeof d === 'object' && KIND((d as Record<string, unknown>).kind))
    return { kind: (d as { kind: ContentKindName }).kind };
  return undefined;
}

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
    const subject = subjectOf(e);
    if (subject === null) return null;
    items.push({
      id: e.id as string,
      occurredAt: e.occurredAt as string,
      type: e.type as EventType,
      outcome: e.outcome,
      browser: e.browser as string | undefined,
      source: e.source as string | undefined,
      ...(subject && { subject }),
    });
  }
  return {
    items,
    nextCursor: b.nextCursor as string | undefined,
    prevCursor: b.prevCursor as string | undefined,
  };
}

export type Group = 'all' | 'content';
export const groupOf = (sp: Record<string, string | string[] | undefined>): Group =>
  sp.group === 'content' ? 'content' : 'all';

/**
 * The query forwarded to the API: only a well-formed `before` or `after`, and the `group` filter.
 * Backend contract (T040): `group=content` limits the page, and its cursors, to content events.
 */
export function eventsQuery(sp: Record<string, string | string[] | undefined>): string {
  const before = typeof sp.before === 'string' && CURSOR.test(sp.before) ? sp.before : null;
  const after = typeof sp.after === 'string' && CURSOR.test(sp.after) ? sp.after : null;
  const group = groupOf(sp) === 'content' ? '&group=content' : '';
  if (before) return `?limit=25&before=${before}${group}`;
  if (after) return `?limit=25&after=${after}${group}`;
  return `?limit=25${group}`;
}

/** The page as the filter shows it: also guards against an API that has not learned `group` yet. */
export const inGroup = (items: EventItem[], group: Group): EventItem[] =>
  group === 'content' ? items.filter((e) => CONTENT_TYPES.includes(e.type)) : items;

/** Pager and filter links keep the group. */
export const pageHref = (
  base: string,
  params: Record<string, string | undefined>,
  group: Group,
) => {
  const q = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) if (v) q.set(k, v);
  if (group === 'content') q.set('group', 'content');
  const s = q.toString();
  return s ? `${base}?${s}` : base;
};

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
