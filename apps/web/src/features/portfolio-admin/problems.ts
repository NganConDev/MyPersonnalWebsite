/**
 * Reading the API's answer (contracts/cms-api.md "Problem types added"). Decisions go by the
 * problem `type` fragment (or `code`), never by status alone: the backend is moving
 * 400 → 409 invalid-transition and slug-taken → 422 invalid-input, and both must keep working.
 */
import type { Forwarded } from '../workspace/forward-core.ts';
import type { FieldProblem, UsedBy } from './wire.ts';

export type Outcome =
  | { kind: 'ok'; body: unknown }
  | { kind: 'expired' }
  | { kind: 'forbidden' }
  | { kind: 'gone' }
  | { kind: 'conflict'; currentVersion?: number }
  | { kind: 'publishInvalid'; problems: FieldProblem[] }
  | { kind: 'invalidInput'; problems: FieldProblem[] }
  | { kind: 'invalidTransition'; state?: string }
  | { kind: 'inUse'; usedBy: UsedBy[] }
  | { kind: 'bad' }
  | { kind: 'rate' }
  | { kind: 'unavailable' }
  | { kind: 'failed' };

const isObj = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object';
const str = (v: unknown): v is string => typeof v === 'string';

export function parseProblems(v: unknown): FieldProblem[] {
  if (!Array.isArray(v)) return [];
  const out: FieldProblem[] = [];
  for (const p of v) {
    if (!isObj(p) || !str(p.field) || !str(p.code)) continue;
    out.push({
      field: p.field.slice(0, 200),
      locale: p.locale === 'en' || p.locale === 'vi' ? p.locale : null,
      code: p.code.slice(0, 80),
      message: str(p.message) ? p.message.slice(0, 300) : '',
    });
  }
  return out;
}

export function parseUsedBy(v: unknown): UsedBy[] {
  if (!Array.isArray(v)) return [];
  return v
    .filter((u): u is Record<string, unknown> => isObj(u) && str(u.id) && str(u.kind))
    .slice(0, 20)
    .map((u) => ({
      id: String(u.id).slice(0, 64),
      kind: String(u.kind).slice(0, 40),
      title: str(u.title) ? u.title.slice(0, 120) : '',
    }));
}

/** `about:blank#in-use` or code `in_use` → `in-use`. */
export function problemKind(body: unknown): string {
  if (!isObj(body)) return '';
  const t = str(body.type) ? (body.type.split('#')[1] ?? '') : '';
  const raw = t || (str(body.code) ? body.code : '');
  return raw.replace(/_/g, '-');
}

export function classify(r: Forwarded): Outcome {
  if (r.unavailable || r.status === 0) return { kind: 'unavailable' };
  if (r.status >= 200 && r.status < 300) return { kind: 'ok', body: r.body };
  if (r.status === 401) return { kind: 'expired' };
  if (r.status === 403) return { kind: 'forbidden' };
  if (r.status === 429) return { kind: 'rate' };
  if (r.status === 404) return { kind: 'gone' };
  const b = isObj(r.body) ? r.body : {};
  const kind = problemKind(b);
  switch (kind) {
    case 'content-changed-elsewhere':
      return {
        kind: 'conflict',
        currentVersion: typeof b.currentVersion === 'number' ? b.currentVersion : undefined,
      };
    case 'publish-invalid':
      return { kind: 'publishInvalid', problems: parseProblems(b.problems) };
    case 'invalid-input':
      return { kind: 'invalidInput', problems: parseProblems(b.problems) };
    case 'in-use':
      return { kind: 'inUse', usedBy: parseUsedBy(b.usedBy) };
    case 'invalid-transition':
      return { kind: 'invalidTransition', state: str(b.state) ? b.state : undefined };
  }
  // No usable type: fall back on the shape of the answer.
  if (r.status === 409) {
    if (typeof b.currentVersion === 'number')
      return { kind: 'conflict', currentVersion: b.currentVersion };
    if (Array.isArray(b.usedBy)) return { kind: 'inUse', usedBy: parseUsedBy(b.usedBy) };
    return { kind: 'invalidTransition' };
  }
  if (r.status === 422) {
    const problems = parseProblems(b.problems);
    return problems.length ? { kind: 'invalidInput', problems } : { kind: 'bad' };
  }
  if (r.status === 400) return { kind: 'bad' };
  return { kind: 'failed' };
}

/** A transition answered 400 on the old backend; it means "not allowed from this state". */
export function transitionOutcome(r: Forwarded): Outcome {
  const o = classify(r);
  return o.kind === 'bad' && r.status === 400 ? { kind: 'invalidTransition' } : o;
}

/** The DOM id a problem's field carries in the editor (the link target of the summary). */
export function fieldDomId(field: string, locale?: string | null): string {
  const base =
    'pf-' +
    field
      // Context paragraphs share one bilingual textarea per language.
      .replace(/^caseStudy\.(context|architecture\.text)\[\d+\]$/, 'caseStudy.$1')
      .replace(/\[(\d+)\]/g, '-$1')
      .replace(/[^A-Za-z0-9-]+/g, '-')
      .replace(/-+/g, '-')
      .replace(/-$/, '');
  return locale === 'en' || locale === 'vi' ? `${base}-${locale}` : base;
}

/** Field name → input name, so an inline error finds its control (`title` + `vi` → `titleVi`). */
export function inputName(field: string, locale?: string | null): string {
  const simple = /^[A-Za-z]+$/.test(field);
  if (!simple) return fieldDomId(field, locale);
  return locale ? `${field}${locale === 'en' ? 'En' : 'Vi'}` : field;
}

/** Inline errors keyed by the control's DOM id (first message wins). */
export function errorsById(problems: FieldProblem[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const p of problems) {
    const id = fieldDomId(p.field, p.locale);
    if (!(id in out)) out[id] = p.message;
  }
  return out;
}

/**
 * Items the owner is told about: ids of stored attention problems, which are `FieldProblem`s or
 * (older rows) arbitrary objects; anything unreadable is dropped.
 */
export const attentionProblems = (v: unknown): FieldProblem[] => parseProblems(v);
