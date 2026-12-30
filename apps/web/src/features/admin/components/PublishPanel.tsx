import { type ReactNode, useId } from 'react';

import { Icon } from '@/features/design-system/icons';
import type { IconName } from '@/features/design-system/icons/inventory';
import { InlineConfirm } from '@/features/workspace/components/InlineConfirm';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';

import { type AdminCopy, type Lang, fill } from '../copy';
import { withoutReserved } from '../upload';
import { type Lifecycle, type Problem, panelActions, panelVisibility } from '../publish';
import { SlugRedirectNote } from './SlugRedirectNote';
import type { ItemState, Visibility } from '../status';
import { PanelDetails } from './PanelDetails';
import { BadgeView } from './StatusBadge';
import { ValidationSummary } from './ValidationSummary';

export type FormAction = string | ((formData: FormData) => void | Promise<void>);

const LABEL = {
  publish: 'publish',
  schedule: 'schedule',
  update: 'update',
  changeTime: 'changeTime',
  cancelSchedule: 'cancelSchedule',
  unpublish: 'unpublish',
  archive: 'archive',
  restore: 'restore',
  delete: 'delete',
} as const satisfies Record<Lifecycle, keyof AdminCopy>;

const CONFIRM = {
  unpublish: 'confirmUnpublish',
  archive: 'confirmArchive',
  delete: 'confirmDelete',
  cancelSchedule: 'confirmCancelSchedule',
} as const satisfies Partial<Record<Lifecycle, keyof AdminCopy>>;

const ICON: Partial<Record<Lifecycle, IconName>> = {
  publish: 'Publish',
  schedule: 'Scheduled',
  update: 'Save',
  restore: 'Restore',
  archive: 'Archived',
  delete: 'Delete',
  unpublish: 'Draft',
  cancelSchedule: 'Close',
};

/**
 * §6.2 / §5.4: state, visibility, when, slug with its redirect note, dependent media, the
 * validation summary and lifecycle actions. The panel follows the form in DOM order; the main
 * form posts `intent` (+ fields); each destructive action is its own InlineConfirm form. Every
 * form carries the session CSRF token passed in — never fetched here (004 review F2).
 */
