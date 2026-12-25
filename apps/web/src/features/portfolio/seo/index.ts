import type { Metadata, MetadataRoute } from 'next';

import { siteOrigin } from '../../../config.ts';
import { localize, shown } from '../../../content/load.ts';
import type { ContentSet, Locale, Project } from '../../../content/model.ts';
import { available } from '../pages.ts';

/** Plan §9 and R7: what search engines and link previews see. Pure, so it is unit-tested. */

const LOCALES: Locale[] = ['en', 'vi'];
const OG_LOCALE: Record<Locale, string> = { en: 'en_US', vi: 'vi_VN' };

/** Only a production build with a valid SITE_URL may be indexed. */
export function indexable(appEnv: string, siteUrl: string | undefined) {
  return appEnv === 'production' && !!siteOrigin(siteUrl);
}

/** SITE_URL in production; elsewhere the request origin, which is never indexed. */
export function canonicalOrigin(
  appEnv: string,
  siteUrl: string | undefined,
  requestOrigin: string,
) {
  return (appEnv === 'production' && siteOrigin(siteUrl)) || requestOrigin;
}

export function pageMeta({
  origin,
  locale,
  path,
  title,
  description,
  siteName,
  index,
  locales = LOCALES,
  type = 'website',
  image,
}: {
  origin: string;
  locale: Locale;
  /** Locale-less path: '' for Home, '/about', '/projects/slug'. */
  path: string;
  title?: string;
  description?: string;
  siteName: string;
  index: boolean;
  locales?: Locale[];
  type?: 'website' | 'profile' | 'article';
  /** The approved share image (1200×630), as an absolute URL. */
  image?: { url: string; width: number; height: number; alt: string };
}): Metadata {
  const url = (l: Locale) => `${origin}/${l}${path}`;
  const languages: Record<string, string> = Object.fromEntries(locales.map((l) => [l, url(l)]));
  languages['x-default'] = url(locales.includes('en') ? 'en' : locale);
  return {
    ...(title && { title }),
    description,
    alternates: { canonical: url(locale), languages },
    openGraph: {
      type,
      url: url(locale),
      siteName,
      title: title ?? siteName,
      description,
      locale: OG_LOCALE[locale],
      alternateLocale: locales.filter((l) => l !== locale).map((l) => OG_LOCALE[l]),
      ...(image && { images: [image] }),
    },
    twitter: {
      card: image ? 'summary_large_image' : 'summary',
      title: title ?? siteName,
      description,
      ...(image && { images: [image] }),
    },
    robots: index ? undefined : { index: false, follow: false },
  };
}

type Ld = Record<string, unknown>;

/** ProfilePage with its Person, from the verified profile and verified profile links only. */
export function personLd(set: ContentSet, locale: Locale, origin: string): Ld | undefined {
  const profile = set.profile;
  if (!profile || !shown(profile, locale)) return undefined;
  const sameAs = set.social.filter((s) => s.link.verified).map((s) => s.link.url);
  const person: Ld = {
    '@type': 'Person',
    name: localize(profile.name, locale).text,
    jobTitle: localize(profile.role, locale).text,
    description: localize(profile.bioShort, locale).text,
    url: `${origin}/${locale}`,
    ...(sameAs.length > 0 && { sameAs }),
  };
  return {
    '@context': 'https://schema.org',
    '@type': 'ProfilePage',
    inLanguage: locale,
    mainEntity: person,
  };
}

export function workLd(project: Project, locale: Locale, origin: string, author?: string): Ld {
  return {
    '@context': 'https://schema.org',
    '@type': 'CreativeWork',
    name: localize(project.title, locale).text,
    description: localize(project.summary, locale).text,
    url: `${origin}/${locale}/projects/${project.slug}`,
    inLanguage: locale,
    dateCreated: project.period.start,
    ...(author && { author: { '@type': 'Person', name: author } }),
  };
}

/**
 * Every public route with content, in each language that shows it. Pages come from what each
 * language's portfolio has; the home date and the projects come from `/public/sitemap`.
 */
export function sitemapEntries(
  pagesOf: Record<Locale, ReturnType<typeof available>>,
  api: { path: string; updatedAt: string; locales: Locale[] }[],
  origin: string,
): MetadataRoute.Sitemap {
  const home = api.find((e) => e.path === '/')?.updatedAt;
  const routes: { path: string; locales: Locale[]; modified?: string }[] = [];
  const pages = ['', '/about', '/experience', '/projects', '/resume', '/contact'] as const;
  const keys = ['home', 'about', 'experience', 'projects', 'resume', 'contact'] as const;
  pages.forEach((path, i) => {
    const locales = LOCALES.filter((l) => pagesOf[l][keys[i]!]);
    if (locales.length) routes.push({ path, locales, modified: home });
  });
  for (const e of api) {
    if (!e.path.startsWith('/projects/')) continue;
    const locales = LOCALES.filter((l) => e.locales.includes(l));
    if (locales.length) routes.push({ path: e.path, locales, modified: e.updatedAt });
  }
  return routes.flatMap(({ path, locales, modified }) =>
    locales.map((l) => ({
      url: `${origin}/${l}${path}`,
      ...(modified && { lastModified: modified.slice(0, 10) }),
      alternates: {
        languages: Object.fromEntries(locales.map((x) => [x, `${origin}/${x}${path}`])),
      },
    })),
  );
}
