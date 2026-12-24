import { HomeBody } from '@/features/portfolio/components/HomeBody';
import { toContentSet } from '@/features/portfolio/map';
import { ErrorState } from '../admin/components/States';
import { adminCopy } from '../admin/copy';
import { forward } from '../workspace/forward';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '../workspace/server';
import { portfolioCopy } from './copy';
import { PreviewBar } from './PreviewBar';
import {
  previewLang,
  profilePreviewHref,
  profilePreviewOutcome,
  profilePreviewPath,
} from './preview';
import '../admin/admin.css';
import './portfolio.css';

/**
 * The home page as it will look once everything is published (design C12): the public home body
 * from `GET /owner/profile/preview`, which carries the profile and every item in any state, under
 * the preview bar. noindex, no-store and `frame-ancestors 'none'` come from the workspace layout
 * and proxy.
 */
export async function ProfilePreviewPage({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const lang = previewLang(sp.lang, ws);
  const t = adminCopy(ws);
  const p = portfolioCopy(ws);
  const pv = await forward(apiBase(), 'GET', profilePreviewPath(lang), await incomingNow());
  const out = profilePreviewOutcome(pv);
  const bar = (
    <PreviewBar
      p={p}
      lang={lang}
      wsLang={ws}
      zone={zone}
      langHref={profilePreviewHref}
      back="/workspace/portfolio/profile"
    />
  );
  if (out.kind !== 'ok') {
    return (
      <>
        {bar}
        <main className="ws-main pf-stack" id="main">
          <h1 className="ws-title">{p.pvTitle}</h1>
          {out.kind === 'empty' ? (
            <p>{p.pvProfileEmpty}</p>
          ) : (
            <ErrorState t={t} message={p.pvLoadFailed} retryHref={profilePreviewHref(lang)} />
          )}
        </main>
      </>
    );
  }
  return (
    <>
      {bar}
      <p className="ws-hint pf-previewnote">{p.pvProfileLinks}</p>
      <main className="ws-main" id="main" lang={lang}>
        <HomeBody set={toContentSet(out.portfolio)} locale={lang} />
      </main>
    </>
  );
}
