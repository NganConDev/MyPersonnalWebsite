'use server';

import { revalidatePath } from 'next/cache';
import { redirect } from 'next/navigation';

import { resolveIntent } from '../admin/publish';
import { safeReturnPath } from '../admin/table';
import { forward } from '../workspace/forward';
import { apiBase, field, incomingNow, workspaceCopy } from '../workspace/server';
import { zoned } from '../workspace/time';
import {
  type EditState,
  type Notice,
  type Op,
  type Step,
  backTo,
  collectionPath,
  encodeProblems,
  encodeUsedBy,
  intentOf,
  isSingleton,
  itemPath,
  opMethod,
  opPath,
  planSteps,
  stepBody,
} from './flow';
import { bodyOf, projectWithFeatured, valuesFromForm, type Values } from './forms';
import { type Outcome, classify, transitionOutcome } from './problems';
import { direction, featuredPlan, moved } from './reorder';
import { localToUtc } from './schedule';
import { PORTFOLIO, type Kind, editorHref, itemId, listKind, listPageHref } from './types';
import type { Item, Project, Resume } from './wire';

type Target = { kind: Kind; id: string | null };

/** `kind` is a list route segment or a singleton; `id` a UUID, or empty for new and singletons. */
function targetOf(form: FormData): Target | null {
  const raw = field(form, 'kind', 20);
  const singleton = raw === 'profile' || raw === 'contact';
  const lk = listKind(raw);
  const kind: Kind | null = singleton ? raw : lk;
  if (!kind) return null;
  if (singleton) return { kind, id: null };
  const id = field(form, 'id', 40);
  if (id === '' || id === 'new') return { kind, id: null };
  const ok = itemId(id);
  return ok ? { kind, id: ok } : null;
}

const pathOf = (t: Target, id?: string | null): string =>
  isSingleton(t.kind)
    ? `${PORTFOLIO}/${t.kind}`
    : id
      ? editorHref(t.kind, id)
      : `${PORTFOLIO}/${listKind(t.kind) ?? ''}`;

const num = (s: string) => {
  const n = Number(s);
  return Number.isInteger(n) && n >= 0 && n < 2_000_000_000 ? n : 0;
};

async function api(
  method: 'GET' | 'POST' | 'PUT' | 'DELETE',
  path: string,
  csrf: string,
  body?: unknown,
) {
  return forward(apiBase(), method, path, await incomingNow(), { body, csrfToken: csrf });
}

/** Where a failed answer that is not field-level goes: the session, or "gone". */
function guard(o: Outcome, list: string): void {
  if (o.kind === 'expired') redirect('/workspace/sign-in?m=expired');
  if (o.kind === 'gone') redirect(`${list}?m=gone`);
}

const noticeFor = (o: Outcome): Notice =>
  o.kind === 'conflict'
    ? 'conflict'
    : o.kind === 'invalidTransition'
      ? 'invalid-transition'
      : o.kind === 'unavailable'
        ? 'unavailable'
        : 'failed';

/** Reads `updatedAt` of the item as it is now, for "changed elsewhere at …". */
async function changedAt(path: string, csrf: string): Promise<string> {
  const r = await api('GET', path, csrf);
  const b = r.body as { updatedAt?: unknown } | null;
  return typeof b?.updatedAt === 'string' ? b.updatedAt : new Date().toISOString();
}

