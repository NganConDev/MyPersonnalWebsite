import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { featuredFirst, shown } from '@/content/load';
import { Heading, ReadingColumn, TextLink, validLocale } from '@/features/design-system';
import { Entries, EntryRow } from '@/features/portfolio/components/EntryRow';
import { projectHref } from '@/features/portfolio/evidence';
import { format } from '@/features/portfolio/copy';
import { meta } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';
import { T } from '@/features/portfolio/text';
import { Icon } from '@/features/design-system/icons';

type Props = { params: Promise<{ locale: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { locale } = await params;
  if (!validLocale(locale)) return {};
  const { copy, name } = await site(locale);
  return meta(locale, '/projects', {
    title: copy.projects,
    description: format(copy.describeProjects, { name: name?.text ?? '' }),
  });
}

export default async function Projects({ params }: Props) {
  const { locale } = await params;
  if (!validLocale(locale)) notFound();
  const { set, copy, pages } = await site(locale);
  if (!pages.projects) notFound();
  const projects = featuredFirst(set.projects.filter((p) => shown(p, locale)));
  const skillName = new Map(set.skills.flatMap((g) => g.skills.map((s) => [s.id, s.name])));
  return (
    <ReadingColumn>
      <div className="opening">
        <Heading level={1}>{copy.projects}</Heading>
      </div>
      <Entries>
        {projects.map((p) => (
          <EntryRow
            key={p.slug}
            id={p.slug}
            level={2}
            title={<T value={p.title} locale={locale} />}
            meta={<T value={p.role} locale={locale} />}
            when={p.period}
            locale={locale}
            present={copy.present}
          >
            <T value={p.summary} locale={locale} as="p" />
            {p.technologies.length > 0 && (
              <p className="meta technologies with-icon">
                <Icon name="Technologies" />
                <span>
                  <span className="sr-only">{copy.technologies}: </span>
                  {p.technologies.map((s) => skillName.get(s) ?? s).join(', ')}
                </span>
              </p>
            )}
            {(p.caseStudy || p.links.length > 0) && (
              <p className="cluster">
                {p.caseStudy && (
                  <TextLink href={projectHref(p, locale)}>{copy.readCaseStudy}</TextLink>
                )}
                {p.links.map((l) => (
                  <TextLink key={l.url} href={l.url}>
                    <T value={l.label} locale={locale} />
                  </TextLink>
                ))}
              </p>
            )}
          </EntryRow>
        ))}
      </Entries>
    </ReadingColumn>
  );
}
