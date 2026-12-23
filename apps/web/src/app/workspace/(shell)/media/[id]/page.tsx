import { notFound, redirect } from 'next/navigation';

import { BilingualField } from '@/features/admin/components/BilingualField';
import { StatusBadge } from '@/features/admin/components/StatusBadge';
import { RefusedState, ErrorState } from '@/features/admin/components/States';
import { adminCopy, fill } from '@/features/admin/copy';
import { ACCEPT, formatSize, isPdf } from '@/features/admin/upload';
import '@/features/admin/admin.css';
import { Icon } from '@/features/design-system/icons';
import { AltFields } from '@/features/media/components/AltFields';
import { ReplaceZone } from '@/features/media/components/ReplaceZone';
import { mediaCopy } from '@/features/media/copy';
import {
  CAPTION_MAX,
  LIBRARY,
  RIGHTS_MAX,
  isMediaDetail,
  kindLabel,
  mediaId,
  notice,
  previewUrl,
} from '@/features/media/media-flow';
import '@/features/media/media.css';
import { Alert } from '@/features/workspace/components/Alert';
import { InlineConfirm } from '@/features/workspace/components/InlineConfirm';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';
import { forward } from '@/features/workspace/forward';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '@/features/workspace/server';

export const metadata = { title: 'Media file' };

