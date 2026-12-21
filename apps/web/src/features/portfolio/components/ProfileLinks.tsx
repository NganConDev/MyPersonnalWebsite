import { shown } from '@/content/load';
import type { Locale, SocialProfile } from '@/content/model';

import { T } from '../text';
import { Icon } from '@/features/design-system/icons';

/** Verified profile links only, marked rel="me" so the profiles can link back. */
export function ProfileLinks({
  profiles,
  locale,
  external,
}: {
  profiles: SocialProfile[];
  locale: Locale;
  /** Hidden text that says the link leads to another site. */
  external: string;
}) {
  return profiles
    .filter((p) => p.link.verified && shown(p, locale))
    .map((p) => (
      <a key={p.link.url} className="text-link with-icon" href={p.link.url} rel="me">
        <T value={p.link.label} locale={locale} />
        <span className="sr-only"> ({external})</span>
        <Icon name="External" />
      </a>
    ));
}