export function PublishPanel({
  t,
  lang,
  zone,
  csrf,
  hidden,
  state,
  visibility,
  visibilityChoice,
  actions,
  slug,
  slugPrefix,
  slugPrefixes,
  initialSlug,
  earlierSlugs,
  at,
  scheduledFor,
  scheduleDefault,
  hasZone = true,
  pastTime,
  dependentMedia = 0,
  publicHref,
  previewHref,
  problems = [],
  editorFormId,
  idBase,
  compact = false,
  headingLevel = 2,
  children,
}: {
  t: AdminCopy;
  lang: Lang;
  zone: string;
  csrf: string;
  /** Item id and version etc., posted with every form (for example `{ id, version }`). */
  hidden: Record<string, string>;
  state: ItemState;
  visibility: Visibility;
  /** What the visibility radios show: the owner's pending choice. `visibility` stays the server's. */
  visibilityChoice?: Visibility;
  /** Server Actions (or URLs) for the main form (`save`) and each lifecycle action. */
  actions: { main: FormAction } & Partial<Record<Lifecycle, FormAction>>;
  slug?: string;
  slugPrefix?: string;
  /** Every language's address prefix, for the redirect note ("/en/projects/ and /vi/projects/"). */
  slugPrefixes?: string[];
  initialSlug?: string;
  earlierSlugs?: string[];
  /** Time of the current state: published, scheduled or archived (ISO). */
  at?: string | null;
  scheduledFor?: string | null;
  scheduleDefault?: { date: string; time: string };
  /** False when no `ws_tz` is stored: "Times are in UTC". */
  hasZone?: boolean;
  pastTime?: boolean;
  dependentMedia?: number;
  publicHref?: string;
  previewHref?: string;
  problems?: Problem[];
  /** The editor form's id: every control here is associated with it (`form=`), one form posts all. */
  editorFormId: string;
  /** Prefix for every id in the panel; defaults to a generated one (two panels per page are fine). */
  idBase?: string;
  /** State and visibility only (no schedule, slug or dependent media), for the Résumé cards. */
  compact?: boolean;
  /** Heading level of the panel title, so compact cards can nest under the page's own h2. */
  headingLevel?: 2 | 3 | 4;
  /**
   * Type-specific fields (for example a category). They render in the panel, so each control must
   * set `form={editorFormId}` itself.
   */
  children?: ReactNode;
}) {
  const auto = useId();
  const base = idBase ?? `adm-${auto}`;
  const model = panelActions(state);
  const Heading = `h${headingLevel}` as 'h2' | 'h3' | 'h4';
  // F13: caller fields can never add a second `csrf`; the token is rendered last, once.
  const hiddenFields = (formId?: string) => (
    <>
      {Object.entries(withoutReserved(hidden)).map(([k, v]) => (
        <input key={k} type="hidden" name={k} value={v} form={formId} />
      ))}
      <input type="hidden" name="csrf" value={csrf} form={formId} />
    </>
  );
  const f = editorFormId;
  const when = scheduledFor ?? at;
  const rich = !compact;
  const stamp =
    state === 'published'
      ? t.publishedAt
      : state === 'archived'
        ? t.archivedAt
        : state === 'scheduled'
          ? t.publishesAt
          : null;
  const prefix = slugPrefix ?? '';
  const view = panelVisibility(state, visibility, visibilityChoice);
  return (
    <aside className="ws-card adm-panel" aria-labelledby={`${base}-title`}>
      <Heading id={`${base}-title`}>{t.publishTitle}</Heading>
      <PanelDetails
        hasProblems={problems.length > 0}
        summary={
          <>
            <BadgeView
              state={state}
              visibility={visibility}
              t={t}
              scheduledFor={when}
              zone={zone}
              lang={lang}
            />
            {state !== 'scheduled' && at && (
              <span className="ws-time">
                <ZonedTime value={at} zone={zone} lang={lang} />
              </span>
            )}
          </>
        }
      >
        <ValidationSummary problems={problems} t={t} formId={editorFormId} />
        <dl className="adm-panel-facts">
          <dt>{t.stateLabel}</dt>
          <dd>
            <BadgeView
              state={state}
              visibility={visibility}
              t={t}
              scheduledFor={when}
              zone={zone}
              lang={lang}
            />
          </dd>
          {stamp && at && (
            <>
              <dt>{stamp}</dt>
              <dd>
                <ZonedTime value={at} zone={zone} lang={lang} />
              </dd>
            </>
          )}
        </dl>
        {view.hint === 'publishedPrivate' && <p className="ws-hint">{t.publishedPrivate}</p>}
        {view.hint === 'publicLink' && publicHref && (
          <a className="ws-link" href={publicHref} target="_blank" rel="noreferrer">
            {t.publicLink}
            <span className="adm-sr"> ({t.opensNewTab})</span> <Icon name="ExternalLink" />
          </a>
        )}
        {/* One form: these controls belong to the editor form (`form=`), so Save and Publish post the
          same fields and the server saves first, then acts on `intent`. `actions.main` is the
          editor form's own action. */}
        <div className="adm-panel-form">
          {hiddenFields(f)}
          {model.showFields && (
            <>
              <fieldset className="adm-radios">
                <legend>{t.visibilityLabel}</legend>
                <label>
                  <input
                    type="radio"
                    name="visibility"
                    form={f}
                    value="private"
                    defaultChecked={view.radios === 'private'}
                  />
                  <span>
                    {t.visPrivate}
                    <span className="ws-hint">{t.visPrivateHelp}</span>
                  </span>
                </label>
                <label>
                  <input
                    type="radio"
                    name="visibility"
                    form={f}
                    value="public"
                    defaultChecked={view.radios === 'public'}
                  />
                  <span>
                    {t.visPublic}
                    <span className="ws-hint">{t.visPublicHelp}</span>
                  </span>
                </label>
              </fieldset>
              {rich && state !== 'published' && (
                <fieldset className="adm-radios" id={`${base}-when`}>
                  <legend>{t.whenLabel}</legend>
                  <label>
                    <input
                      type="radio"
                      name="when"
                      form={f}
                      value="now"
                      defaultChecked={state !== 'scheduled'}
                    />
                    <span>{t.whenNow}</span>
                  </label>
                  <label>
                    <input
                      type="radio"
                      name="when"
                      form={f}
                      value="schedule"
                      defaultChecked={state === 'scheduled'}
                    />
                    <span>{t.whenSchedule}</span>
                  </label>
                  <div className="adm-when-fields">
                    <label>
                      {t.dateLabel}
                      <input
                        type="date"
                        name="date"
                        form={f}
                        aria-describedby={`${base}-zone`}
                        className="ws-input"
                        defaultValue={scheduleDefault?.date}
                      />
                    </label>
                    <label>
                      {t.timeLabel}
                      <input
                        type="time"
                        name="time"
                        form={f}
                        aria-describedby={`${base}-zone`}
                        step={60}
                        className="ws-input"
                        defaultValue={scheduleDefault?.time}
                      />
                    </label>
                  </div>
                  <p className="ws-hint" id={`${base}-zone`}>
                    {hasZone ? fill(t.zoneNote, { zone }) : t.utcNote}
                  </p>
                </fieldset>
              )}
              {pastTime && (
                <div className="ws-alert warning" role="alert">
                  <Icon name="Warning" />
                  <div>
                    <p>{t.pastTime}</p>
                    <button className="ws-btn primary" form={f} name="intent" value="publishNow">
                      {t.publishNow}
                    </button>{' '}
                    <a className="ws-btn secondary" href={`#${base}-when`}>
                      {t.changeTime}
                    </a>
                  </div>
                </div>
              )}
              {rich && slug !== undefined && (
                <div className="ws-field">
                  <label htmlFor={`${base}-slug`}>{t.slugLabel}</label>
                  <span className="adm-slug">
                    <code>{prefix}</code>
                    <input
                      id={`${base}-slug`}
                      name="slug"
                      form={f}
                      className="ws-input"
                      defaultValue={slug}
                      autoCapitalize="none"
                      spellCheck={false}
                    />
                  </span>
                  {initialSlug && (
                    <SlugRedirectNote
                      inputId={`${base}-slug`}
                      initial={initialSlug}
                      current={slug}
                      state={state}
                      text={fill(t.slugRedirect, {
                        old: (slugPrefixes ?? [prefix])
                          .map((p) => `${p}${initialSlug}`)
                          .join(t.slugRedirectAnd),
                      })}
                    />
                  )}
                  {earlierSlugs && earlierSlugs.length > 0 && (
                    <details>
                      <summary>{t.earlierSlugs}</summary>
                      <ul>
                        {earlierSlugs.map((s) => (
                          <li key={s}>
                            <code>{`${prefix}${s}`}</code>
                          </li>
                        ))}
                      </ul>
                    </details>
                  )}
                </div>
              )}
              {rich && dependentMedia > 0 && state !== 'published' && (
                <label className="adm-check">
                  <input type="checkbox" name="publishMedia" form={f} value="1" defaultChecked />
                  <span>
                    {dependentMedia === 1
                      ? t.dependentMediaOne
                      : fill(t.dependentMedia, { n: dependentMedia })}
                    <span className="ws-hint">{t.dependentMediaWarn}</span>
                  </span>
                </label>
              )}
              {children}
            </>
          )}
          <button
            className="ws-btn primary full adm-publish-primary"
            form={f}
            name="intent"
            value={model.primary}
          >
            <Icon name={ICON[model.primary] ?? 'Publish'} />
            {rich && state === 'draft' ? (
              <>
                {/* The `when` radio swaps the label without JavaScript; the server maps `publish` +
                  `when=schedule` to `schedule` (resolveIntent). */}
                <span className="adm-when-now">{t.publish}</span>
                <span className="adm-when-later">{t.schedule}</span>
              </>
            ) : (
              t[LABEL[model.primary]]
            )}
          </button>
        </div>
        <div className="adm-panel-secondary">
          {previewHref && (
            <a className="ws-btn secondary" href={previewHref}>
              <Icon name="Preview" />
              {t.preview}
            </a>
          )}
          {model.secondary.map((s) => {
            if (s.link)
              return (
                rich && (
                  <a key={s.action} className="ws-btn secondary" href={`#${base}-when`}>
                    {t[LABEL[s.action]]}
                  </a>
                )
              );
            const action = actions[s.action];
            const key = (CONFIRM as Partial<Record<Lifecycle, keyof AdminCopy>>)[s.action];
            if (!action || !key) return null;
            return (
              <InlineConfirm
                key={s.action}
                label={t[LABEL[s.action]]}
                question={t[key]}
                confirm={t[LABEL[s.action]]}
                cancelHint={t.keepIt}
                icon={<Icon name={ICON[s.action] ?? 'Delete'} />}
                tone={s.action === 'delete' ? 'danger' : 'neutral'}
              >
                {(submit) => (
                  <form action={action} method="post">
                    {hiddenFields()}
                    <input type="hidden" name="intent" value={s.action} />
                    {submit}
                  </form>
                )}
              </InlineConfirm>
            );
          })}
        </div>
      </PanelDetails>
    </aside>
  );
}
