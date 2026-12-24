/**
 * What a form post does, as plain data: which transitions follow a save (`planSteps`), the
 * request paths, and the notices and redirects the answers lead to. Pure, so it is unit-tested;
 * `actions.ts` only performs the plan.
 */
import { resolveIntent } from '../admin/publish.ts';
import type { ItemState, Visibility } from '../admin/status.ts';
import { safeReturnPath } from '../admin/table.ts';
import type { PortfolioCopy } from './copy.ts';
import { type Outcome, parseProblems, parseUsedBy, transitionOutcome } from './problems.ts';
import type { Forwarded } from '../workspace/forward-core.ts';
import { LIST_TYPES, PORTFOLIO, type Kind, type ListKind, type SingletonKind } from './types.ts';
import type { FieldProblem, UsedBy } from './wire.ts';
import type { Values } from './forms.ts';

export const isSingleton = (k: Kind): k is SingletonKind => k === 'profile' || k === 'contact';

export type Op =
  'publish' | 'unpublish' | 'schedule' | 'cancel-schedule' | 'archive' | 'restore' | 'visibility';

/** `/owner/...` path of a transition; singletons have no id. `id` is already validated. */
/** The API's verb for a transition: `visibility` is a `PUT`, every other op a `POST` (cms-api.md). */
export const opMethod = (op: Op): 'PUT' | 'POST' => (op === 'visibility' ? 'PUT' : 'POST');

export function opPath(kind: Kind | 'resumes', id: string, op: Op): string {
  if (kind === 'profile' || kind === 'contact') return `/owner/${kind}/${op}`;
  const api = kind === 'resumes' ? 'resumes' : LIST_TYPES[kind].api;
  return `/owner/${api}/${id}/${op}`;
}

export function itemPath(kind: Kind, id: string): string {
  return isSingleton(kind) ? `/owner/${kind}` : `/owner/${LIST_TYPES[kind].api}/${id}`;
}

export const collectionPath = (kind: ListKind) => `/owner/${LIST_TYPES[kind].api}`;

export type Step =
  | { op: 'publish'; visibility: Visibility; alsoPublishMedia: boolean }
  | { op: 'schedule'; at: string; visibility: Visibility; alsoPublishMedia: boolean }
  | { op: 'cancel-schedule' }
  | { op: 'restore' }
  | { op: 'visibility'; visibility: Visibility };

export type PlanInput = {
  /** The submit button's value (`save`, `publish`, `update`, `restore`, `publishNow`). */
  intent: string;
  /** The `when` radio: now | schedule. */
  when: string | null;
  stored: { state: ItemState; visibility: Visibility; scheduledAt?: string | null };
  visibility: Visibility;
  /** The schedule time already converted to UTC; null when absent or unparseable. */
  at: string | null;
  alsoPublishMedia: boolean;
  singleton: boolean;
};

export type Plan = { steps: Step[] } | { refused: 'needTime' | 'pastTime' };

/** After the save succeeds: the transitions to run, in order. `now` is epoch ms. */
export function planSteps(p: PlanInput, now: number): Plan {
  const intent = p.intent === 'publishNow' ? 'publish' : resolveIntent(p.intent, p.when);
  const media = p.alsoPublishMedia;
  const future = (at: string | null): Plan | null => {
    if (!at) return { refused: 'needTime' };
    return Date.parse(at) <= now ? { refused: 'pastTime' } : null;
  };
  switch (intent) {
    case 'publish':
      if (p.stored.state === 'published' || p.stored.state === 'archived') return { steps: [] };
      return { steps: [{ op: 'publish', visibility: p.visibility, alsoPublishMedia: media }] };
    case 'schedule': {
      if (p.singleton) return { steps: [] };
      const bad = future(p.at);
      if (bad) return bad;
      return {
        steps: [
          { op: 'schedule', at: p.at as string, visibility: p.visibility, alsoPublishMedia: media },
        ],
      };
    }
    case 'restore':
      return { steps: [{ op: 'restore' }] };
    case 'update': {
      const steps: Step[] = [];
      if (p.stored.state === 'scheduled' && p.at && p.at !== normalise(p.stored.scheduledAt)) {
        const bad = future(p.at);
        if (bad) return bad;
        steps.push({ op: 'cancel-schedule' });
        steps.push({ op: 'schedule', at: p.at, visibility: p.visibility, alsoPublishMedia: media });
        return { steps };
      }
      if (p.visibility !== p.stored.visibility)
        steps.push({ op: 'visibility', visibility: p.visibility });
      return { steps };
    }
    default:
      return { steps: [] };
  }
}

const normalise = (iso: string | null | undefined) => {
  const t = iso ? Date.parse(iso) : NaN;
  return Number.isNaN(t) ? null : new Date(t).toISOString();
};

/** The JSON body of one step at the version it must carry. */
export function stepBody(step: Step, version: number): Record<string, unknown> {
  switch (step.op) {
    case 'publish':
      return { version, visibility: step.visibility, alsoPublishMedia: step.alsoPublishMedia };
    case 'schedule':
      return {
        version,
        at: step.at,
        visibility: step.visibility,
        alsoPublishMedia: step.alsoPublishMedia,
      };
    case 'visibility':
      return { version, visibility: step.visibility };
    default:
      return { version };
  }
}

