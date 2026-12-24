import Link from 'next/link';
import { Icon } from '@/features/design-system/icons';
import { PublishPanel } from '../admin/components/PublishPanel';
import { ErrorState } from '../admin/components/States';
import { adminCopy, fill } from '../admin/copy';
import { formatSize } from '../admin/upload';
import { isMediaPage } from '../media/media-flow';
import { forward } from '../workspace/forward';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '../workspace/server';
import { NoticeView } from './components/Notices';
import { resumeAction } from './actions';
import { portfolioCopy } from './copy';
import { loadResumes } from './data';
import { notice } from './flow';
import { PORTFOLIO } from './types';
import type { Resume } from './wire';
import '../admin/admin.css';
import './portfolio.css';

type Params = Record<string, string | string[] | undefined>;

/** Résumé (design §5.8): one card per language; choose the PDF, name the download, publish. */
export async function ResumePage({ searchParams }: { searchParams: Promise<Params> }) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const t = adminCopy(lang);
  const p = portfolioCopy(lang);
  const here = `${PORTFOLIO}/resume`;
  const r = await loadResumes();
  if (!r.ok) {
    return (
      <main className="ws-main pf-stack" id="main">
        <h1 className="ws-title">{p.rTitle}</h1>
        <ErrorState
          t={t}
          message={r.reason === 'unavailable' ? ws.unavailable : p.loadFailed}
          retryHref={here}
        />
      </main>
    );
  }
  // The PDFs in the library (first page), for the select.
  const lib = await forward(apiBase(), 'GET', '/owner/media?kind=document', await incomingNow());
  const docs = lib.status === 200 && isMediaPage(lib.body) ? lib.body.items : [];
  const by = (l: 'en' | 'vi') => (r.data as Resume[]).find((x) => x.locale === l);
  return (
    <main className="ws-main pf-stack" id="main">
      <a className="ws-link" href={PORTFOLIO}>
        <Icon name="Back" /> {p.backTo.replace('{name}', p.title)}
      </a>
      <div className="ws-pagehead">
        <h1 className="ws-title">{p.rTitle}</h1>
        <p className="ws-hint">{p.rIntro}</p>
      </div>
      <NoticeView m={notice(sp.m)} sp={sp} t={t} p={p} />
      <div className="pf-resumes">
        {(['en', 'vi'] as const).map((l) => {
          const cur = by(l);
          const name = l === 'en' ? t.english : t.vietnamese;
          const formId = `pf-resume-${l}`;
          const file = cur ? docs.find((d) => d.id === cur.mediaId) : undefined;
          return (
            <section
              key={l}
              className="ws-card pf-resume"
              aria-labelledby={`${formId}-h`}
              lang={lang}
            >
              <h2 id={`${formId}-h`}>{name}</h2>
              <form id={formId} action={resumeAction} className="pf-form">
                <input type="hidden" name="csrf" value={session.csrfToken} />
                <input type="hidden" name="locale" value={l} />
                {cur && (
                  <p className="ws-hint">
                    {file ? `${file.originalName} · ${formatSize(file.bytes)}` : cur.filename}
                  </p>
                )}
                {!cur && <p className="ws-hint">{fill(p.rNone, { language: name })}</p>}
                <div className="ws-field">
                  <label htmlFor={`${formId}-file`}>{p.rFile}</label>
                  <select
                    id={`${formId}-file`}
                    name="mediaId"
                    className="ws-input"
                    defaultValue={cur?.mediaId ?? ''}
                  >
                    <option value="">{p.rChoose}</option>
                    {docs.map((d) => (
                      <option key={d.id} value={d.id}>
                        {d.originalName}
                      </option>
                    ))}
                  </select>
                  {docs.length === 0 && <p className="ws-hint">{p.rNoDocs}</p>}
                  <Link className="ws-link" href="/workspace/media?kind=document" prefetch={false}>
                    {p.rUploadLink}
                  </Link>
                </div>
                <div className="ws-field">
                  <label htmlFor={`${formId}-name`}>{p.rFilename}</label>
                  <input
                    id={`${formId}-name`}
                    name="filename"
                    className="ws-input"
                    defaultValue={cur?.filename ?? `resume-${l}.pdf`}
                    maxLength={120}
                    aria-describedby={`${formId}-name-h`}
                  />
                  <p className="ws-hint" id={`${formId}-name-h`}>
                    {p.rFilenameHint}
                  </p>
                </div>
                <div className="ws-field">
                  <label htmlFor={`${formId}-on`}>{p.rUpdatedOn}</label>
                  <input
                    id={`${formId}-on`}
                    name="updatedOn"
                    type="date"
                    className="ws-input"
                    defaultValue={cur?.updatedOn ?? ''}
                  />
                </div>
                <button className="ws-btn secondary" type="submit" name="intent" value="save">
                  <Icon name="Save" />
                  {p.rSave}
                </button>
              </form>
              {cur && (
                <PublishPanel
                  t={t}
                  lang={lang}
                  zone={zone}
                  csrf={session.csrfToken}
                  hidden={{ locale: l, id: cur.id, version: String(cur.version) }}
                  state={cur.state}
                  visibility={cur.visibility}
                  actions={{ main: resumeAction, unpublish: resumeAction, archive: resumeAction }}
                  at={cur.state === 'published' ? cur.publishedAt : cur.updatedAt}
                  editorFormId={formId}
                  idBase={`pf-panel-${l}`}
                  compact
                  headingLevel={3}
                />
              )}
            </section>
          );
        })}
      </div>
    </main>
  );
}
