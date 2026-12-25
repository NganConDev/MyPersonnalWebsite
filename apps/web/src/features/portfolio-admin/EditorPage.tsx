import { notFound } from 'next/navigation';
import type { ReactNode } from 'react';

import { BadgeView } from '../admin/components/StatusBadge';
import { ErrorState } from '../admin/components/States';
import { adminCopy } from '../admin/copy';
import { Icon } from '@/features/design-system/icons';
import { parsePicked } from '../media/media-flow';
import { ADD_FIELDS, PICKABLE, addId, parseIds, toCsv } from './image-list';
import { currentSession, requestNow, workspaceCopy } from '../workspace/server';
import { NoticeView } from './components/Notices';
import { ItemEditor, type EditorModel } from './components/ItemEditor';
import { portfolioCopy, type PortfolioCopy } from './copy';
import { isSingleton, notice } from './flow';
import { titleOf, valuesOf } from './forms';
import { loadImage, loadImages, loadItem, loadRelated, loadSingleton } from './data';
import { attentionProblems } from './problems';
import { defaultSchedule, utcToLocal } from './schedule';
import { profilePreviewHref } from './preview';
import { LIST_TYPES, PORTFOLIO, editorHref, listPageHref, type Kind } from './types';
import type { Item, Meta } from './wire';
import '../admin/admin.css';
import './portfolio.css';

type Params = Record<string, string | string[] | undefined>;

const SECTION: Record<Kind, keyof PortfolioCopy> = {
  experience: 'sExperience',
  education: 'sEducation',
  projects: 'sProjects',
  skills: 'sSkills',
  social: 'sSocial',
  profile: 'sProfile',
  contact: 'sContact',
};
const NEW: Partial<Record<Kind, keyof PortfolioCopy>> = {
  experience: 'newExperience',
  education: 'newEducation',
  projects: 'newProject',
  skills: 'newSkills',
  social: 'newSocial',
};

const EMPTY_META: Meta = { state: 'draft', visibility: 'private', version: 0, attention: [] };

/**
 * One editor page for every portfolio type (design §5.3): loads the item, resolves picked images,
 * and hands a serialisable model to the client editor. `id` null means a new item (or a singleton).
 */
