/** Ordering (C6): Move up/down posts the full id list for the type (`PUT /owner/<type>/order`). */

export type Dir = 'up' | 'down';

/** The new full order after moving `id` one place; null when it cannot move (edge, unknown id). */
export function moved(ids: readonly string[], id: string, dir: Dir): string[] | null {
  const i = ids.indexOf(id);
  if (i < 0) return null;
  const j = dir === 'up' ? i - 1 : i + 1;
  if (j < 0 || j >= ids.length) return null;
  const next = [...ids];
  [next[i], next[j]] = [next[j] as string, next[i] as string];
  return next;
}

export const direction = (v: string): Dir | null => (v === 'up' || v === 'down' ? v : null);

/** Featured slots 1–3 (projects): which project holds each slot, by `featured` number. */
export function featuredSlots<T extends { id: string; featured?: number | null }>(
  items: readonly T[],
): (T | null)[] {
  return [1, 2, 3].map((n) => items.find((p) => p.featured === n) ?? null);
}

/** Picks from the three slot selects: ids by slot, '' for none; duplicates and unknowns are refused. */
export function featuredPlan(
  picks: readonly string[],
  known: ReadonlySet<string>,
): { ok: true; byProject: Map<string, number> } | { ok: false } {
  const byProject = new Map<string, number>();
  for (const [i, id] of picks.entries()) {
    if (!id) continue;
    if (!known.has(id) || byProject.has(id)) return { ok: false };
    byProject.set(id, i + 1);
  }
  return { ok: true, byProject };
}