export type EditStatus =
  | 'idle'
  | 'saved'
  | 'invalid'
  | 'conflict'
  | 'refused'
  | 'failed'
  | 'unavailable'
  | 'forbidden'
  | 'rate'
  | 'invalid-transition'
  | 'need-time'
  | 'past-time';

export type EditState = {
  status: EditStatus;
  key: number;
  values?: Values;
  /** The newest version the server confirmed (after a save). */
  version?: number;
  savedAt?: string;
  changedAt?: string;
  /** Publish refusal (summary links) or the field problems of a refused save (inline errors). */
  problems?: FieldProblem[];
  /** Inline errors by control id, from local checks. */
  inline?: Record<string, 'required' | 'month'>;
  state?: string;
};

/** Notices the redirects carry (`?m=`); anything else is ignored. */
const NOTICES = [
  'created',
  'saved',
  'published',
  'published-private',
  'scheduled',
  'unpublished',
  'archived',
  'restored',
  'deleted',
  'cancelled',
  'failed',
  'in-use',
  'invalid-transition',
  'conflict',
  'unavailable',
  'gone',
  'resume-saved',
  'refused',
  'featured-saved',
  'featured-stale',
  'featured-invalid',
] as const;
export type Notice = (typeof NOTICES)[number];
export const notice = (v: string | string[] | undefined): Notice | null =>
  typeof v === 'string' && (NOTICES as readonly string[]).includes(v) ? (v as Notice) : null;

/** `?u=` carries the references of a refused delete (JSON; `URLSearchParams` escapes it). */
export function encodeUsedBy(u: UsedBy[]): string {
  let list = u.slice(0, 8).map((x) => ({ id: x.id, kind: x.kind, title: x.title.slice(0, 60) }));
  while (list.length > 1 && JSON.stringify(list).length > 1200) list = list.slice(0, -1);
  return JSON.stringify(list);
}
/** `?p=` carries the problems of a refused publish through a redirect (bounded, re-validated). */
export function encodeProblems(p: FieldProblem[]): string {
  let list = p.slice(0, 10);
  while (list.length > 1 && JSON.stringify(list).length > 1500) list = list.slice(0, -1);
  return JSON.stringify(list);
}
export function decodeProblems(raw: string | string[] | undefined): FieldProblem[] {
  if (typeof raw !== 'string' || raw.length > 2000) return [];
  try {
    return parseProblems(JSON.parse(raw));
  } catch {
    return [];
  }
}

export function decodeUsedBy(raw: string | string[] | undefined): UsedBy[] {
  if (typeof raw !== 'string' || raw.length > 2000) return [];
  try {
    return parseUsedBy(JSON.parse(raw));
  } catch {
    return [];
  }
}

/** A redirect target on the workspace only (F8); the editor returns to itself. */
export function backTo(path: string, notice: Notice, extra: Record<string, string> = {}): string {
  const q = new URLSearchParams({ m: notice, ...extra });
  return safeReturnPath(`${path}?${q.toString()}`, PORTFOLIO);
}

/** `Values` of the interesting submitted state for the "Saved" status: nothing but the key. */
export const intentOf = (v: string): string => (/^[a-zA-Z]{1,20}$/.test(v) ? v : 'save');

/** The state a refused or failed answer leaves the editor in: the owner's own values are kept. */
export function failureState(o: Outcome, key: number, values: Values, version: number): EditState {
  switch (o.kind) {
    case 'publishInvalid':
      return { status: 'refused', key, values, version, problems: o.problems };
    case 'invalidInput':
      return { status: 'invalid', key, values, version, problems: o.problems };
    case 'invalidTransition':
      return { status: 'invalid-transition', key, values, version, state: o.state };
    case 'unavailable':
    case 'forbidden':
    case 'rate':
      return { status: o.kind, key, values, version };
    default:
      return { status: o.kind === 'bad' ? 'invalid' : 'failed', key, values, version };
  }
}

/** The error banner each failed status shows (every non-success status has one or a summary). */
export const MESSAGE: Partial<Record<EditStatus, keyof PortfolioCopy>> = {
  failed: 'nFailed',
  unavailable: 'nUnavailable',
  forbidden: 'nForbidden',
  rate: 'nRate',
  invalid: 'nInvalid',
  'need-time': 'nNeedTime',
};

/**
 * Performs the transitions after a save, one after another. The first answer that is not a 2xx
 * stops the run and is returned (never swallowed); the version only advances on a confirmed answer.
 */
export async function runSteps(
  steps: readonly Step[],
  version: number,
  send: (step: Step, version: number) => Promise<Forwarded>,
): Promise<
  | { ok: true; version: number; last: Step | null }
  | { ok: false; outcome: Outcome; version: number }
> {
  let current = version;
  let last: Step | null = null;
  for (const step of steps) {
    const outcome = transitionOutcome(await send(step, current));
    if (outcome.kind !== 'ok') return { ok: false, outcome, version: current };
    current = (outcome.body as { version?: number } | null)?.version ?? current + 1;
    last = step;
  }
  return { ok: true, version: current, last };
}
