import type { MetadataRoute } from 'next';

import { getSitemap } from '@/features/portfolio/api';
import { sitemapEntries } from '@/features/portfolio/seo';
import { origin } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';

/** Pages from each language's portfolio; home date and projects from `/public/sitemap` (R6). */
export default async function sitemap(): Promise<MetadataRoute.Sitemap> {
  const [en, vi, api] = await Promise.all([site('en'), site('vi'), getSitemap()]);
  return sitemapEntries({ en: en.pages, vi: vi.pages }, api, await origin());
}
