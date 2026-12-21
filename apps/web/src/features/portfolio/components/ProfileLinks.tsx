import { shown } from '@/content/load';
import type { Locale, SocialProfile } from '@/content/model';

import { T } from '../text';

/** Verified profile links only, marked rel="me" so the profiles can link back. */
export function ProfileLinks({ profiles, locale }: { profiles: SocialProfile[]; locale: Locale }) {
  return profiles
    .filter((p) => p.link.verified && shown(p, locale))
    .map((p) => (
      <a key={p.link.url} className="text-link" href={p.link.url} rel="me">
        <T value={p.link.label} locale={locale} />
      </a>
    ));
}
