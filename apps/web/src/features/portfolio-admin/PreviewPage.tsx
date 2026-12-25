import { notFound } from 'next/navigation';

import { CaseStudyBody } from '@/features/portfolio/components/CaseStudyBody';
import { toProject } from '@/features/portfolio/map';
import { adminCopy, fill } from '../admin/copy';
import { ErrorState } from '../admin/components/States';
import { forward } from '../workspace/forward';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '../workspace/server';
import { portfolioCopy } from './copy';
import { PreviewBar } from './PreviewBar';
import { editorHref, itemId, kindOfApi } from './types';
import { previewHref, previewLang, previewOutcome, previewPath, previewType } from './preview';
import '../admin/admin.css';
import './portfolio.css';

type Params = Record<string, string | string[] | undefined>;

/**
 * Preview — not public (design §5.5, C12): the public page body from the saved draft under a bar.
 * noindex and no-store come from the workspace root layout and proxy; `frame-ancestors 'none'`
 * from the proxy CSP.
 * The preview is `GET /owner/projects/{id}/preview?locale=` (PublicProject shape).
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
    <PreviewBar
      p={p}
      lang={lang}
      wsLang={ws}
      zone={zone}
      langHref={(l) => previewHref(type, id, l)}
      back={back}
      saved={out.kind === 'ok' ? updated : null}
    />
  );
  if (out.kind !== 'ok') {
    const msg =
      out.kind === 'omitted' ? fill(p.pvOmitted, { language, code: lang }) : p.pvLoadFailed;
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
      <main className="ws-main" id="main" lang={lang}>
        <CaseStudyBody
          project={toProject(out.project)}
          locale={lang}
          skills={new Map(out.project.skills.map((k) => [k.id, k.name]))}
        />
      </main>
    </>
  );
}
