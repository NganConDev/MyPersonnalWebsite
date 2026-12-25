import type { ItemState, Visibility } from './status.ts';

export type Lifecycle =
  | 'publish'
  | 'schedule'
  | 'update'
  | 'changeTime'
  | 'cancelSchedule'
  | 'unpublish'
  | 'archive'
  | 'restore'
  | 'delete';

export type PanelActions = {
  /** The submit button of the main form. */
  primary: Extract<Lifecycle, 'publish' | 'schedule' | 'update' | 'restore'>;
  /** Secondary actions, in order; `confirm` ones use InlineConfirm. */
  secondary: { action: Lifecycle; confirm: boolean; link?: boolean }[];
  showFields: boolean;
};

/** §5.4 table. Delete only for drafts and archived items (C11). */
export function panelActions(state: ItemState, scheduleChosen = false): PanelActions {
  switch (state) {
    case 'draft':
      return {
        primary: scheduleChosen ? 'schedule' : 'publish',
        secondary: [
          { action: 'archive', confirm: true },
          { action: 'delete', confirm: true },
        ],
        showFields: true,
      };
    case 'scheduled':
      return {
        primary: 'update',
        secondary: [
          { action: 'changeTime', confirm: false, link: true },
          { action: 'cancelSchedule', confirm: true },
        ],
        showFields: true,
      };
    case 'published':
      return {
        primary: 'update',
        secondary: [
          { action: 'unpublish', confirm: true },
          { action: 'archive', confirm: true },
        ],
        showFields: true,
      };
    case 'archived':
      return {
        primary: 'restore',
        secondary: [{ action: 'delete', confirm: true }],
        showFields: false,
      };
  }
}

/**
 * Changing the slug of a published item redirects the old address (§5.4); a scheduled item will
 * redirect it once it publishes, so the note is shown for both.
 */
export function slugRedirects(state: ItemState, initial: string, next: string): boolean {
  return (state === 'published' || state === 'scheduled') && initial !== '' && initial !== next;
}

/** A schedule time in the past asks to publish now (§5.4). `at` and `now` are epoch ms. */
export function scheduleIsPast(at: number, now: number): boolean {
  return Number.isFinite(at) && at <= now;
}

export type Problem = { id: string; message: string; fieldId: string };

/** The id of the element a problem link focuses; falls back to the form when absent. */
export function problemTarget(p: Problem, exists: (id: string) => boolean, formId: string): string {
  return exists(p.fieldId) ? p.fieldId : formId;
}

/**
 * The draft panel's primary button posts `intent=publish` and the `when` radio decides: the server
 * action maps `publish` + `when=schedule` to `schedule` with this (no JavaScript needed).
 */
export function resolveIntent(intent: string, when: string | null): string {
  return intent === 'publish' && when === 'schedule' ? 'schedule' : intent;
}

/**
 * What the publish panel shows about visibility. The status badge and the "published but private"
 * hint always come from the stored (server) value; the radios keep the owner's pending choice.
 * A refused visibility change must therefore never look as if it had worked.
 */
export function panelVisibility(
  state: ItemState,
  stored: Visibility,
  choice?: Visibility,
): { badge: Visibility; radios: Visibility; hint: 'publishedPrivate' | 'publicLink' | null } {
  return {
    badge: stored,
    radios: choice ?? stored,
    hint: state !== 'published' ? null : stored === 'private' ? 'publishedPrivate' : 'publicLink',
  };
}

/**
 * Whether the collapsible publish panel is open (C9): always on a wide screen, and never closed
 * while a refused publish has a summary to show, so the problems are visible and focusable.
 */
export const panelOpen = (wide: boolean, hasProblems: boolean): boolean => wide || hasProblems;
