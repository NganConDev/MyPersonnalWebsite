'use client';

import { type ReactNode, useActionState, useEffect, useState } from 'react';

import { ConflictBanner } from '../../admin/components/ConflictBanner';
import { PublishPanel } from '../../admin/components/PublishPanel';
import { OfflineState } from '../../admin/components/States';
import { UnsavedGuard } from '../../admin/components/UnsavedGuard';
import { type AdminCopy, type Lang, fill } from '../../admin/copy';
import type { ItemState, Visibility } from '../../admin/status';
import { Alert } from '../../workspace/components/Alert';
import { lifecycle, saveItem } from '../actions';
import type { PortfolioCopy } from '../copy';
import type { EditState } from '../flow';
import type { Values } from '../forms';
import { inlineErrors, summaryProblems } from '../summary';
import { isSingleton } from '../flow';
import { shownPrefixes, toggle, type Locale } from '../omit';
import type { Kind } from '../types';
import type { FieldProblem } from '../wire';
import { KindFields, type Pickers, type Related } from './Fields';

const FORM_ID = 'pf-form';

export type EditorModel = {
  kind: Kind;
  id: string | null;
  version: number;
  state: ItemState;
  visibility: Visibility;
  at: string | null;
  scheduledAt: string | null;
  initial: Values;
  csrf: string;
  lang: Lang;
  zone: string;
  hasZone: boolean;
  scheduleDefault: { date: string; time: string };
  /** `/workspace/portfolio/...` of this editor, for "Reload latest". */
  here: string;
  slugPrefix?: string;
  slugPrefixes?: string[];
  earlierSlugs?: string[];
  publicHref?: string;
  previewHref?: string;
  /** Stored problems of a failed schedule or an import (shown like a refusal until the next save). */
  attention: FieldProblem[];
  related: Related;
  pickers: Pickers;
  /** Resolved server-side: the page's own title for the heading. */
  singleton: boolean;
};

const MESSAGE: Partial<Record<EditState['status'], keyof PortfolioCopy>> = {
  failed: 'nFailed',
  unavailable: 'nUnavailable',
  forbidden: 'nForbidden',
  rate: 'nRate',
  invalid: 'nInvalid',
  'need-time': 'nNeedTime',
};

/**
 * §5.3 editor: the form column plus the publish panel (DOM order: form, then panel), the
 * action bar and the unsaved-changes guard. One form posts everything; the server saves first
 * and then performs the pressed transition (saveItem). A refusal returns the owner's text, so
 * nothing is lost to a conflict or a validation error.
 */
