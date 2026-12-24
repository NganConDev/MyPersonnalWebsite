import { notFound } from 'next/navigation';

import { Icon } from '@/features/design-system/icons';
import { CaseStudyBody } from '@/features/portfolio/components/CaseStudyBody';
import { toProject } from '@/features/portfolio/map';
import { adminCopy, fill } from '../admin/copy';
import { ErrorState } from '../admin/components/States';
import { forward } from '../workspace/forward';
import { ZonedTime } from '../workspace/components/ZonedTime';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '../workspace/server';
import { portfolioCopy } from './copy';
import { editorHref, itemId, kindOfApi } from './types';
import { previewHref, previewLang, previewOutcome, previewPath, previewType } from './preview';
import '../admin/admin.css';
import './portfolio.css';

type Params = Record<string, string | string[] | undefined>;

/**
 * Preview — not public (design §5.5, C12): the public page body from the saved draft under a bar.
 * noindex and no-store come from the workspace root layout and proxy; `frame-ancestors 'none'`
 * from the proxy CSP.
 * TODO(T027 preview endpoint): `GET /owner/projects/{id}/preview?locale=` is served by backend-005;
 * until it is merged the page tells the owner the preview is not ready.
 */
export async function PreviewPage({
  type,
  id: rawId,
  searchParams,
}: {
  type: string;
  id: string;
  searchParams: Promise<Params>;
}) {
  const api = previewType(type);
  const id = itemId(rawId);
  if (!api || !id) notFound();
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const lang = previewLang(sp.lang, ws);
  const t = adminCopy(ws);
  const p = portfolioCopy(ws);
  const incoming = await incomingNow();
  const pv = await forward(apiBase(), 'GET', previewPath(api, id, lang), incoming);
  const item =
    pv.status === 404 ? await forward(apiBase(), 'GET', `/owner/${api}/${id}`, incoming) : null;
  const out = previewOutcome(pv, item, lang);
  if (out.kind === 'gone') notFound();
  const kind = kindOfApi(api);
  const back = kind ? editorHref(kind, id) : '/workspace/portfolio';
  const updated =
    item && typeof (item.body as { updatedAt?: unknown } | null)?.updatedAt === 'string'
      ? (item.body as { updatedAt: string }).updatedAt
      : null;
  const language = lang === 'en' ? t.languageEn : t.languageVi;
  const bar = (
    <div className="pf-previewbar">
      <span className="ws-pill warn">
        <Icon name="Preview" />
        {p.pvBar}
      </span>
      <span className="pf-grow ws-hint">
        {out.kind === 'ok' && updated ? (
          <>
            {fill(p.pvSaved, { time: '' }).trim()}{' '}
            <ZonedTime value={updated} zone={zone} lang={ws} />
          </>
        ) : null}
      </span>
      <nav className="pf-langswitch" aria-label={p.pvLang}>
        {(['en', 'vi'] as const).map((l) => (
          <a
            key={l}
            className="ws-btn secondary"
            href={previewHref(type, id, l)}
            lang={l}
            aria-current={l === lang ? 'true' : undefined}
          >
            {l.toUpperCase()}
          </a>
        ))}
      </nav>
      <a className="ws-btn secondary" href={back}>
        <Icon name="Back" />
        {p.pvBack}
      </a>
    </div>
  );
  if (out.kind !== 'ok') {
    const msg =
      out.kind === 'omitted'
        ? fill(p.pvOmitted, { language, code: lang })
        : out.kind === 'notReady'
          ? p.pvNotReady
          : p.pvLoadFailed;
    return (
      <>
        {bar}
        <main className="ws-main pf-stack" id="main">
          <h1 className="ws-title">{p.pvTitle}</h1>
          {out.kind === 'omitted' ? (
            <p>{msg}</p>
          ) : (
            <ErrorState t={t} message={msg} retryHref={previewHref(type, id, lang)} />
          )}
        </main>
      </>
    );
  }
  return (
    <>
      {bar}
      <main id="main" lang={lang}>
        <CaseStudyBody project={toProject(out.project)} locale={lang} skills={new Map()} />
      </main>
    </>
  );
}
