import type { MetadataRoute } from 'next';

import { content } from '@/content';
import { sitemapEntries } from '@/features/portfolio/seo';
import { origin } from '@/features/portfolio/seo/server';

export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  return sitemapEntries(content().set, await origin());
}
