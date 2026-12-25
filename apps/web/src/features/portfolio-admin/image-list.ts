/** Case-study image lists (screenshots, architecture diagrams): ordered asset ids (images only). */
import { itemId } from './types.ts';

export const IMAGE_MAX = 20;

export const parseIds = (csv: string | undefined): string[] =>
  (csv ?? '')
    .split(',')
    .map((s) => itemId(s.trim()))
    .filter((s): s is string => !!s);

/** Adding appends; an id already in the list or past the cap is ignored. */
export function addId(ids: readonly string[], id: string): string[] {
  const ok = itemId(id);
  return !ok || ids.includes(ok) || ids.length >= IMAGE_MAX ? [...ids] : [...ids, ok];
}

export const removeId = (ids: readonly string[], id: string): string[] =>
  ids.filter((x) => x !== id);

export const toCsv = (ids: readonly string[]): string => ids.join(',');

/** The picker fields a case-study list owns, for `parsePicked`'s allow-list. */
export const ADD_FIELDS = { screenshots: 'addScreenshot', diagrams: 'addDiagram' } as const;
export const PICKABLE = ['portraitId', 'shareImageId', ...Object.values(ADD_FIELDS)] as const;
