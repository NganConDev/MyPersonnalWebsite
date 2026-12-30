import 'server-only';

import type { Metadata } from 'next';
import { headers } from 'next/headers';

import { localize } from '@/content/load';
import type { Locale } from '@/content/model';

import { appEnv } from '../env';
import { site } from '../site';
import { canonicalOrigin, indexable, pageMeta } from './index';

/** Origin for absolute URLs: SITE_URL in production, else this request's own origin. */
export async function origin() {
  const h = await headers();
  const proto = h.get('x-forwarded-proto') === 'https' ? 'https' : 'http';
  const request = `${proto}://${h.get('host') ?? 'localhost'}`;
  return canonicalOrigin(appEnv(), process.env.SITE_URL, request);
}

export const isIndexable = () => indexable(appEnv(), process.env.SITE_URL);

/** generateMetadata body shared by every public page. */
export async function meta(
  locale: Locale,
  path: string,
  page: {
    title?: string;
    description?: string;
    locales?: Locale[];
    type?: 'website' | 'profile' | 'article';
  },
): Promise<Metadata> {
  const s = await site(locale);
  const base = await origin();
  const share = s.set.profile?.shareImage;
  return pageMeta({
    origin: base,
    image: share?.url
      ? {
          url: `${base}${share.url}`,
          width: share.width,
          height: share.height,
          alt: localize(share.alt, locale).text ?? '',
        }
      : undefined,
    locale,
    path,
    siteName: s.name?.text ?? s.copy.homeTitle,
    index: isIndexable(),
    ...page,
  });
}

/** A JSON-LD data block carrying the request's CSP nonce. */
export async function JsonLd({ data }: { data: Record<string, unknown> | undefined }) {
  if (!data) return null;
  const nonce = (await headers()).get('x-nonce') ?? undefined;
  return (
    <script
      type="application/ld+json"
      nonce={nonce}
      // Escaping '<' keeps content from closing the script element.
      dangerouslySetInnerHTML={{ __html: JSON.stringify(data).replace(/</g, '\\u003c') }}
    />
  );
}
