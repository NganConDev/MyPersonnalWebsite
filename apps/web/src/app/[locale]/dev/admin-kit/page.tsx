import type { Metadata } from 'next';
import Link from 'next/link';
import type { ReactNode } from 'react';

import { ActionBar } from '@/features/admin/components/ActionBar';
import { BilingualField } from '@/features/admin/components/BilingualField';
import { ConflictBanner } from '@/features/admin/components/ConflictBanner';
import { DataTable } from '@/features/admin/components/DataTable';
import { DropZone } from '@/features/admin/components/DropZone';
import { MediaPicker } from '@/features/admin/components/MediaPicker';
import { PublishPanel } from '@/features/admin/components/PublishPanel';
import {
  EmptyState,
  ErrorState,
  OfflineState,
  RefusedState,
  Skeleton,
  SuccessNote,
} from '@/features/admin/components/States';
import { StatusBadge } from '@/features/admin/components/StatusBadge';
import { UnsavedGuard } from '@/features/admin/components/UnsavedGuard';
import { UploadRow } from '@/features/admin/components/UploadRow';
import { adminCopy } from '@/features/admin/copy';
import type { ItemState, Visibility } from '@/features/admin/status';
import { initialAppearance, previewLocale } from '@/features/design-system/access';
import { dictionaries } from '@/features/design-system/locales/messages';
import { Appearance } from '@/features/design-system/shell/Appearance';
import { Icon } from '@/features/design-system/icons';

import { CSRF, EARLIER, INERT, WHEN, ZONE, images, problems, rows, uploads } from './fixtures';

type Props = { params: Promise<{ locale: string }> };

export const metadata: Metadata = {
  title: 'Admin kit preview',
  robots: { index: false, follow: false },
};

const states: ItemState[] = ['draft', 'scheduled', 'published', 'archived'];
const visibilities: Visibility[] = ['public', 'private'];

function Section({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section id={id} aria-labelledby={`${id}-h`} style={{ display: 'grid', gap: '1rem' }}>
      <h2 id={`${id}-h`}>{title}</h2>
      {children}
    </section>
  );
}