/** Media detail (US3, design-proposal §5.7): preview, metadata, usage, replace, delete (FR-020). */
export default async function MediaDetailPage({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const id = mediaId((await params).id);
  if (!id) notFound();
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const t = adminCopy(lang);
  const m = mediaCopy(lang);
  const r = await forward(apiBase(), 'GET', `/owner/media/${id}`, await incomingNow());
  if (r.status === 401) redirect('/workspace/sign-in?m=expired');
  if (r.status === 404) notFound();
  const a = r.status === 200 && isMediaDetail(r.body) ? r.body : null;
  const back = (
    <a className="ws-link" href={LIBRARY}>
      <Icon name="Back" /> {m.back}
    </a>
  );
  if (!a) {
    return (
      <main className="ws-main med-stack" id="main">
        {back}
        <ErrorState
          t={t}
          message={r.unavailable ? ws.unavailable : m.loadFailed}
          retryHref={`${LIBRARY}/${id}`}
        />
      </main>
    );
  }

  const note = notice(sp.m);
  const used = a.usedBy.length;
  const preview = previewUrl(a);
  const dims = a.width && a.height ? `${a.width} × ${a.height} px` : null;
  const image = a.kind === 'image';
  const usedItems = a.usedBy.map((u) => ({
    label: fill(m.usedKind, { kind: kindLabel(u.kind), title: u.title || m.unnamed }),
  }));
  const notices =
    note === 'saved' ? (
      <Alert kind="info">{m.nSaved}</Alert>
    ) : note === 'replaced' ? (
      <Alert kind="info">{m.nReplaced}</Alert>
    ) : note === 'conflict' ? (
      <Alert kind="error">{m.nConflict}</Alert>
    ) : note === 'invalid' ? (
      <Alert kind="error">{m.nInvalid}</Alert>
    ) : note === 'unpublish-first' ? (
      <Alert kind="error">{m.nUnpublishFirst}</Alert>
    ) : note === 'failed' ? (
      <Alert kind="error">{m.nFailed}</Alert>
    ) : null;

  const badge =
    a.state === 'scheduled' && a.scheduledAt ? (
      <StatusBadge
        state="scheduled"
        visibility={a.visibility}
        scheduledFor={a.scheduledAt}
        zone={zone}
        lang={lang}
        t={t}
      />
    ) : (
      <StatusBadge
        state={a.state === 'scheduled' ? 'draft' : a.state}
        visibility={a.visibility}
        t={t}
      />
    );

  return (
    <main className="ws-main med-stack" id="main">
      {back}
      <div className="ws-pagehead">
        <h1 className="ws-title med-title">{a.originalName}</h1>
      </div>
      {notices}
      <div className="med-detail">
        <div className="med-stack">
          <figure className="med-preview" aria-label={m.preview}>
            {preview ? (
              // Owner-only bytes through the edge; the alt text is the saved one, if any.
              // eslint-disable-next-line @next/next/no-img-element
              <img
                src={preview}
                alt={(lang === 'vi' ? a.altVi : a.altEn) ?? ''}
                width={a.width ?? undefined}
                height={a.height ?? undefined}
              />
            ) : (
              <div>
                <Icon name="Resume" />
                <p>{a.originalName}</p>
                <a className="ws-link" href={a.rawUrl} target="_blank" rel="noreferrer">
                  {fill(m.openFile, { name: a.originalName })}
                  <span className="adm-sr"> ({t.opensNewTab})</span>
                </a>
              </div>
            )}
          </figure>
          <section className="ws-card med-section" aria-labelledby="med-facts">
            <h2 id="med-facts">{m.details}</h2>
            <dl className="med-facts">
              <div>
                <dt>{m.factState}</dt>
                <dd>{badge}</dd>
              </div>
              <div>
                <dt>{m.factType}</dt>
                <dd>{isPdf(a.contentType) ? 'PDF' : a.contentType}</dd>
              </div>
              <div>
                <dt>{m.factSize}</dt>
                <dd>{formatSize(a.bytes)}</dd>
              </div>
              {dims && (
                <div>
                  <dt>{m.factDimensions}</dt>
                  <dd>{dims}</dd>
                </div>
              )}
              <div>
                <dt>{m.factOriginal}</dt>
                <dd>{a.originalName}</dd>
              </div>
              <div>
                <dt>{m.factUploaded}</dt>
                <dd>
                  <ZonedTime value={a.createdAt} zone={zone} lang={lang} />
                </dd>
              </div>
              <div>
                <dt>{m.factUpdated}</dt>
                <dd>
                  <ZonedTime value={a.updatedAt} zone={zone} lang={lang} />
                </dd>
              </div>
            </dl>
          </section>
        </div>

        <div className="med-stack">
          <form
            id="med-form"
            className="ws-card med-section med-form"
            method="post"
            action={`${LIBRARY}/${id}/save`}
          >
            <input type="hidden" name="csrf" value={session.csrfToken} />
            <input type="hidden" name="version" value={a.version} />
            <input type="hidden" name="kind" value={a.kind} />
            <input type="hidden" name="omitted" value={a.omittedLocales.join(',')} />
            {image && (
              <AltFields
                t={t}
                m={m}
                altEn={a.altEn ?? ''}
                altVi={a.altVi ?? ''}
                decorative={a.decorative}
              />
            )}
            <BilingualField
              idBase="med-caption"
              label={m.captionLabel}
              hint={m.captionHint}
              limit={CAPTION_MAX}
              multiline
              t={t}
              en={{ name: 'captionEn', value: a.captionEn ?? '' }}
              vi={{ name: 'captionVi', value: a.captionVi ?? '' }}
            />
            <div className="ws-field">
              <label htmlFor="med-rights">{m.rightsLabel}</label>
              <input
                id="med-rights"
                name="rights"
                className="ws-input"
                required
                maxLength={RIGHTS_MAX}
                defaultValue={a.rights}
                aria-describedby="med-rights-hint"
              />
              <p className="ws-hint" id="med-rights-hint">
                {m.rightsHint}
              </p>
            </div>
            <div>
              <button type="submit" className="ws-btn primary">
                {m.save}
              </button>
            </div>
          </form>

          <section className="ws-card med-section" aria-labelledby="med-used">
            <h2 id="med-used">{m.usedHeading}</h2>
            {used === 0 ? (
              <p className="ws-hint">{m.usedEmpty}</p>
            ) : (
              <ul className="med-used">
                {usedItems.map((u) => (
                  <li key={u.label}>{u.label}</li>
                ))}
              </ul>
            )}
          </section>

          <section className="ws-card med-section" aria-labelledby="med-replace">
            <h2 id="med-replace">{m.replaceHeading}</h2>
            <p className="ws-hint">{image ? m.replaceHintImage : m.replaceHintDocument}</p>
            <ReplaceZone
              action={`${LIBRARY}/${id}/replace`}
              csrf={session.csrfToken}
              version={a.version}
              accept={image ? ACCEPT.split(',').slice(0, 3).join(',') : 'application/pdf'}
              label={image ? m.replaceLabelImage : m.replaceLabelDocument}
              t={t}
            />
          </section>

          <section className="ws-card med-section" aria-labelledby="med-delete" id="delete">
            <h2 id="med-delete">{m.deleteHeading}</h2>
            {used > 0 ? (
              note === 'in-use' ? (
                <>
                  <RefusedState
                    t={t}
                    title={used === 1 ? m.deleteUsedOne : fill(m.deleteUsedMany, { n: used })}
                    items={usedItems}
                  />
                  <p className="ws-hint">{m.deleteUsedHelp}</p>
                </>
              ) : (
                <a className="ws-btn secondary" href={`${LIBRARY}/${id}?m=in-use#delete`}>
                  <Icon name="Delete" />
                  {m.deleteUsedButton}
                </a>
              )
            ) : (
              <InlineConfirm
                label={m.deleteButton}
                question={m.deleteQuestion}
                confirm={m.deleteButton}
                cancelHint={t.keepIt}
                icon={<Icon name="Delete" />}
              >
                {(submit) => (
                  <form method="post" action={`${LIBRARY}/${id}/delete`}>
                    <input type="hidden" name="csrf" value={session.csrfToken} />
                    {submit}
                  </form>
                )}
              </InlineConfirm>
            )}
          </section>
        </div>
      </div>
    </main>
  );
}
