import type { Metadata } from 'next';
import { notFound, permanentRedirect } from 'next/navigation';

import { localize } from '@/content/load';
import type { Locale } from '@/content/model';
import { validLocale } from '@/features/design-system';
import { getProject } from '@/features/portfolio/api';
import { CaseStudyBody } from '@/features/portfolio/components/CaseStudyBody';
import { toProject } from '@/features/portfolio/map';
import { workLd } from '@/features/portfolio/seo';
import { JsonLd, meta, origin } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';

type Props = { params: Promise<{ locale: string; slug: string }> };

/** The project, an old slug's 308 followed to its current URL, or 404. */
async function find(locale: Locale, slug: string) {
  const result = await getProject(locale, slug);
  if (result.kind === 'redirect') permanentRedirect(`/${locale}/projects/${result.slug}`);
  return result.kind === 'ok' ? result.project : undefined;
}

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { locale, slug } = await params;
  if (!validLocale(locale)) return {};
  // The other language only when the API serves the project there too; asked in parallel.
  const other: Locale = locale === 'en' ? 'vi' : 'en';
  const otherRead = getProject(other, slug);
  otherRead.catch(() => undefined);
  const found = await find(locale, slug);
  if (!found) return {};
  const project = toProject(found);
  const alsoOther = (await otherRead).kind === 'ok';
  return meta(locale, `/projects/${slug}`, {
    title: localize(project.title, locale).text,
    description: localize(project.summary, locale).text,
    locales: alsoOther ? ['en', 'vi'] : [locale],
    type: 'article',
  });
}

export default async function CaseStudy({ params }: Props) {
  const { locale, slug } = await params;
  if (!validLocale(locale)) notFound();
  const found = await find(locale, slug);
  if (!found) notFound();
  const s = await site(locale);
  // The full record carries the case-study body; list summaries only say whether one exists.
  const project = toProject(found);
  const skills = new Map(s.set.skills.flatMap((g) => g.skills.map((k) => [k.id, k.name])));
  return (
    <>
      <JsonLd data={workLd(project, locale, await origin(), s.name?.text)} />
      <CaseStudyBody
        project={project}
        locale={locale}
        skills={skills}
        aboutHref={s.pages.about ? s.routes.about : undefined}
      />
    </>
  );
}
