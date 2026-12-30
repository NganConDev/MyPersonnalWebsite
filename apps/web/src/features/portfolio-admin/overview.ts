/** Overview rows (design §5.1): counts as sentences, attention per type. Pure and tested. */
import { fill } from '../admin/copy.ts';
import type { PortfolioCopy } from './copy.ts';
import type { PortfolioOverview } from './wire.ts';

type Count = PortfolioOverview['counts'][number];

/** "5 published · 1 draft · 1 scheduled"; zero parts are dropped; an empty type reads "Nothing yet". */
export function countText(c: Count | undefined, p: PortfolioCopy): string {
  if (!c) return p.cNone;
  const parts = [
    c.published > 0 ? fill(p.cPublished, { n: c.published }) : '',
    c.draft > 0 ? fill(c.draft === 1 ? p.cDraft : p.cDrafts, { n: c.draft }) : '',
    c.scheduled > 0 ? fill(p.cScheduled, { n: c.scheduled }) : '',
    c.archived > 0 ? fill(p.cArchived, { n: c.archived }) : '',
  ].filter(Boolean);
  return parts.length ? parts.join(' · ') : p.cNone;
}

export const total = (c: Count | undefined): number =>
  c ? c.published + c.draft + c.scheduled + c.archived : 0;

/** Attention items of one type (`projects`, `experiences`, …). */
export function attentionOf(o: PortfolioOverview, type: string) {
  return o.attention.filter((a) => a.type === type);
}

/** The portfolio is empty when no type has any item (fresh database before import). */
export function isEmpty(o: PortfolioOverview): boolean {
  return o.counts.every((c) => total(c) === 0);
}
