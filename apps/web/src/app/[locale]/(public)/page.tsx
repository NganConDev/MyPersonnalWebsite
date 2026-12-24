import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { byRecency, featuredFirst, localize, shown } from '@/content/load';
import { Heading, ReadingColumn, Section, TextLink, validLocale } from '@/features/design-system';
import { Entries, EntryRow } from '@/features/portfolio/components/EntryRow';
import { projectHref } from '@/features/portfolio/evidence';
import { personLd } from '@/features/portfolio/seo';
import { JsonLd, meta, origin } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';
import { T } from '@/features/portfolio/text';

type Props = { params: Promise<{ locale: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { locale } = await params;
  if (!validLocale(locale)) return {};
  const profile = (await site(locale)).set.profile;
  return meta(locale, '', {
    description: localize(profile?.positioning, locale).text,
    type: 'profile',
  });
}

export default async function Home({ params }: Props) {
  const { locale } = await params;
  if (!validLocale(locale)) notFound();
  const { set, copy, routes, pages } = await site(locale);
  const profile = set.profile;
  if (!profile || !pages.home) notFound();
  const work = featuredFirst(set.projects.filter((p) => p.featured && shown(p, locale)));
  const roles = byRecency(set.experience.filter((e) => shown(e, locale))).slice(0, 3);
  return (
    <>
      <JsonLd data={personLd(set, locale, await origin())} />
      <ReadingColumn>
        <div className="opening">
          <Heading level={1}>
            <T value={profile.name} locale={locale} />
          </Heading>
          <T value={profile.role} locale={locale} as="p" className="role" />
          <T value={profile.positioning} locale={locale} as="p" />
          <div className="actions">
            {pages.contact && (
              <a className="action primary" href={routes.contact}>
                {copy.contact}
              </a>
            )}
            {pages.resume && (
              <a className="action secondary" href={routes.resume}>
                {copy.resume}
              </a>
            )}
          </div>
        </div>
      </ReadingColumn>

      {work.length > 0 && (
        <Section id="work" title={copy.selectedWork}>
          <Entries>
            {work.map((p) => (
              <EntryRow
                key={p.slug}
                title={<T value={p.title} locale={locale} />}
                meta={<T value={p.role} locale={locale} />}
                when={p.period}
                locale={locale}
                present={copy.present}
              >
                <T value={p.summary} locale={locale} as="p" />
                {p.caseStudy ? (
                  <p>
                    <TextLink href={projectHref(p, locale)}>{copy.readCaseStudy}</TextLink>
                  </p>
                ) : (
                  p.links.length > 0 && (
                    <p className="cluster">
                      {p.links.map((l) => (
                        <TextLink key={l.url} href={l.url}>
                          <T value={l.label} locale={locale} />
                        </TextLink>
                      ))}
                    </p>
                  )
                )}
              </EntryRow>
            ))}
          </Entries>
          {pages.projects && (
            <p>
              <TextLink href={routes.projects}>{copy.allProjects}</TextLink>
            </p>
          )}
        </Section>
      )}

      {roles.length > 0 && (
        <Section id="roles" title={copy.recentRoles}>
          <Entries>
            {roles.map((e) => (
              <EntryRow
                key={e.organization.en + e.period.start}
                title={<T value={e.title} locale={locale} />}
                meta={<T value={e.organization} locale={locale} />}
                when={e.period}
                locale={locale}
                present={copy.present}
              />
            ))}
          </Entries>
          <p>
            <TextLink href={routes.experience}>{copy.allExperience}</TextLink>
          </p>
        </Section>
      )}

      <Section id="about" title={copy.aboutBrief}>
        <T value={profile.bioShort} locale={locale} as="p" />
        <p>
          <TextLink href={routes.about}>{copy.moreAbout}</TextLink>
        </p>
      </Section>

      {pages.contact && (
        <section className="section closing" aria-label={copy.nextStep}>
          <ReadingColumn>
            <p className="lead">{copy.nextText}</p>
            <div className="actions">
              <a className="action primary" href={routes.contact}>
                {copy.contact}
              </a>
            </div>
          </ReadingColumn>
        </section>
      )}
    </>
  );
}