function failure(o: Outcome, key: number, values: Values, version: number): EditState {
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

/**
 * Saves the editor (`POST` to create, `PUT` to update) and then performs the transition the
 * pressed button asked for. The CSRF token is the form's own `csrf` field (004 review F2).
 * A refusal returns what the owner typed, so nothing is lost to a conflict or a validation error.
 */
export async function saveItem(_prev: EditState, form: FormData): Promise<EditState> {
  const key = Date.now();
  const t = targetOf(form);
  if (!t) redirect(`${PORTFOLIO}?m=gone`);
  const csrf = field(form, 'csrf', 64);
  const values: Values = valuesFromForm(form.entries());
  const version = num(field(form, 'version', 12));
  const built = bodyOf(t.kind, values, version);
  if (!built.ok) {
    return {
      status: 'invalid',
      key,
      values,
      version,
      inline: Object.fromEntries(built.errors.map((e) => [e.id, e.code])),
    };
  }
  const list = isSingleton(t.kind) ? PORTFOLIO : listPageHref(t.kind);
  const saved = t.id
    ? await api('PUT', itemPath(t.kind, t.id), csrf, built.body)
    : isSingleton(t.kind)
      ? await api('PUT', itemPath(t.kind, ''), csrf, built.body)
      : await api('POST', collectionPath(t.kind), csrf, built.body);
  const out = classify(saved);
  guard(out, list);
  if (out.kind === 'conflict' && t.id) {
    return {
      status: 'conflict',
      key,
      values,
      version,
      changedAt: await changedAt(itemPath(t.kind, t.id), csrf),
    };
  }
  if (out.kind !== 'ok') return failure(out, key, values, version);

  const item = out.body as Item & { id?: string };
  const id = isSingleton(t.kind) ? null : (item.id ?? t.id);
  let current = item.version;

  // The pressed button: save, or save and then publish / schedule / update / restore.
  const intent = intentOf(field(form, 'intent', 24));
  const { zone, lang } = await workspaceCopy();
  const at =
    field(form, 'date', 10) && field(form, 'time', 5)
      ? localToUtc(field(form, 'date', 10), field(form, 'time', 5), zone)
      : null;
  const visibility = field(form, 'visibility', 10) === 'public' ? 'public' : 'private';
  const plan = planSteps(
    {
      intent,
      when: field(form, 'when', 10) || null,
      stored: { state: item.state, visibility: item.visibility, scheduledAt: item.scheduledAt },
      visibility,
      at,
      alsoPublishMedia: field(form, 'publishMedia', 2) === '1',
      singleton: isSingleton(t.kind),
    },
    Date.now(),
  );
  if ('refused' in plan) {
    return {
      status: plan.refused === 'needTime' ? 'need-time' : 'past-time',
      key,
      values,
      version: current,
    };
  }
  let last: Step | null = null;
  for (const step of plan.steps) {
    const r = await api(
      opMethod(step.op),
      transitionPath(t, id, step.op),
      csrf,
      stepBody(step, current),
    );
    const o = transitionOutcome(r);
    guard(o, list);
    if (o.kind !== 'ok') return failure(o, key, values, current);
    current = (o.body as { version?: number } | null)?.version ?? current + 1;
    last = step;
  }

  const here = pathOf(t, id);
  revalidatePath(PORTFOLIO, 'layout');
  if (last) {
    const n: Notice =
      last.op === 'publish'
        ? visibility === 'public'
          ? 'published'
          : 'published-private'
        : last.op === 'schedule'
          ? 'scheduled'
          : last.op === 'restore'
            ? 'restored'
            : 'saved';
    redirect(backTo(here, n));
  }
  if (!t.id && !isSingleton(t.kind)) redirect(backTo(here, 'created'));
  // "Save draft" in the leave bar means save, then go: only to a workspace path (F8).
  const next = safeReturnPath(field(form, 'next', 700), '');
  if (next) redirect(next);
  const z = zoned(new Date(), zone, lang, { timeOnly: true });
  return {
    status: 'saved',
    key,
    values,
    version: current,
    savedAt: z ? `${z.text} ${z.label}` : undefined,
  };
}

const transitionPath = (t: Target, id: string | null, op: Op) => opPath(t.kind, id ?? '', op);

/** Unpublish, archive, cancel a schedule or delete: plain form posts confirmed in place. */
export async function lifecycle(form: FormData): Promise<void> {
  const t = targetOf(form);
  if (!t) redirect(`${PORTFOLIO}?m=gone`);
  const csrf = field(form, 'csrf', 64);
  const intent = intentOf(field(form, 'intent', 24));
  const version = num(field(form, 'version', 12));
  const list = isSingleton(t.kind) ? PORTFOLIO : listPageHref(t.kind);
  const here = pathOf(t, t.id);
  if (!t.id && !isSingleton(t.kind)) redirect(`${PORTFOLIO}?m=gone`);

  if (intent === 'delete' && !isSingleton(t.kind) && t.id) {
    const out = classify(await api('DELETE', itemPath(t.kind, t.id), csrf));
    guard(out, list);
    if (out.kind === 'ok') {
      revalidatePath(PORTFOLIO, 'layout');
      redirect(backTo(list, 'deleted'));
    }
    if (out.kind === 'inUse') redirect(backTo(here, 'in-use', { u: encodeUsedBy(out.usedBy) }));
    redirect(backTo(here, noticeFor(out)));
  }
  const op: Op | null =
    intent === 'unpublish'
      ? 'unpublish'
      : intent === 'archive'
        ? 'archive'
        : intent === 'cancelSchedule'
          ? 'cancel-schedule'
          : null;
  if (!op) redirect(backTo(here, 'failed'));
  const r = await api('POST', transitionPath(t, t.id, op), csrf, { version });
  const out = transitionOutcome(r);
  guard(out, list);
  if (out.kind === 'ok') {
    revalidatePath(PORTFOLIO, 'layout');
    redirect(
      backTo(
        here,
        op === 'unpublish' ? 'unpublished' : op === 'archive' ? 'archived' : 'cancelled',
      ),
    );
  }
  redirect(backTo(here, noticeFor(out)));
}

/** Move up / Move down: the full new order goes to `PUT /owner/<type>/order` (C6). */
export async function moveItem(kindRaw: string, form: FormData): Promise<void> {
  const kind = listKind(kindRaw);
  if (!kind) redirect(`${PORTFOLIO}?m=gone`);
  const csrf = field(form, 'csrf', 64);
  const id = itemId(field(form, 'id', 40));
  const dir = direction(field(form, 'direction', 6));
  const list = listPageHref(kind);
  if (!id || !dir) redirect(backTo(list, 'failed'));
  const r = await api('GET', collectionPath(kind), csrf);
  const o = classify(r);
  guard(o, list);
  if (o.kind !== 'ok' || !Array.isArray(o.body)) redirect(backTo(list, noticeFor(o)));
  const ids = (o.body as { id: string; position: number }[])
    .slice()
    .sort((a, b) => a.position - b.position)
    .map((i) => i.id);
  const next = moved(ids, id, dir);
  if (!next) redirect(list);
  const put = classify(await api('PUT', `${collectionPath(kind)}/order`, csrf, { ids: next }));
  guard(put, list);
  if (put.kind !== 'ok') redirect(backTo(list, noticeFor(put)));
  revalidatePath(PORTFOLIO, 'layout');
  redirect(`${list}?moved=${id}&dir=${dir}`);
}

/** The three featured slots: each changed project is saved whole with its new `featured`. */
export async function saveFeatured(form: FormData): Promise<void> {
  const csrf = field(form, 'csrf', 64);
  const list = `${PORTFOLIO}/projects`;
  const r = classify(await api('GET', '/owner/projects', csrf));
  guard(r, list);
  if (r.kind !== 'ok' || !Array.isArray(r.body)) redirect(backTo(list, noticeFor(r)));
  const projects = r.body as Project[];
  const picks = [1, 2, 3].map((n) => field(form, `slot${n}`, 40));
  const plan = featuredPlan(picks, new Set(projects.map((p) => p.id)));
  if (!plan.ok) redirect(backTo(list, 'featured-invalid'));
  const changes = projects
    .map((p) => ({ p, to: plan.byProject.get(p.id) ?? null }))
    .filter(({ p, to }) => (p.featured ?? null) !== to);
  // Clear first, then assign, so a number is free before it is taken (swaps are the API's job).
  changes.sort((a, b) => Number(a.to !== null) - Number(b.to !== null));
  for (const { p, to } of changes) {
    const body = projectWithFeatured(p, to);
    if (!body) redirect(backTo(list, 'failed'));
    const o = classify(await api('PUT', `/owner/projects/${p.id}`, csrf, body));
    guard(o, list);
    if (o.kind === 'conflict' || o.kind === 'invalidInput') {
      const n = to ?? 1;
      const again = await api('GET', '/owner/projects', csrf);
      const holder = Array.isArray(again.body)
        ? (again.body as Project[]).find((x) => x.featured === n)
        : undefined;
      const name = holder?.titleEn || holder?.titleVi || holder?.slug || '';
      redirect(backTo(list, 'featured-stale', { n: String(n), name: name.slice(0, 80) }));
    }
    if (o.kind !== 'ok') redirect(backTo(list, noticeFor(o)));
  }
  revalidatePath(PORTFOLIO, 'layout');
  redirect(backTo(list, 'featured-saved'));
}

/** One résumé card: choose the PDF, name the download, then publish and friends. */
export async function resumeAction(form: FormData): Promise<void> {
  const here = `${PORTFOLIO}/resume`;
  const locale = field(form, 'locale', 2);
  if (locale !== 'en' && locale !== 'vi') redirect(backTo(here, 'gone'));
  const csrf = field(form, 'csrf', 64);
  const intent = intentOf(field(form, 'intent', 24));
  const id = itemId(field(form, 'id', 40));
  let version = num(field(form, 'version', 12));
  const direct: Record<string, Op> = { unpublish: 'unpublish', archive: 'archive' };
  if (direct[intent] && id) {
    const o = transitionOutcome(
      await api('POST', opPath('resumes', id, direct[intent] as Op), csrf, { version }),
    );
    guard(o, here);
    revalidatePath(PORTFOLIO, 'layout');
    redirect(
      backTo(
        here,
        o.kind === 'ok' ? (intent === 'archive' ? 'archived' : 'unpublished') : noticeFor(o),
      ),
    );
  }
  const mediaId = itemId(field(form, 'mediaId', 40));
  let resume: Resume | null = null;
  if (mediaId) {
    const out = classify(
      await api('PUT', `/owner/resumes/${locale}`, csrf, {
        version,
        mediaId,
        filename: field(form, 'filename', 120).trim() || `resume-${locale}.pdf`,
        updatedOn: field(form, 'updatedOn', 10) || new Date().toISOString().slice(0, 10),
      }),
    );
    guard(out, here);
    if (out.kind === 'publishInvalid' || out.kind === 'invalidInput')
      redirect(backTo(here, 'refused', { p: encodeProblems(out.problems) }));
    if (out.kind !== 'ok') redirect(backTo(here, noticeFor(out)));
    resume = out.body as Resume;
    version = resume.version;
  } else if (intent !== 'save' && !id) {
    redirect(backTo(here, 'failed'));
  }
  const rid = resume?.id ?? id;
  const visibility = field(form, 'visibility', 10) === 'public' ? 'public' : 'private';
  const stored = resume ?? ({ state: 'draft', visibility } as Resume);
  const plan = planSteps(
    {
      intent: resolveIntent(intent, null),
      when: 'now',
      stored: {
        state: stored.state,
        visibility: stored.visibility,
        scheduledAt: stored.scheduledAt,
      },
      visibility,
      at: null,
      alsoPublishMedia: true,
      singleton: true,
    },
    Date.now(),
  );
  if (rid && 'steps' in plan) {
    for (const step of plan.steps) {
      const o = transitionOutcome(
        await api(
          opMethod(step.op),
          opPath('resumes', rid, step.op),
          csrf,
          stepBody(step, version),
        ),
      );
      guard(o, here);
      if (o.kind === 'publishInvalid' || o.kind === 'invalidInput')
        redirect(backTo(here, 'refused', { p: encodeProblems(o.problems) }));
      if (o.kind !== 'ok') redirect(backTo(here, noticeFor(o)));
      version = (o.body as { version?: number } | null)?.version ?? version + 1;
    }
    revalidatePath(PORTFOLIO, 'layout');
    redirect(backTo(here, plan.steps.length ? 'published' : 'resume-saved'));
  }
  revalidatePath(PORTFOLIO, 'layout');
  redirect(backTo(here, 'resume-saved'));
}
