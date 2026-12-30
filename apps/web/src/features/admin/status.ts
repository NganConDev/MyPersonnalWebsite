import type { IconName } from '@/features/design-system/icons/inventory';

export type ItemState = 'draft' | 'scheduled' | 'published' | 'archived';
export type Visibility = 'public' | 'private';

export type BadgeModel = {
  state: ItemState;
  visibility: Visibility;
  icon: IconName;
  visibilityIcon: IconName;
  /** Pill tone: success only for Published · Public; scheduled is info; the rest neutral. */
  tone: 'ok' | 'info' | 'neutral';
  /** True only when the item is actually visible on the website. */
  onSite: boolean;
  stateKey: 'stateDraft' | 'stateScheduled' | 'statePublished' | 'stateArchived';
  visibilityKey: 'visPublic' | 'visPrivate';
};

const STATE = {
  draft: { icon: 'Draft', stateKey: 'stateDraft' },
  scheduled: { icon: 'Scheduled', stateKey: 'stateScheduled' },
  published: { icon: 'Healthy', stateKey: 'statePublished' },
  archived: { icon: 'Archived', stateKey: 'stateArchived' },
} as const satisfies Record<ItemState, { icon: IconName; stateKey: BadgeModel['stateKey'] }>;

/** §6.1: state icon and tone; every combination except Published · Public is "not on the website". */
export function badgeModel(state: ItemState, visibility: Visibility): BadgeModel {
  const onSite = state === 'published' && visibility === 'public';
  return {
    state,
    visibility,
    icon: STATE[state].icon,
    stateKey: STATE[state].stateKey,
    visibilityIcon: visibility === 'public' ? 'Public' : 'VisibilityPrivate',
    visibilityKey: visibility === 'public' ? 'visPublic' : 'visPrivate',
    tone: onSite ? 'ok' : state === 'scheduled' ? 'info' : 'neutral',
    onSite,
  };
}
