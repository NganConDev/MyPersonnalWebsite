import { localize } from '@/content/load';
import type { Locale, Media } from '@/content/model';

import { imageAttrs } from '../image';
import { T } from '../text';

/** Width of the reading column; images never render wider. */
const SIZES = '(width >= 48rem) 45rem, 100vw';

/**
 * A content image with intrinsic dimensions, so nothing shifts as it loads. Bytes come from the
 * API's `/media` variants (R9), chosen by the browser from the srcset; there is no optimizer hop.
 */
export function Figure({
  media,
  locale,
  priority,
}: {
  media: Media;
  locale: Locale;
  priority?: boolean;
}) {
  // Content images come from the API; one without a served URL has nothing to show.
  if (!media.url) return null;
  const alt = media.decorative ? '' : localize(media.alt, locale).text;
  return (
    <figure className="figure">
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img
        alt={alt}
        {...imageAttrs({ ...media, url: media.url }, SIZES)}
        {...(priority
          ? { fetchPriority: 'high' as const }
          : { loading: 'lazy' as const, decoding: 'async' as const })}
      />
      {media.caption && (
        <T value={media.caption} locale={locale} as="figcaption" className="caption" />
      )}
    </figure>
  );
}
