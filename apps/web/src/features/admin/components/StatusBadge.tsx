import { Icon } from '@/features/design-system/icons';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';

import type { AdminCopy, Lang } from '../copy';
import { type ItemState, type Visibility, badgeModel } from '../status';

type Scheduled = {
  state: 'scheduled';
  /** ISO time; shown after "Scheduled" with its zone. */
  scheduledFor: string;
  zone: string;
  lang: Lang;
};
type Other = {
  state: Exclude<ItemState, 'scheduled'>;
  scheduledFor?: undefined;
  zone?: undefined;
  lang?: undefined;
};

/** A scheduled badge always carries its time, zone and language (the types require them). */
export type StatusBadgeProps = { visibility: Visibility; t: AdminCopy } & (Scheduled | Other);

/**
 * §6.1: state icon + "State · Visibility". Success tint only for Published · Public; every other
 * combination is neutral (scheduled: info) and carries hidden text "not on the website".
 * The badge wraps onto a second line instead of overflowing narrow cells.
 */
export function StatusBadge(p: StatusBadgeProps) {
  return <BadgeView {...p} />;
}

/** Same badge for callers that may legitimately lack the time (the publish panel's loose props). */
export function BadgeView({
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
        <span className="ws-time">
          <ZonedTime value={scheduledFor} zone={zone} lang={lang} />
        </span>
      )}
      <span aria-hidden="true">·</span>
      <Icon name={m.visibilityIcon} />
      <span>{t[m.visibilityKey]}</span>
      {!m.onSite && <span className="adm-sr">, {t.notOnSite}</span>}
    </span>
  );
}
