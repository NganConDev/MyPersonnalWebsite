import { DataTable, type Column, type Filter } from '../admin/components/DataTable';
import { EmptyState, ErrorState } from '../admin/components/States';
import { BadgeView } from '../admin/components/StatusBadge';
import { adminCopy, fill } from '../admin/copy';
import { Icon } from '@/features/design-system/icons';
import { ZonedTime } from '../workspace/components/ZonedTime';
import { currentSession, workspaceCopy } from '../workspace/server';
import { moveItem, saveFeatured } from './actions';
import { NoticeView } from './components/Notices';
import { portfolioCopy, type PortfolioCopy } from './copy';
import { notice } from './flow';
import { loadList } from './data';
import { titleOf } from './forms';
import { featuredSlots } from './reorder';
import {
  LIST_TYPES,
  PORTFOLIO,
  editorHref,
  itemId,
  listHref,
  newHref,
  type ListKind,
} from './types';
import type { Item, Meta, Project, SkillGroup } from './wire';
import '../admin/admin.css';
import './portfolio.css';

type Params = Record<string, string | string[] | undefined>;
type Row = Item & { id: string; position: number };

const TITLE: Record<ListKind, keyof PortfolioCopy> = {
  experience: 'sExperience',
  education: 'sEducation',
  projects: 'sProjects',
  skills: 'sSkills',
  social: 'sSocial',
};
const NEW: Record<ListKind, keyof PortfolioCopy> = {
  experience: 'newExperience',
  education: 'newEducation',
  projects: 'newProject',
  skills: 'newSkills',
  social: 'newSocial',
};
const ADD: Record<ListKind, keyof PortfolioCopy> = {
  experience: 'addExperience',
  education: 'addEducation',
  projects: 'addProject',
  skills: 'addSkills',
  social: 'addSocial',
};

const STATES = ['draft', 'scheduled', 'published', 'archived'] as const;
const one = (v: string | string[] | undefined) => (typeof v === 'string' ? v : undefined);

/** Per-type list (design §5.2): one DataTable in public display order, with Move up/down. */
export async function ListPage({
  kind,
  searchParams,
  embedded = false,
}: {
  kind: ListKind;
  searchParams: Promise<Params>;
  /** Rendered inside another page (social profiles on Contact): no `<main>`, an h2. */
  embedded?: boolean;
}) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const t = adminCopy(lang);
  const p = portfolioCopy(lang);
  const base = embedded ? `${PORTFOLIO}/contact` : listHref(kind);
  const r = await loadList(kind);
  const Wrap = embedded ? 'section' : 'main';
  const wrapProps = embedded
    ? { className: 'pf-stack', 'aria-labelledby': 'pf-social-h' }
    : { className: 'ws-main pf-stack', id: 'main' };
  const H = embedded ? 'h2' : 'h1';
  const title = p[TITLE[kind]];

  if (!r.ok) {
    return (
      <Wrap {...wrapProps}>
        <H className="ws-title" id={embedded ? 'pf-social-h' : undefined}>
          {title}
        </H>
        <ErrorState
          t={t}
          message={r.reason === 'unavailable' ? ws.unavailable : p.loadFailed}
          retryHref={base}
        />
      </Wrap>
    );
  }
  const all = r.data as Row[];
  const state = one(sp.state);
  const rows = STATES.includes(state as (typeof STATES)[number])
    ? all.filter((i) => (i as Meta).state === state)
    : all;
  const count = (s: string) => all.filter((i) => (i as Meta).state === s).length;
  const filters: Filter[] = [
    { key: 'all', label: p.fAll, count: all.length, value: null },
    ...STATES.filter((s) => count(s) > 0 || s === state).map((s) => ({
      key: s,
      label: t[`state${s.charAt(0).toUpperCase()}${s.slice(1)}` as 'stateDraft'],
      count: count(s),
      value: s,
    })),
  ];
  const moved = (() => {
    const id = itemId(one(sp.moved) ?? '');
    const dir = one(sp.dir);
    return id && (dir === 'up' || dir === 'down') ? { id, dir: dir as 'up' | 'down' } : undefined;
  })();
  const nameOf = (i: Row) => titleOf(kind, i, lang) || p.untitled;
  const columns: Column<Row>[] = [
    {
      key: 'title',
      header: p.colTitle,
      render: (i) => (
        <a className="ws-link pf-sumname" href={editorHref(kind, i.id)}>
          {nameOf(i)}
        </a>
      ),
    },
    {
      key: 'status',
      header: p.colStatus,
      render: (i) => (
        <BadgeView
          state={(i as Meta).state}
          visibility={(i as Meta).visibility}
          t={t}
          scheduledFor={(i as Meta).scheduledAt}
          zone={zone}
          lang={lang}
        />
      ),
    },
    { key: 'lang', header: p.colLanguages, render: (i) => <Languages i={i} t={t} /> },
    ...(kind === 'skills'
      ? [
          {
            key: 'skills',
            header: p.colSkills,
            render: (i: Row) => <Skills g={i as unknown as SkillGroup} p={p} />,
          } satisfies Column<Row>,
        ]
      : []),
    {
      key: 'updated',
      header: p.colUpdated,
      render: (i) =>
        (i as Meta).updatedAt ? (
          <ZonedTime value={(i as Meta).updatedAt as string} zone={zone} lang={lang} dateOnly />
        ) : null,
    },
  ];
  const create = (
    <a className="ws-btn primary" href={newHref(kind)}>
      {p[NEW[kind]]}
    </a>
  );
  const empty = (
    <EmptyState
      message={p.listEmpty}
      action={
        <a className="ws-btn primary" href={newHref(kind)}>
          {p[ADD[kind]]}
        </a>
      }
    />
  );
  return (
    <Wrap {...wrapProps}>
      <div className="ws-pagehead pf-head">
        <H className="ws-title" id={embedded ? 'pf-social-h' : undefined}>
          {title}
        </H>
        {create}
      </div>
      {!embedded && <NoticeView m={notice(sp.m)} sp={sp} t={t} p={p} />}
      {kind === 'projects' && all.length > 0 && (
        <Featured
          projects={all as unknown as Project[]}
          csrf={session.csrfToken}
          t={t}
          p={p}
          lang={lang}
        />
      )}
      <DataTable<Row>
        caption={title}
        t={t}
        columns={columns}
        rows={rows}
        rowName={nameOf}
        filters={filters}
        base={base}
        query={{ state }}
        order={{ action: moveItem.bind(null, LIST_TYPES[kind].route), csrf: session.csrfToken }}
        empty={empty}
        moved={moved}
      />
    </Wrap>
  );
}