export function ItemEditor({
  m,
  t,
  p,
  children,
}: {
  m: EditorModel;
  t: AdminCopy;
  p: PortfolioCopy;
  /** Server-rendered notices above the form. */
  children?: ReactNode;
}) {
  const [state, action] = useActionState<EditState, FormData>(saveItem, { status: 'idle', key: 0 });
  const v = state.values ?? m.initial;
  const version = Math.max(state.version ?? 0, m.version);
  const [omit, setOmit] = useState({ en: v.omitEn === '1', vi: v.omitVi === '1' });
  const [kept, setKept] = useState<Record<string, string>>({});
  // Hiding a language keeps its text (it is still saved); showing it again restores it.
  const flip = (locale: Locale, on: boolean) => {
    if (on) {
      const form = document.getElementById(FORM_ID) as HTMLFormElement | null;
      const entries = form
        ? [...new FormData(form).entries()].filter(
            (e): e is [string, string] => typeof e[1] === 'string',
          )
        : [];
      setKept((k) => toggle(k, entries, locale, true));
    }
    setOmit((o) => ({ ...o, [locale]: on }));
  };

  // React resets the form after an action and the guard then reads "clean"; a refused save keeps
  // the owner's text, so mark the form unsaved again once the reset has passed.
  useEffect(() => {
    if (!['conflict', 'invalid', 'failed', 'refused', 'unavailable'].includes(state.status)) return;
    const timer = setTimeout(
      () => document.getElementById(FORM_ID)?.dispatchEvent(new Event('input', { bubbles: true })),
      100,
    );
    return () => clearTimeout(timer);
  }, [state.key, state.status]);

  const refused = state.status === 'refused' ? (state.problems ?? []) : null;
  const shown = refused ?? (state.status === 'idle' ? m.attention : []);
  const panelProblems = summaryProblems(shown, t, p);
  const inline: Record<string, string> = {
    ...inlineErrors(
      (state.status === 'refused' || state.status === 'invalid' ? state.problems : undefined) ??
        (state.status === 'idle' ? m.attention : []),
      t,
      p,
    ),
  };
  for (const [id, code] of Object.entries(state.inline ?? {})) {
    inline[`pf-${id}`] = code === 'month' ? p.monthInvalid : p.fieldRequired;
  }
  const messageKey = MESSAGE[state.status];
  const heading = (
    <fieldset className="pf-langs">
      <legend>{p.langsHeading}</legend>
      <label className="adm-check">
        <input
          type="checkbox"
          name="omitEn"
          value="1"
          defaultChecked={omit.en}
          disabled={omit.vi}
          onChange={(e) => flip('en', e.target.checked)}
        />
        <span>{p.omitEn}</span>
      </label>
      <label className="adm-check">
        <input
          type="checkbox"
          name="omitVi"
          value="1"
          defaultChecked={omit.vi}
          disabled={omit.en}
          onChange={(e) => flip('vi', e.target.checked)}
        />
        <span>{p.omitVi}</span>
      </label>
      {(omit.en || omit.vi) && <p className="ws-hint">{p.omitBothHint}</p>}
    </fieldset>
  );
  const singleton = isSingleton(m.kind);
  const actions = {
    main: lifecycle,
    ...(m.id || singleton
      ? {
          unpublish: lifecycle,
          ...(singleton
            ? {}
            : { archive: lifecycle, delete: lifecycle, cancelSchedule: lifecycle }),
        }
      : {}),
  };
  return (
    <>
      {state.status === 'conflict' && state.changedAt && (
        <ConflictBanner
          t={t}
          changedAt={state.changedAt}
          zone={m.zone}
          lang={m.lang}
          reloadHref={m.here}
          formId={FORM_ID}
        />
      )}
      {state.status === 'unavailable' && <OfflineState t={t} />}
      {messageKey && state.status !== 'unavailable' && <Alert kind="error">{p[messageKey]}</Alert>}
      {state.status === 'invalid-transition' && (
        <Alert kind="error">{fill(p.nInvalidTransition, { state: state.state ?? '' })}</Alert>
      )}
      {children}
      <div className="adm-editor">
        <form id={FORM_ID} className="pf-form" action={action}>
          {/* Keyed inner wrapper: the guard keeps its listeners on the form itself. */}
          <div key={`f-${state.key}`} className="pf-fields">
            {heading}
            <KindFields
              kind={m.kind}
              v={v}
              err={inline}
              omit={omit}
              kept={kept}
              t={t}
              p={p}
              csrf={m.csrf}
              related={m.related}
              pickers={m.pickers}
            />
          </div>
        </form>
        <PublishPanel
          key={`p-${state.key}`}
          t={t}
          lang={m.lang}
          zone={m.zone}
          csrf={m.csrf}
          hidden={{ kind: m.kind, id: m.id ?? '', version: String(version) }}
          state={m.state}
          // The status shows what the server stores; only the radios keep the owner's pending choice.
          visibility={m.visibility}
          visibilityChoice={(v.visibility as Visibility) || m.visibility}
          actions={actions}
          compact={singleton}
          slug={m.kind === 'projects' ? (v.slug ?? '') : undefined}
          slugPrefix={m.slugPrefix}
          // Only the languages the project actually has (an omitted one has no public address).
          slugPrefixes={shownPrefixes(m.slugPrefixes, omit)}
          initialSlug={m.kind === 'projects' ? (m.initial.slug ?? '') : undefined}
          earlierSlugs={m.earlierSlugs}
          at={m.at}
          scheduledFor={m.scheduledAt}
          scheduleDefault={m.scheduleDefault}
          hasZone={m.hasZone}
          pastTime={state.status === 'past-time'}
          publicHref={m.publicHref}
          previewHref={m.previewHref}
          problems={panelProblems}
          editorFormId={FORM_ID}
          idBase="pf-panel"
        />
      </div>
      <UnsavedGuard
        formId={FORM_ID}
        t={t}
        saveLabel={singleton ? p.saveProfile : undefined}
        savedAt={state.savedAt}
        resultKey={String(state.key)}
      />
    </>
  );
}
