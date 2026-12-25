import { redirect } from 'next/navigation';

import { DropZone } from '@/features/admin/components/DropZone';
import { DataTable } from '@/features/admin/components/DataTable';
import { ErrorState, EmptyState } from '@/features/admin/components/States';
import { adminCopy, fill } from '@/features/admin/copy';
import { refusalMessage, formatSize } from '@/features/admin/upload';
import '@/features/admin/admin.css';
import { Icon } from '@/features/design-system/icons';
import { mediaCopy } from '@/features/media/copy';
import { AltPill, MediaTile, Thumb } from '@/features/media/components/MediaTile';
import {
  LIBRARY,
  type OwnerMedia,
  altStatus,
  isMediaPage,
  libraryHref,
  listPath,
  notice,
  parseListQuery,
  pickedHref,
  refusalFromQuery,
} from '@/features/media/media-flow';
import '@/features/media/media.css';
import { Alert } from '@/features/workspace/components/Alert';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';
import { forward } from '@/features/workspace/forward';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '@/features/workspace/server';

export const metadata = { title: 'Media' };

type Params = Record<string, string | string[] | undefined>;

/** Media library (US3, design-proposal §5.6): upload, filter, search, grid or list, pick mode. */
export default async function MediaLibraryPage({
  searchParams,
}: {
  searchParams: Promise<Params>;
}) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const t = adminCopy(lang);
  const m = mediaCopy(lang);
  const q = parseListQuery(sp);
  const r = await forward(apiBase(), 'GET', listPath(q), await incomingNow());
  if (r.status === 401) redirect('/workspace/sign-in?m=expired');
  const page = r.status === 200 && isMediaPage(r.body) ? r.body : null;
  const note = notice(sp.m);
  const refusal = refusalFromQuery(sp);
  const picking = !!q.pick;
  const here = libraryHref(q);
  const hrefFor = (x: OwnerMedia) =>
    q.pick ? pickedHref(q.pick, x.id) : `${LIBRARY}/${encodeURIComponent(x.id)}`;

  const notices = note ? (
    note === 'refused' ? (
      <Alert kind="error">
        {fill(m.nRefused, {
          reason: refusalMessage(
            {
              code: refusal.code as never,
              params: { size: '10+', limit: 10, minutes: Math.ceil((refusal.seconds ?? 60) / 60) },
            },
            t,
          ),
        })}
      </Alert>
    ) : note === 'uploaded' ? (
      <Alert kind="info">
        {m.nUploaded}
        {typeof sp.id === 'string' && /^[0-9a-f-]{36}$/.test(sp.id) && (
          <>
            {' '}
            <a className="ws-link" href={`${LIBRARY}/${sp.id}#alt`}>
              {t.addAlt}
            </a>
          </>
        )}
      </Alert>
    ) : note === 'rights-required' ? (
      <Alert kind="error">{m.nRights}</Alert>
    ) : note === 'deleted' ? (
      <Alert kind="info">{m.nDeleted}</Alert>
    ) : note === 'gone' ? (
      <Alert kind="info">{m.nGone}</Alert>
    ) : (
      <Alert kind="error">{m.nFailed}</Alert>
    )
  ) : null;

  const kinds: { label: string; value: 'image' | 'document' | null }[] = [
    { label: m.all, value: null },
    { label: m.images, value: 'image' },
    { label: m.documents, value: 'document' },
  ];
  const filtered = !!(q.kind || q.q);

  return (
    <main className="ws-main med-stack" id="main">
      <div className="ws-pagehead med-head">
        <div>
          <h1 className="ws-title">{m.title}</h1>
          <p className="ws-sub">{m.intro}</p>
        </div>
        <nav className="med-views" aria-label={m.viewLabel}>
          {(['grid', 'list'] as const).map((v) => (
            <a
              key={v}
              className="ws-btn secondary"
              href={libraryHref(q, { view: v === 'list' ? 'list' : null, cursor: null })}
              aria-current={q.view === v ? 'true' : undefined}
            >
              <Icon name={v === 'grid' ? 'GridView' : 'ListView'} />
              {v === 'grid' ? t.gridView : t.listView}
            </a>
          ))}
        </nav>
      </div>

      {picking && q.pick && (
        <div className="ws-alert info med-pick" role="status">
          <Icon name="Info" />
          <p>
            {m.pickBanner}{' '}
            <a className="ws-link" href={q.pick.returnTo}>
              {m.pickCancel}
            </a>
          </p>
        </div>
      )}
      {notices}

      <section aria-labelledby="med-upload" className="med-stack">
        <h2 id="med-upload" className="adm-sr">
          {m.uploadHeading}
        </h2>
        <DropZone
          action={`${LIBRARY}/upload`}
          csrf={session.csrfToken}
          t={t}
          rightsError={note === 'rights-required'}
        />
      </section>

      <div className="med-toolbar">
        <nav className="adm-filters" aria-label={m.kindFilters}>
          {kinds.map((k) => (
            <a
              key={k.label}
              className="ws-link adm-filter"
              href={libraryHref(q, { kind: k.value, cursor: null })}
              aria-current={(q.kind ?? null) === k.value ? 'true' : undefined}
            >
              {k.label}
            </a>
          ))}
        </nav>
        <form className="med-search" method="get" action={LIBRARY} role="search">
          {q.kind && <input type="hidden" name="kind" value={q.kind} />}
          {q.view === 'list' && <input type="hidden" name="view" value="list" />}
          {q.pick && <input type="hidden" name="pick" value={q.pick.field} />}
          {q.pick && <input type="hidden" name="return" value={q.pick.returnTo} />}
          <div className="ws-field">
            <label htmlFor="med-q">{m.search}</label>
            <input
              id="med-q"
              name="q"
              type="search"
              className="ws-input"
              defaultValue={q.q ?? ''}
              maxLength={100}
            />
          </div>
          <button className="ws-btn secondary" type="submit">
            {m.searchGo}
          </button>
          {q.q && (
            <a className="ws-link" href={libraryHref(q, { q: null, cursor: null })}>
              {m.clearSearch}
            </a>
          )}
        </form>
      </div>

      {!page ? (
        <ErrorState
          t={t}
          message={r.unavailable ? ws.unavailable : m.loadFailed}
          retryHref={here}
        />
      ) : page.items.length === 0 ? (
        filtered ? (
          <p className="ws-hint">
            {t.filteredEmpty}{' '}
            <a className="ws-link" href={LIBRARY}>
              {t.showAll}
            </a>
          </p>
        ) : (
          <EmptyState message={m.emptyLibrary} />
        )
      ) : q.view === 'grid' ? (
        <ul className="adm-grid med-grid" aria-label={m.filesLabel}>
          {page.items.map((x) => (
            <MediaTile key={x.id} m={x} href={hrefFor(x)} pick={picking} t={m} />
          ))}
        </ul>
      ) : (
        <DataTable
          caption={m.filesLabel}
          t={t}
          base={LIBRARY}
          query={{ kind: q.kind, q: q.q }}
          rows={page.items}
          rowName={(x) => x.originalName}
          empty={null}
          columns={[
            {
              key: 'name',
              header: m.colName,
              render: (x) => (
                <a className="ws-link med-name" href={hrefFor(x)}>
                  <Thumb m={x} t={m} />
                  <span>{x.originalName}</span>
                </a>
              ),
            },
            {
              key: 'type',
              header: m.colType,
              render: (x) => (x.kind === 'image' ? m.imageType : m.documentType),
            },
            {
              key: 'size',
              header: m.colSize,
              render: (x) => <span className="ws-time">{formatSize(x.bytes)}</span>,
            },
            {
              key: 'dim',
              header: m.colDimensions,
              render: (x) =>
                x.width && x.height ? (
                  <span className="ws-time">
                    {x.width} × {x.height}
                  </span>
                ) : (
                  '—'
                ),
            },
            {
              key: 'alt',
              header: m.colAlt,
              render: (x) => {
                const a = altStatus(x);
                return a === 'na' ? m.altNa : a === 'ok' ? m.altOk : <AltPill m={x} t={m} />;
              },
            },
            {
              key: 'updated',
              header: m.colUpdated,
              render: (x) => <ZonedTime value={x.updatedAt} zone={zone} lang={lang} />,
            },
          ]}
        />
      )}

      {page && (q.cursor || page.nextCursor) && (
        <nav className="ws-pager" aria-label={m.filesLabel}>
          {q.cursor ? (
            <a className="ws-btn secondary" href={libraryHref(q, { cursor: null })}>
              {t.newer}
            </a>
          ) : (
            <span />
          )}
          {page.nextCursor && (
            <a className="ws-btn secondary" href={libraryHref(q, { cursor: page.nextCursor })}>
              {t.older}
            </a>
          )}
        </nav>
      )}
    </main>
  );
}