function Languages({ i, t }: { i: Row; t: ReturnType<typeof adminCopy> }) {
  const omitted = (i as { omittedLocales?: string[] }).omittedLocales ?? [];
  return (
    <span className="pf-meta">
      {(['en', 'vi'] as const).map((l) =>
        omitted.includes(l) ? (
          <span key={l} lang={l}>
            <s>{l.toUpperCase()}</s>
            <span className="adm-sr"> {t.langOmitted}</span>
          </span>
        ) : (
          <span key={l} lang={l}>
            {l.toUpperCase()}
          </span>
        ),
      )}
    </span>
  );
}

function Skills({ g, p }: { g: SkillGroup; p: PortfolioCopy }) {
  const n = g.skills?.length ?? 0;
  if (n === 0) return <span className="ws-hint">{p.noSkills}</span>;
  return (
    <details>
      <summary>{fill(p.skillsInGroup, { n })}</summary>
      <ul className="pf-skilltags">
        {g.skills.map((s) => (
          <li key={s.id} className="ws-pill unknown">
            {s.name}
          </li>
        ))}
      </ul>
    </details>
  );
}

/** Three ordered featured slots above the projects table (§5.2). */
function Featured({
  projects,
  csrf,
  t,
  p,
  lang,
}: {
  projects: Project[];
  csrf: string;
  t: ReturnType<typeof adminCopy>;
  p: PortfolioCopy;
  lang: 'en' | 'vi';
}) {
  const slots = featuredSlots(projects);
  const options = projects.filter((x) => x.state !== 'archived');
  return (
    <form
      action={saveFeatured}
      method="post"
      className="ws-card pf-featured"
      aria-labelledby="pf-feat-h"
    >
      <h2 id="pf-feat-h">{p.featuredHeading}</h2>
      <p className="ws-hint">{p.featuredHint}</p>
      <input type="hidden" name="csrf" value={csrf} />
      <div className="pf-slots">
        {slots.map((cur, i) => (
          <div className="ws-field" key={i}>
            <label htmlFor={`pf-slot${i + 1}`}>{fill(p.featuredSlot, { n: i + 1 })}</label>
            <select
              id={`pf-slot${i + 1}`}
              name={`slot${i + 1}`}
              className="ws-input"
              defaultValue={cur?.id ?? ''}
            >
              <option value="">{p.featuredNone}</option>
              {options.map((o) => (
                <option key={o.id} value={o.id}>
                  {titleOf('projects', o, lang) || o.slug}
                </option>
              ))}
            </select>
          </div>
        ))}
      </div>
      <div>
        <button className="ws-btn secondary" type="submit">
          <Icon name="Save" />
          {p.featuredSave}
        </button>
      </div>
      <span className="adm-sr">{t.featured}</span>
    </form>
  );
}
