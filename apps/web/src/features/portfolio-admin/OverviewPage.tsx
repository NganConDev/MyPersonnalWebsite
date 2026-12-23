import { Icon } from '@/features/design-system/icons';
import { ErrorState } from '../admin/components/States';
import { BadgeView } from '../admin/components/StatusBadge';
import { adminCopy, fill } from '../admin/copy';
import { ZonedTime } from '../workspace/components/ZonedTime';
import { currentSession, workspaceCopy } from '../workspace/server';
import { NoticeView } from './components/Notices';
import { portfolioCopy } from './copy';
import { loadList, loadOverview, loadResumes, loadSingleton } from './data';
import { notice } from './flow';
import { attentionOf, countText, isEmpty } from './overview';
import { LIST_TYPES, PORTFOLIO, editorHref, listHref, newHref, type ListKind } from './types';
import type { Meta, Resume, SkillGroup } from './wire';
import '../admin/admin.css';
import './portfolio.css';

type Params = Record<string, string | string[] | undefined>;

/** Portfolio overview (design §5.1): one Card of rows, one per section, in public-site order. */
export async function OverviewPage({ searchParams }: { searchParams: Promise<Params> }) {
  const sp = await searchParams;
  const { session } = await currentSession();
  const { lang, t: ws, zone } = await workspaceCopy();
  if (!session) return null;
  const t = adminCopy(lang);
  const p = portfolioCopy(lang);
  const [ov, profile, contact, resumes, skills] = await Promise.all([
    loadOverview(),
    loadSingleton('profile'),
    loadSingleton('contact'),
    loadResumes(),
    loadList('skills'),
  ]);
  if (!ov.ok) {
    return (
      <main className="ws-main pf-stack" id="main">
        <h1 className="ws-title">{p.title}</h1>
        <ErrorState
          t={t}
          message={ov.reason === 'unavailable' ? ws.unavailable : p.loadFailed}
          retryHref={PORTFOLIO}
        />
      </main>
    );
  }
  const o = ov.data;
  const count = (api: string) => o.counts.find((c) => c.type === api);
  const attn = (api: string) => {
    const n = attentionOf(o, api).length;
    return n > 0 ? (
      <span className="ws-pill warn">
        <Icon name="Warning" />
        {fill(p.attentionCount, { n })}
      </span>
    ) : null;
  };
  const badge = (m: Meta | null | undefined) =>
    m ? (
      <BadgeView
        state={m.state}
        visibility={m.visibility}
        t={t}
        scheduledFor={m.scheduledAt}
        zone={zone}
        lang={lang}
      />
    ) : (
      <span className="ws-hint">{p.cNone}</span>
    );
  const profileMeta = profile.ok ? (profile.data as Meta | null) : null;
  const contactMeta = contact.ok ? (contact.data as Meta | null) : null;
  const groups = skills.ok ? (skills.data as SkillGroup[]) : [];
  const skillCount = groups.reduce((n, g) => n + (g.skills?.length ?? 0), 0);
  const social = count('social-profiles');
  const byLocale = (l: 'en' | 'vi') =>
    resumes.ok ? (resumes.data as Resume[]).find((r) => r.locale === l) : undefined;

  const list = (kind: ListKind, name: string, add: string) => {
    const api = LIST_TYPES[kind].api;
    const c = count(api);
    return (
      <li className="pf-rowsum" key={kind}>
        <a className="ws-link pf-sumname" href={listHref(kind)}>
          {name}
        </a>
        <span className="pf-meta">
          {countText(c, p)}
          {attn(api)}
        </span>
        <span>
          {countText(c, p) === p.cNone && (
            <a className="ws-link" href={newHref(kind)}>
              {add}
            </a>
          )}
        </span>
      </li>
    );
  };

  return (
    <main className="ws-main pf-stack" id="main">
      <div className="ws-pagehead">
        <h1 className="ws-title">{p.title}</h1>
        <p className="ws-hint">{isEmpty(o) ? p.introEmpty : p.intro}</p>
      </div>
      <NoticeView m={notice(sp.m)} sp={sp} t={t} p={p} />
      {o.nextScheduled && (
        <p className="pf-meta">
          <Icon name="Scheduled" />
          <span>{p.nextScheduled}:</span>
          <a className="ws-link" href={nextHref(o.nextScheduled.type, o.nextScheduled.id)}>
            {o.nextScheduled.title || p.untitled}
          </a>
          <ZonedTime value={o.nextScheduled.at} zone={zone} lang={lang} />
        </p>
      )}
      <section className="ws-card" aria-label={p.overviewAria}>
        <ul className="pf-sumlist">
          <li className="pf-rowsum">
            <a className="ws-link pf-sumname" href={`${PORTFOLIO}/profile`}>
              {p.sProfile}
            </a>
            <span className="pf-meta">
              {badge(profileMeta)}
              {profileMeta?.updatedAt && (
                <span>
                  {p.updated.replace('{time}', '')}
                  <ZonedTime value={profileMeta.updatedAt} zone={zone} lang={lang} />
                </span>
              )}
            </span>
            <span />
          </li>
          <li className="pf-rowsum">
            <a className="ws-link pf-sumname" href={`${PORTFOLIO}/contact`}>
              {p.sContact}
            </a>
            <span className="pf-meta">
              {badge(contactMeta)}
              {social && <span>{countText(social, p)}</span>}
              {attn('social-profiles')}
            </span>
            <span />
          </li>
          {list('experience', p.sExperience, p.addExperience)}
          {list('education', p.sEducation, p.addEducation)}
          <li className="pf-rowsum">
            <a className="ws-link pf-sumname" href={listHref('skills')}>
              {p.sSkills}
            </a>
            <span className="pf-meta">
              {groups.length ? fill(p.cGroups, { n: groups.length, skills: skillCount }) : p.cNone}
              {attn('skill-groups')}
            </span>
            <span>
              {!groups.length && (
                <a className="ws-link" href={newHref('skills')}>
                  {p.addSkills}
                </a>
              )}
            </span>
          </li>
          {list('projects', p.sProjects, p.addProject)}
          <li className="pf-rowsum">
            <a className="ws-link pf-sumname" href={`${PORTFOLIO}/resume`}>
              {p.sResume}
            </a>
            <span className="pf-meta">
              {(['en', 'vi'] as const).map((l) => (
                <span key={l} lang={l}>
                  {l.toUpperCase()}{' '}
                  {byLocale(l) ? badge(byLocale(l)) : <span className="ws-hint">{p.noResume}</span>}
                </span>
              ))}
            </span>
            <span />
          </li>
        </ul>
      </section>
    </main>
  );
}

function nextHref(type: string, id: string): string {
  const kind = (Object.values(LIST_TYPES).find((x) => x.api === type)?.kind ??
    null) as ListKind | null;
  return kind ? editorHref(kind, id) : PORTFOLIO;
}