export default async function AdminKit({ params }: Props) {
  const locale = await previewLocale(params);
  const mode = await initialAppearance();
  const t = adminCopy(locale);
  const d = dictionaries[locale];
  const panelBase = {
    t,
    lang: locale,
    zone: ZONE,
    csrf: CSRF,
    hidden: { id: 'sample-1', version: '1' },
    actions: {
      main: INERT,
      archive: INERT,
      delete: INERT,
      unpublish: INERT,
      cancelSchedule: INERT,
      restore: INERT,
    },
  };
  const columns = [
    {
      key: 'title',
      header: 'Title',
      render: (r: (typeof rows)[number]) => <a href={INERT}>{r.title}</a>,
    },
    { key: 'state', header: 'State', render: (r: (typeof rows)[number]) => r.state },
    { key: 'updated', header: 'Updated', render: (r: (typeof rows)[number]) => r.updated },
  ];
  const table = (over: Partial<Parameters<typeof DataTable<(typeof rows)[number]>>[0]> = {}) => (
    <DataTable
      caption="Sample items"
      t={t}
      columns={columns}
      rows={rows}
      rowName={(r) => r.title}
      base="/en/dev/admin-kit"
      query={{}}
      empty={
        <EmptyState
          message="No sample items yet."
          action={
            <a className="ws-btn primary" href={INERT}>
              New item
            </a>
          }
        />
      }
      {...over}
    />
  );

  return (
    <div
      className="ws-app"
      style={{ display: 'block', background: 'var(--ds-canvas)', color: 'var(--ds-text)' }}
    >
      <div className="ws-main" style={{ gap: '3rem' }}>
        <header style={{ display: 'grid', gap: '0.75rem' }}>
          <h1>Admin kit preview</h1>
          <p className="ws-hint">
            Dev-only (APP_ENV=development). Sample data is fictional; forms post nowhere.
          </p>
          <nav
            aria-label="Preview controls"
            style={{ display: 'flex', gap: '1rem', flexWrap: 'wrap', alignItems: 'center' }}
          >
            <Link
              prefetch={false}
              className="ws-link"
              href="/en/dev/admin-kit"
              hrefLang="en"
              aria-current={locale === 'en' ? 'true' : undefined}
            >
              English
            </Link>
            <Link
              prefetch={false}
              className="ws-link"
              href="/vi/dev/admin-kit"
              hrefLang="vi"
              aria-current={locale === 'vi' ? 'true' : undefined}
            >
              Tiếng Việt
            </Link>
            <Appearance
              initial={mode}
              inline
              labels={{ system: d.system, light: d.light, dark: d.dark, mode: d.mode }}
              icons={{
                system: <Icon name="ThemeSystem" />,
                light: <Icon name="ThemeLight" />,
                dark: <Icon name="ThemeDark" />,
              }}
            />
          </nav>
          <nav aria-label="Sections" style={{ display: 'flex', gap: '0.75rem', flexWrap: 'wrap' }}>
            {[
              'badge',
              'bilingual',
              'panel',
              'picker',
              'table',
              'states',
              'upload',
              'actionbar',
              'conflict',
            ].map((s) => (
              <a key={s} className="ws-link" href={`#${s}`}>
                {s}
              </a>
            ))}
          </nav>
        </header>

        <Section id="badge" title="StatusBadge">
          <div style={{ display: 'grid', gap: '0.5rem' }}>
            {states.flatMap((s) =>
              visibilities.map((v) => (
                <div key={`${s}-${v}`}>
                  {s === 'scheduled' ? (
                    <StatusBadge
                      state="scheduled"
                      visibility={v}
                      t={t}
                      scheduledFor={WHEN}
                      zone={ZONE}
                      lang={locale}
                    />
                  ) : (
                    <StatusBadge state={s} visibility={v} t={t} />
                  )}
                </div>
              )),
            )}
          </div>
        </Section>

        <Section id="bilingual" title="BilingualField">
          <form id="kit-bilingual" method="dialog" style={{ display: 'grid', gap: '1.5rem' }}>
            <BilingualField
              label="Title"
              limit={80}
              idBase="kit-title"
              t={t}
              required
              en={{ name: 'title_en', value: 'A sample title' }}
              vi={{ name: 'title_vi', value: 'Tiêu đề mẫu' }}
            />
            <BilingualField
              label="Summary (near limit)"
              limit={40}
              idBase="kit-near"
              t={t}
              en={{ name: 'a_en', value: 'x'.repeat(37) }}
              vi={{ name: 'a_vi', value: 'y'.repeat(36) }}
            />
            <BilingualField
              label="Summary (over limit)"
              limit={40}
              idBase="kit-over"
              t={t}
              multiline
              en={{ name: 'b_en', value: 'x'.repeat(47) }}
              vi={{ name: 'b_vi', value: 'ok' }}
            />
            <BilingualField
              label="Subtitle (Vietnamese omitted)"
              limit={60}
              idBase="kit-omit"
              t={t}
              en={{ name: 'c_en', value: 'Only English here' }}
              vi={{ name: 'c_vi', value: '' }}
              omitted={{ vi: '' }}
            />
          </form>
        </Section>

        <Section id="panel" title="PublishPanel">
          <form id="kit-panel-form" method="dialog" />
          <div
            style={{
              display: 'grid',
              gap: '1.5rem',
              gridTemplateColumns: 'repeat(auto-fit, minmax(20rem, 1fr))',
              alignItems: 'start',
            }}
          >
            <PublishPanel
              {...panelBase}
              idBase="kit-p-draft"
              editorFormId="kit-panel-form"
              state="draft"
              visibility="private"
              slug="sample-slug"
              slugPrefix="/projects/"
              initialSlug="sample-slug"
              dependentMedia={2}
              previewHref={INERT}
            />
            <PublishPanel
              {...panelBase}
              idBase="kit-p-sched"
              editorFormId="kit-panel-form"
              state="scheduled"
              visibility="public"
              slug="sample-slug"
              slugPrefix="/projects/"
              at={WHEN}
              scheduledFor={WHEN}
              scheduleDefault={{ date: '2031-03-14', time: '09:30' }}
            />
            <PublishPanel
              {...panelBase}
              idBase="kit-p-pub"
              editorFormId="kit-panel-form"
              state="published"
              visibility="public"
              slug="renamed-slug"
              initialSlug="sample-slug"
              slugPrefix="/projects/"
              earlierSlugs={['old-slug']}
              at={EARLIER}
              publicHref={INERT}
            />
            <PublishPanel
              {...panelBase}
              idBase="kit-p-bad"
              editorFormId="kit-panel-form"
              state="draft"
              visibility="public"
              slug="sample-slug"
              slugPrefix="/projects/"
              problems={problems}
              pastTime
            />
            <PublishPanel
              {...panelBase}
              idBase="kit-p-compact"
              editorFormId="kit-panel-form"
              state="published"
              visibility="private"
              at={EARLIER}
              compact
              headingLevel={3}
            />
          </div>
        </Section>

        <Section id="picker" title="MediaPicker">
          <form id="kit-picker" method="dialog" style={{ display: 'grid', gap: '1.5rem' }}>
            <MediaPicker
              name="cover"
              label="Cover (none chosen)"
              t={t}
              value={null}
              images={images}
              returnTo="/workspace/preview"
              uploadAction={INERT}
              csrf={CSRF}
            />
            <MediaPicker
              name="cover2"
              label="Cover (chosen, no alt text)"
              t={t}
              value={images[1] ?? null}
              images={images}
              returnTo="/workspace/preview"
              uploadAction={INERT}
              csrf={CSRF}
            />
          </form>
          <p className="ws-hint">
            Use “Choose image” to open the dialog; the grid includes tiles without alt text.
          </p>
        </Section>

        <Section id="table" title="DataTable">
          {table({
            order: { action: INERT, csrf: CSRF },
            rowActions: (r) => (
              <a className="ws-btn secondary" href={INERT}>
                Edit {r.title}
              </a>
            ),
            filters: [
              { key: 'all', label: 'All', count: 3, value: null },
              { key: 'draft', label: 'Draft', count: 1, value: 'draft' },
            ],
            newerHref: null,
            olderHref: INERT,
            moved: { id: 'r2', dir: 'up' },
          })}
          <h3>Filtered, no matches</h3>
          {table({
            rows: [],
            query: { state: 'archived' },
            filters: [
              { key: 'all', label: 'All', count: 3, value: null },
              { key: 'archived', label: 'Archived', count: 0, value: 'archived' },
            ],
          })}
          <h3>Empty</h3>
          {table({ rows: [] })}
        </Section>

        <Section id="states" title="States">
          <EmptyState
            message="Nothing here yet."
            action={
              <a className="ws-btn primary" href={INERT}>
                Create one
              </a>
            }
          />
          <Skeleton label={t.loading ?? 'Loading'} rows={3} />
          <ErrorState t={t} retryHref={INERT} />
          <OfflineState t={t} />
          <RefusedState
            t={t}
            title="Delete refused: still used by 2 items"
            items={[
              { label: 'Sample project alpha', href: INERT },
              { label: 'Sample project beta' },
            ]}
          />
          <SuccessNote>Saved. This is a success note.</SuccessNote>
        </Section>

        <Section id="upload" title="UploadRow and DropZone">
          <ul className="adm-uploads">
            {uploads.map((u) => (
              <UploadRow
                key={u.name}
                name={u.name}
                size={u.size}
                type={u.type}
                state={u.state}
                t={t}
              />
            ))}
          </ul>
          <DropZone action={INERT} csrf={CSRF} t={t} bare />
        </Section>

        <Section id="actionbar" title="ActionBar and UnsavedGuard">
          <form id="kit-guard" method="dialog" style={{ display: 'grid', gap: '1rem' }}>
            <label className="ws-field">
              Edit this field to make the form dirty
              <input className="ws-input" name="sample" defaultValue="sample text" />
            </label>
            <UnsavedGuard formId="kit-guard" t={t} savedAt="14:02 UTC" />
          </form>
          <ActionBar status="Plain ActionBar status text">
            <button type="button" className="ws-btn secondary">
              Discard
            </button>
            <button type="button" className="ws-btn primary">
              Save draft
            </button>
          </ActionBar>
        </Section>

        <Section id="conflict" title="ConflictBanner">
          <form id="kit-conflict" method="dialog" />
          <ConflictBanner
            t={t}
            changedAt={WHEN}
            zone={ZONE}
            lang={locale}
            reloadHref={INERT}
            formId="kit-conflict"
          />
        </Section>
      </div>
    </div>
  );
}
