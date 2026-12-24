import { notFound } from 'next/navigation';

import { Heading, ReadingColumn, Section, TextLink } from '@/features/design-system';
import { Icon } from '@/features/design-system/icons';
import { portfolioCopy as publicCopy, period } from '@/features/portfolio/copy';
import { adminCopy, fill } from '../admin/copy';
import { ErrorState } from '../admin/components/States';
import { forward } from '../workspace/forward';
import { ZonedTime } from '../workspace/components/ZonedTime';
import { apiBase, currentSession, incomingNow, workspaceCopy } from '../workspace/server';
import { portfolioCopy } from './copy';
import { editorHref, itemId, kindOfApi } from './types';
import {
  previewHref,
  previewLang,
  previewOutcome,
  previewPath,
  previewType,
  type PreviewProject,
} from './preview';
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
        <Body project={out.project} lang={lang} />
      </main>
    </>
  );
}

/** The public case-study body (003 markup and classes), from the public project shape. */
function Body({ project, lang }: { project: PreviewProject; lang: 'en' | 'vi' }) {
  const copy = publicCopy[lang];
  const cs = project.caseStudy;
  const ext = (url: string, label: string) => (
    <TextLink key={url} href={url} target="_blank" rel="noreferrer">
      {label}
    </TextLink>
  );
  return (
    <>
      <ReadingColumn>
        <div className="opening">
          <Heading level={1}>{project.title || project.slug}</Heading>
          {project.summary && <p>{project.summary}</p>}
        </div>
      </ReadingColumn>
      <Section id="overview" title={copy.overview}>
        <dl className="facts">
          {project.role && (
            <div>
              <dt className="with-icon">
                <Icon name="Role" />
                {copy.role}
              </dt>
              <dd>{project.role}</dd>
            </div>
          )}
          <div>
            <dt className="with-icon">
              <Icon name="Period" />
              {copy.period}
            </dt>
            <dd>
              {period(
                { start: project.startMonth, end: project.endMonth ?? 'present' },
                lang,
                copy.present,
              )}
            </dd>
          </div>
          {cs.team && (
            <div>
              <dt className="with-icon">
                <Icon name="Team" />
                {copy.team}
              </dt>
              <dd>{cs.team}</dd>
            </div>
          )}
          {project.skills.length > 0 && (
            <div>
              <dt className="with-icon">
                <Icon name="Technologies" />
                {copy.technologies}
              </dt>
              <dd className="cluster">
                {project.skills.map((s) => (
                  <span key={s}>{s}</span>
                ))}
              </dd>
            </div>
          )}
        </dl>
      </Section>
      {cs.context.length > 0 && (
        <Section id="context" title={copy.context}>
          {cs.context.map((x, i) => (
            <p key={i}>{x}</p>
          ))}
        </Section>
      )}
      {(cs.architecture.length > 0 || cs.diagrams.length > 0) && (
        <Section id="architecture" title={copy.architecture}>
          {cs.architecture.map((x, i) => (
            <p key={i}>{x}</p>
          ))}
          {cs.diagrams.map((m) => (
            <Shot key={m.id} m={m} />
          ))}
        </Section>
      )}
      {cs.challenges.length > 0 && (
        <Section id="challenges" title={copy.challenges}>
          {cs.challenges.map((c, i) => (
            <dl key={i} className="facts">
              <div>
                <dt>{copy.challenge}</dt>
                <dd>{c.challenge}</dd>
              </div>
              <div>
                <dt>{copy.solution}</dt>
                <dd>{c.solution}</dd>
              </div>
            </dl>
          ))}
        </Section>
      )}
      {cs.screenshots.length > 0 && (
        <Section id="screenshots" title={copy.screenshots}>
          {cs.screenshots.map((m) => (
            <Shot key={m.id} m={m} />
          ))}
        </Section>
      )}
      {cs.results.length > 0 && (
        <Section id="results" title={copy.results}>
          <ul className="contributions">
            {cs.results.map((r, i) => (
              <li key={i}>{r.text}</li>
            ))}
          </ul>
        </Section>
      )}
      {project.links.length > 0 && (
        <Section id="links" title={copy.links}>
          <p className="cluster">{project.links.map((l) => ext(l.url, l.label || l.url))}</p>
        </Section>
      )}
    </>
  );
}

function Shot({ m }: { m: PreviewProject['caseStudy']['screenshots'][number] }) {
  return (
    <figure className="figure">
      {/* eslint-disable-next-line @next/next/no-img-element -- owner preview bytes come from the media API */}
      <img
        src={m.url}
        alt={m.alt ?? ''}
        width={m.width ?? undefined}
        height={m.height ?? undefined}
        loading="lazy"
      />
      {m.caption && <figcaption className="caption">{m.caption}</figcaption>}
    </figure>
  );
}
