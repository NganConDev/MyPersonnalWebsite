import { Icon } from '@/features/design-system/icons';
import { Pill } from '@/features/workspace/components/Alert';

import { type OwnerMedia, altStatus } from '../media-flow';
import type { MediaCopy } from '../copy';

/** "Use {name}" → "Use ": the action word as a hidden prefix, so the name is the visible text (WCAG 2.5.3). */
const actionPrefix = (template: string) => template.split('{name}')[0] ?? '';

/** The thumbnail well: the smallest variant for an image, the file icon for a PDF. */
export function Thumb({ m, t }: { m: OwnerMedia; t: MediaCopy }) {
  return (
    <span className="adm-thumb med-thumb">
      {m.thumbnailUrl ? (
        // Owner-only bytes through the edge (`/api/*`); the file name beside it names the file.
        // eslint-disable-next-line @next/next/no-img-element
        <img
          src={m.thumbnailUrl}
          alt=""
          width={m.width ?? undefined}
          height={m.height ?? undefined}
          loading="lazy"
        />
      ) : (
        <>
          <Icon name="Resume" />
          <span className="adm-sr">{t.documentType}</span>
        </>
      )}
    </span>
  );
}

/** The alt-text pill under a tile or in a list row. */
export function AltPill({ m, t }: { m: OwnerMedia; t: MediaCopy }) {
  const a = altStatus(m);
  if (a === 'missing')
    return (
      <Pill kind="warn" icon="Warning">
        {t.noAlt}
      </Pill>
    );
  if (a === 'decorative')
    return (
      <Pill kind="unknown" icon="Info">
        {t.decorative}
      </Pill>
    );
  return null;
}

/** §5.6 grid tile: a link to the detail page, or back to the form that asked (pick mode). */
export function MediaTile({
  m,
  href,
  pick,
  t,
}: {
  m: OwnerMedia;
  href: string;
  pick: boolean;
  t: MediaCopy;
}) {
  return (
    <li>
      <a className="adm-tile med-tile" href={href} title={m.originalName}>
        <Thumb m={m} t={t} />
        {pick && <span className="adm-sr">{actionPrefix(t.pickUse)}</span>}
        <span className="adm-tile-name">{m.originalName}</span>
        <AltPill m={m} t={t} />
      </a>
    </li>
  );
}
