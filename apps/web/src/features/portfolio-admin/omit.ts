/**
 * Omitting a language hides its column (C4) but never discards what was typed: the text is kept
 * in form state and still submitted (the API stores both languages and ignores an omitted one
 * on the public site), so toggling the checkbox off again brings it back.
 */
import type { Values } from './forms.ts';

export type Locale = 'en' | 'vi';
type Kept = Record<string, string>;

/** The language a control belongs to: `titleEn`, `ch.0.challengeVi`, `res.1.en`; null for others. */
export function localeOf(name: string): Locale | null {
  if (name === 'omitEn' || name === 'omitVi') return null;
  const m = /(?:\.|[a-z])(En|Vi|en|vi)$/.exec(name);
  if (!m) return null;
  if (m[1] === 'En' || m[1] === 'en') return /(?:En|\.en)$/.test(name) ? 'en' : null;
  return 'vi';
}

/** Text controls of `locale` in a submitted form: what to keep when that column is hidden. */
export function capture(entries: Iterable<[string, string]>, locale: Locale): Kept {
  const out: Kept = {};
  for (const [name, value] of entries) if (localeOf(name) === locale) out[name] = value;
  return out;
}

/** The value a hidden or re-shown field starts with: what was kept, else what the form had. */
export const valueOf = (kept: Kept, v: Values, name: string): string => kept[name] ?? v[name] ?? '';

/** Toggle `locale` omitted: capture its text on the way off the page; nothing is dropped on the way back. */
export function toggle(
  kept: Kept,
  entries: Iterable<[string, string]>,
  locale: Locale,
  omitted: boolean,
): Kept {
  return omitted ? { ...kept, ...capture(entries, locale) } : kept;
}

/** Address prefixes (`[en, vi]`) of the languages an item shows; an omitted one has no URL. */
export function shownPrefixes(
  prefixes: readonly string[] | undefined,
  omit: { en: boolean; vi: boolean },
): string[] | undefined {
  return prefixes?.filter((_, i) => !(i === 0 ? omit.en : omit.vi));
}
