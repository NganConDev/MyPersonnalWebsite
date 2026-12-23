import { Icon } from '@/features/design-system/icons';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';

import type { AdminCopy, Lang } from '../copy';
import { type ItemState, type Visibility, badgeModel } from '../status';

/**
 * §6.1: state icon + "State · Visibility". Success tint only for Published · Public; every other
 * combination is neutral (scheduled: info) and carries hidden text "not on the website".
 */
export function StatusBadge({
  state,
  visibility,
  t,
  scheduledFor,
  zone,
  lang,
}: {
  state: ItemState;
  visibility: Visibility;
  t: AdminCopy;
  /** ISO time; shown after "Scheduled" with its zone. */
  scheduledFor?: string | null;
  zone?: string;
  lang?: Lang;
}) {
  const m = badgeModel(state, visibility);
  return (
    <span
      className={`ws-pill adm-badge ${m.tone === 'ok' ? 'ok' : m.tone === 'info' ? 'adm-info' : 'unknown'}`}
    >
      <Icon name={m.icon} />
      <span>{t[m.stateKey]}</span>
      {state === 'scheduled' && scheduledFor && zone && lang && (
        <ZonedTime value={scheduledFor} zone={zone} lang={lang} />
      )}
      <span aria-hidden="true">·</span>
      <Icon name={m.visibilityIcon} />
      <span>{t[m.visibilityKey]}</span>
      {!m.onSite && <span className="adm-sr">, {t.notOnSite}</span>}
    </span>
  );
}
