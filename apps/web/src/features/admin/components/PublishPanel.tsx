import type { ReactNode } from 'react';

import { Icon } from '@/features/design-system/icons';
import type { IconName } from '@/features/design-system/icons/inventory';
import { InlineConfirm } from '@/features/workspace/components/InlineConfirm';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';

import { type AdminCopy, type Lang, fill } from '../copy';
import { type Lifecycle, type Problem, panelActions, slugRedirects } from '../publish';
import type { ItemState, Visibility } from '../status';
import { StatusBadge } from './StatusBadge';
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
  actions,
  slug,
  slugPrefix,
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
  /** Server Actions (or URLs) for the main form (`save`) and each lifecycle action. */
  actions: { main: FormAction } & Partial<Record<Lifecycle, FormAction>>;
  slug?: string;
  slugPrefix?: string;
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
  editorFormId: string;
  /** Type-specific fields (for example a category), rendered inside the main form. */
  children?: ReactNode;
}) {
  const model = panelActions(state);
  const hiddenFields = (
    <>
      <input type="hidden" name="csrf" value={csrf} />
      {Object.entries(hidden).map(([k, v]) => (
        <input key={k} type="hidden" name={k} value={v} />
      ))}
    </>
  );
  const stamp =
    state === 'published'
      ? t.publishedAt
      : state === 'archived'
        ? t.archivedAt
        : state === 'scheduled'
          ? t.publishesAt
          : null;
  const prefix = slugPrefix ?? '';
  return (
    <aside className="ws-card adm-panel" aria-labelledby="adm-publish-title">
      <h2 id="adm-publish-title">{t.publishTitle}</h2>
      <ValidationSummary problems={problems} t={t} formId={editorFormId} />
      <dl className="adm-panel-facts">
        <dt>{t.stateLabel}</dt>
        <dd>
          <StatusBadge
            state={state}
            visibility={visibility}
            t={t}
            scheduledFor={scheduledFor}
            zone={zone}
            lang={lang}
          />
        </dd>
        {stamp && at && (
          <>
            <dt className="adm-sr">{stamp}</dt>
            <dd>
              {stamp} <ZonedTime value={at} zone={zone} lang={lang} />
            </dd>
          </>
        )}
      </dl>
      {state === 'published' && visibility === 'private' && (
        <p className="ws-hint">{t.publishedPrivate}</p>
      )}
      {state === 'published' && visibility === 'public' && publicHref && (
        <a className="ws-link" href={publicHref} target="_blank" rel="noreferrer">
          {t.publicLink} <Icon name="ExternalLink" />
        </a>
      )}
      <form action={actions.main} method="post" id="adm-publish-form" className="adm-panel-form">
        {hiddenFields}
        {model.showFields && (
          <>
            <fieldset className="adm-radios">
              <legend>{t.visibilityLabel}</legend>
              <label>
                <input
                  type="radio"
                  name="visibility"
                  value="private"
                  defaultChecked={visibility === 'private'}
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
                  value="public"
                  defaultChecked={visibility === 'public'}
                />
                <span>
                  {t.visPublic}
                  <span className="ws-hint">{t.visPublicHelp}</span>
                </span>
              </label>
            </fieldset>
            {state !== 'published' && (
              <fieldset className="adm-radios" id="adm-when">
                <legend>{t.whenLabel}</legend>
                <label>
                  <input
                    type="radio"
                    name="when"
                    value="now"
                    defaultChecked={state !== 'scheduled'}
                  />
                  <span>{t.whenNow}</span>
                </label>
                <label>
                  <input
                    type="radio"
                    name="when"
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
                      className="ws-input"
                      defaultValue={scheduleDefault?.date}
                    />
                  </label>
                  <label>
                    {t.timeLabel}
                    <input
                      type="time"
                      name="time"
                      step={60}
                      className="ws-input"
                      defaultValue={scheduleDefault?.time}
                    />
                  </label>
                </div>
                <p className="ws-hint">{hasZone ? fill(t.zoneNote, { zone }) : t.utcNote}</p>
              </fieldset>
            )}
            {pastTime && (
              <div className="ws-alert warning" role="alert">
                <Icon name="Warning" />
                <div>
                  <p>{t.pastTime}</p>
                  <button className="ws-btn primary" name="intent" value="publishNow">
                    {t.publishNow}
                  </button>{' '}
                  <a className="ws-btn secondary" href="#adm-when">
                    {t.changeTime}
                  </a>
                </div>
              </div>
            )}
            {slug !== undefined && (
              <div className="ws-field">
                <label htmlFor="adm-slug">{t.slugLabel}</label>
                <span className="adm-slug">
                  <code>{prefix}</code>
                  <input
                    id="adm-slug"
                    name="slug"
                    className="ws-input"
                    defaultValue={slug}
                    autoCapitalize="none"
                    spellCheck={false}
                  />
                </span>
                {initialSlug && slugRedirects(state, initialSlug, slug) && (
                  <p className="ws-hint">
                    {fill(t.slugRedirect, { old: `${prefix}${initialSlug}` })}
                  </p>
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
            {dependentMedia > 0 && state !== 'published' && (
              <label className="adm-check">
                <input type="checkbox" name="publishMedia" value="1" defaultChecked />
                <span>
                  {fill(t.dependentMedia, { n: dependentMedia })}
                  <span className="ws-hint">{t.dependentMediaWarn}</span>
                </span>
              </label>
            )}
            {children}
          </>
        )}
        <button className="ws-btn primary full" name="intent" value={model.primary}>
          <Icon name={ICON[model.primary] ?? 'Publish'} />
          {t[LABEL[model.primary]]}
        </button>
      </form>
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
              <a key={s.action} className="ws-btn secondary" href="#adm-when">
                {t[LABEL[s.action]]}
              </a>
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
                  {hiddenFields}
                  <input type="hidden" name="intent" value={s.action} />
                  {submit}
                </form>
              )}
            </InlineConfirm>
          );
        })}
      </div>
    </aside>
  );
}
