import { getImageProps } from 'next/image';

import { localize } from '@/content/load';
import type { Locale, Media } from '@/content/model';

import { T } from '../text';

/** Width of the reading column; images never render wider. */
const SIZES = '(width >= 48rem) 45rem, 100vw';

/** A content image with intrinsic dimensions, so nothing shifts as it loads. */
export function Figure({
  media,
  locale,
  priority,
}: {
  media: Media;
  locale: Locale;
  priority?: boolean;
}) {
  const src = `/media/${media.file}`;
  const alt = media.decorative ? '' : localize(media.alt, locale).text;
  const image = media.file.endsWith('.svg') ? (
    // SVG is served as-is from /media with a sandboxing policy; the optimizer refuses SVG.
    // eslint-disable-next-line @next/next/no-img-element
    <img
      src={src}
      alt={alt}
      width={media.width}
      height={media.height}
      loading="lazy"
      decoding="async"
    />
  ) : (
    <OptimizedImage src={src} alt={alt} media={media} priority={priority} />
  );
  return (
    <figure className="figure">
      {image}
      {media.caption && (
        <T value={media.caption} locale={locale} as="figcaption" className="caption" />
      )}
    </figure>
  );
}

/**
 * next/image markup without its inline `style` attribute, which the nonce CSP blocks
 * (style-src has no 'unsafe-inline'). The stylesheet supplies `color: transparent`.
 */
function OptimizedImage({
  src,
  alt,
  media,
  priority,
}: {
  src: string;
  alt: string;
  media: Media;
  priority?: boolean;
}) {
  const { props } = getImageProps({
    src,
    alt,
    width: media.width,
    height: media.height,
    sizes: SIZES,
    priority,
  });
  const rest: Partial<typeof props> = { ...props };
  delete rest.style;
  // eslint-disable-next-line @next/next/no-img-element, jsx-a11y/alt-text
  return <img {...rest} />;
}
