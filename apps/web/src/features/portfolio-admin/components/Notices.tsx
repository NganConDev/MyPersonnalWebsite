import type { AdminCopy } from '../../admin/copy';
import { fill } from '../../admin/copy';
import { RefusedState } from '../../admin/components/States';
import { Alert } from '../../workspace/components/Alert';
import type { PortfolioCopy } from '../copy';
import { type Notice, decodeProblems, decodeUsedBy } from '../flow';
import { problemMessage } from '../summary';
import { kindLabel } from '../../media/media-flow';

/** The redirect notice above a page (`?m=`), in the owner's language. */
export function NoticeView({
  m,
  sp,
  t,
  p,
}: {
  m: Notice | null;
  sp: Record<string, string | string[] | undefined>;
  t: AdminCopy;
  p: PortfolioCopy;
}) {
  if (!m) return null;
  const info: Partial<Record<Notice, keyof PortfolioCopy>> = {
    created: 'nCreated',
    saved: 'nSaved',
    published: 'nPublished',
    'published-private': 'nPublishedPrivate',
    scheduled: 'nScheduled',
    unpublished: 'nUnpublished',
    archived: 'nArchived',
    restored: 'nRestored',
    deleted: 'nDeleted',
    cancelled: 'nCancelled',
    'resume-saved': 'rSaved',
    'featured-saved': 'featuredSaved',
  };
  const error: Partial<Record<Notice, keyof PortfolioCopy>> = {
    failed: 'nFailed',
    unavailable: 'nUnavailable',
    gone: 'nGone',
    'invalid-transition': 'nInvalidTransition',
    'featured-invalid': 'featuredInvalid',
  };
  if (m === 'in-use') {
    const used = decodeUsedBy(sp.u);
    return (
      <>
        <RefusedState
          t={t}
          title={used.length === 1 ? p.nInUseOne : fill(p.nInUseTitle, { n: used.length || '' })}
          items={used.map((u) => ({
            label: `${kindLabel(u.kind)} · ${u.title || p.untitled}`,
          }))}
        />
        <p className="ws-hint">{p.nInUseHelp}</p>
      </>
    );
  }
  if (m === 'refused') {
    const problems = decodeProblems(sp.p);
    return (
      <RefusedState
        t={t}
        title={p.rRefused}
        items={problems.map((x) => ({ label: problemMessage(x, t, p) }))}
      />
    );
  }
  if (m === 'conflict') {
    return <Alert kind="error">{t.conflictTitle.replace('{time}', '')}</Alert>;
  }
  if (m === 'featured-stale') {
    return (
      <Alert kind="error">
        {fill(p.featuredStale, {
          n: typeof sp.n === 'string' ? sp.n.slice(0, 1) : '',
          name: typeof sp.name === 'string' ? sp.name.slice(0, 80) : '',
        })}
      </Alert>
    );
  }
  const e = error[m];
  if (e) return <Alert kind="error">{fill(p[e], { state: '' })}</Alert>;
  const i = info[m];
  return i ? <Alert kind="info">{p[i]}</Alert> : null;
}
