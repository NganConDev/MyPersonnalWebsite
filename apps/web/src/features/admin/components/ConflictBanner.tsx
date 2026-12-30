import { Icon } from '@/features/design-system/icons';
import { InlineConfirm } from '@/features/workspace/components/InlineConfirm';
import { ZonedTime } from '@/features/workspace/components/ZonedTime';

import { type AdminCopy, type Lang } from '../copy';

/**
 * §5.3 "Changed elsewhere": the save was refused. Reload latest (discards, confirmed inline) or
 * Keep editing (leaves the owner's text in the form so it can be copied). Save stays refused
 * until reload. No diff in 005.
 */
export function ConflictBanner({
  t,
  changedAt,
  zone,
  lang,
  reloadHref,
  formId,
}: {
  t: AdminCopy;
  changedAt: string;
  zone: string;
  lang: Lang;
  /** The editor's own URL; a GET form reloads the saved version. */
  reloadHref: string;
  formId: string;
}) {
  const [before, after] = t.conflictTitle.split('{time}');
  return (
    <div className="ws-alert error adm-conflict" role="alert">
      <Icon name="Failed" />
      <div>
        <p>
          {before}
          <ZonedTime value={changedAt} zone={zone} lang={lang} timeOnly />
          {after}
        </p>
        <div className="adm-conflict-actions">
          <InlineConfirm
            label={t.reloadLatest}
            question={t.reloadQuestion}
            confirm={t.reloadLatest}
            cancelHint={t.keepIt}
            icon={<Icon name="Restore" />}
            tone="neutral"
          >
            {(submit) => (
              <form action={reloadHref} method="get">
                {submit}
              </form>
            )}
          </InlineConfirm>
          <a className="ws-btn secondary" href={`#${formId}`}>
            {t.keepEditing}
          </a>
        </div>
      </div>
    </div>
  );
}
