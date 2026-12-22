import type { MetadataRoute } from 'next';

import { isIndexable, origin } from '@/features/portfolio/seo/server';

/** Plan §9: production allows the public routes; every other environment allows nothing. */
export default async function robots(): Promise<MetadataRoute.Robots> {
  if (!isIndexable()) return { rules: { userAgent: '*', disallow: '/' } };
  return {
    rules: { userAgent: '*', allow: '/', disallow: ['/dev/', '/status', '/api/', '/workspace'] },
    sitemap: `${await origin()}/sitemap.xml`,
  };
}