export async function EditorPage({
  kind,
  id,
  searchParams,
  after,
}: {
  kind: Kind;
  id: string | null;
  searchParams: Promise<Params>;
  /** More sections inside the page's `<main>` (social profiles on Contact). */
  after?: ReactNode;
}) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const t = adminCopy(lang);
  const p = portfolioCopy(lang);
  const singleton = isSingleton(kind);
  const backHref = singleton ? PORTFOLIO : listPageHref(kind);
  const backLabel = singleton ? p.title : p[SECTION[kind]];

  let item: Item | null = null;
  if (singleton) {
    const r = await loadSingleton(kind);
    if (!r.ok)
      return (
        <Failure
          back={{ href: backHref, label: backLabel }}
          t={t}
          msg={r.reason === 'unavailable' ? ws.unavailable : p.loadFailed}
          retry={`${PORTFOLIO}/${kind}`}
          p={p}
        />
      );
    item = r.data;
  } else if (id) {
    const r = await loadItem(kind, id);
    if (!r.ok && r.reason === 'gone') notFound();
    if (!r.ok)
      return (
        <Failure
          back={{ href: backHref, label: backLabel }}
          t={t}
          msg={r.reason === 'unavailable' ? ws.unavailable : p.loadFailed}
          retry={editorHref(kind, id)}
          p={p}
        />
      );
    item = r.data;
  }

  const meta = (item as Meta | null) ?? EMPTY_META;
  const values = valuesOf(kind, item);
  const here = singleton ? `${PORTFOLIO}/${kind}` : id ? editorHref(kind, id) : `${backHref}/new`;

  // Images (profile): the stored ones, replaced by one just picked in the library (no-JS path).
  const imageFields = kind === 'profile' ? (['portraitId', 'shareImageId'] as const) : [];
  const allowed = PICKABLE.filter((f) =>
    kind === 'profile'
      ? f === 'portraitId' || f === 'shareImageId'
      : kind === 'projects' && f.startsWith('add'),
  );
  const picked = allowed.length ? parsePicked(sp, allowed) : null;
  // Only an image the API confirms (images only: a document answers null) is ever used.
  const pickedImage = picked ? await loadImage(picked.id) : null;
  if (picked && pickedImage) {
    if (picked.field === ADD_FIELDS.screenshots)
      values.keepScreenshots = toCsv(addId(parseIds(values.keepScreenshots), picked.id));
    else if (picked.field === ADD_FIELDS.diagrams)
      values.keepDiagrams = toCsv(addId(parseIds(values.keepDiagrams), picked.id));
    else values[picked.field] = picked.id;
  }
  const many = (csv: string | undefined) =>
    Promise.all(
      parseIds(csv).map(
        async (i) => (await loadImage(i)) ?? { id: i, name: i, thumbUrl: '', hasAlt: false },
      ),
    );
  const shots = kind === 'projects' ? await many(values.keepScreenshots) : [];
  const diagrams = kind === 'projects' ? await many(values.keepDiagrams) : [];
  const chosen: Record<string, Awaited<ReturnType<typeof loadImage>>> = {};
  for (const f of imageFields) chosen[f] = values[f] ? await loadImage(values[f] as string) : null;
  for (const f of imageFields) if (values[f] && !chosen[f]) values[f] = '';
  const images = kind === 'profile' || kind === 'projects' ? await loadImages() : [];
  const related = await loadRelated(
    { skills: kind === 'experience' || kind === 'projects', projects: kind === 'experience' },
    lang,
  );

  const title = item ? titleOf(kind, item, lang) : '';
  const heading = id || singleton ? title || p.untitled : p[NEW[kind] ?? 'untitled'];
  const slug = kind === 'projects' ? (values.slug ?? '') : '';
  const published = meta.state === 'published' && meta.visibility === 'public';
  const project = kind === 'projects' && id;
  const model: EditorModel = {
    kind,
    id,
    version: meta.version,
    state: meta.state,
    visibility: meta.visibility,
    at:
      meta.state === 'published'
        ? (meta.publishedAt ?? null)
        : meta.state === 'scheduled'
          ? (meta.scheduledAt ?? null)
          : meta.state === 'archived'
            ? (meta.updatedAt ?? null)
            : null,
    scheduledAt: meta.scheduledAt ?? null,
    initial: values,
    csrf: session.csrfToken,
    lang,
    zone,
    hasZone: zone !== 'UTC',
    scheduleDefault: meta.scheduledAt
      ? utcToLocal(meta.scheduledAt, zone)
      : defaultSchedule(requestNow(), zone),
    here,
    slugPrefixes:
      kind === 'projects'
        ? (['en', 'vi'] as const).map((l) => `/${l}${LIST_TYPES.projects.publicPrefix}`)
        : undefined,
    slugPrefix: kind === 'projects' ? `/${lang}${LIST_TYPES.projects.publicPrefix}` : undefined,
    earlierSlugs: (item as { earlierSlugs?: string[] } | null)?.earlierSlugs,
    publicHref: published && project && slug ? `/${lang}/projects/${slug}` : undefined,
    previewHref: project
      ? `/workspace/preview/projects/${id}?lang=${lang}`
      : kind === 'profile'
        ? profilePreviewHref(lang)
        : undefined,
    attention: attentionProblems((meta as { attention?: unknown }).attention),
    related,
    pickers: {
      images,
      chosen,
      shots,
      diagrams,
      returnTo: here,
      uploadAction: '/workspace/media/upload',
    },
    singleton,
  };

  return (
    <main className="ws-main pf-stack" id="main">
      <a className="ws-link" href={backHref}>
        <Icon name="Back" /> {p.backTo.replace('{name}', backLabel)}
      </a>
      <div className="ws-pagehead pf-head">
        <h1 className="ws-title">{heading}</h1>
        {(id || singleton) && (
          <BadgeView
            state={meta.state}
            visibility={meta.visibility}
            t={t}
            scheduledFor={meta.scheduledAt}
            zone={zone}
            lang={lang}
          />
        )}
      </div>
      {kind === 'projects' && (
        <nav aria-label={p.sectionsNav} className="pf-jump">
          <a className="ws-link" href="#basics">
            {p.secBasics}
          </a>
          <a className="ws-link" href="#case-study">
            {p.secCaseStudy}
          </a>
          <a className="ws-link" href="#links">
            {p.secLinks}
          </a>
        </nav>
      )}
      <ItemEditor m={model} t={t} p={p}>
        <NoticeView m={notice(sp.m)} sp={sp} t={t} p={p} />
      </ItemEditor>
      {after}
    </main>
  );
}

function Failure({
  back,
  t,
  msg,
  retry,
  p,
}: {
  back: { href: string; label: string };
  t: ReturnType<typeof adminCopy>;
  msg: string;
  retry: string;
  p: PortfolioCopy;
}) {
  return (
    <main className="ws-main pf-stack" id="main">
      <a className="ws-link" href={back.href}>
        <Icon name="Back" /> {p.backTo.replace('{name}', back.label)}
      </a>
      <ErrorState t={t} message={msg} retryHref={retry} />
    </main>
  );
}
