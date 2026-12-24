import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { byRecency, localize, shown } from '@/content/load';
import { Heading, ReadingColumn, Section, TextLink, validLocale } from '@/features/design-system';
import { Entries, EntryRow } from '@/features/portfolio/components/EntryRow';
import { projectHref, roleId } from '@/features/portfolio/evidence';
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
  return meta(locale, '/experience', {
    title: copy.experience,
    description: format(copy.describeExperience, { name: name?.text ?? '' }),
  });
}

export default async function Experience({ params }: Props) {
  const { locale } = await params;
  if (!validLocale(locale)) notFound();
  const { set, copy, pages } = await site(locale);
  if (!pages.experience) notFound();
  const roles = byRecency(set.experience.filter((e) => shown(e, locale)));
  const education = set.education.filter((e) => shown(e, locale));
  const skillName = new Map(set.skills.flatMap((g) => g.skills.map((s) => [s.id, s.name])));
  const text = (value: Parameters<typeof localize>[0]) => localize(value, locale).text;
  return (
    <>
      <ReadingColumn>
        <div className="opening">
          <Heading level={1}>{copy.experience}</Heading>
        </div>
        <Entries className="roles">
          {roles.map((e) => {
            const projects = set.projects.filter((p) => e.projects?.includes(p.slug));
            const meta = [
              text(e.organization),
              copy[e.type],
              text(e.location),
              e.remote ? copy.remote : '',
            ].filter(Boolean);
            return (
              <EntryRow
                key={roleId(e)}
                id={roleId(e)}
                level={2}
                title={<T value={e.title} locale={locale} />}
                meta={meta.join(' · ')}
                when={e.period}
                locale={locale}
                present={copy.present}
              >
                <ul className="contributions">
                  {e.contributions.map((c, i) => (
                    <T key={i} value={c} locale={locale} as="li" />
                  ))}
                </ul>
                {e.skills.length > 0 && (
                  <p className="meta technologies with-icon">
                    <Icon name="Technologies" />
                    <span>
                      <span className="sr-only">{copy.technologies}: </span>
                      {e.skills.map((s) => skillName.get(s) ?? s).join(', ')}
                    </span>
                  </p>
                )}
                {projects.length > 0 && (
                  <p className="cluster">
                    {projects.map((p) => (
                      <TextLink key={p.slug} href={projectHref(p, locale)}>
                        <T value={p.title} locale={locale} />
                      </TextLink>
                    ))}
                  </p>
                )}
              </EntryRow>
            );
          })}
        </Entries>
      </ReadingColumn>
      {education.length > 0 && (
        <Section id="education" title={copy.education}>
          <Entries>
            {education.map((e) => (
              <EntryRow
                key={text(e.institution) + e.period.start}
                title={<T value={e.qualification} locale={locale} />}
                meta={[text(e.institution), text(e.field)].filter(Boolean).join(' · ')}
                when={e.period}
                locale={locale}
                present={copy.present}
              >
                <T value={e.notes} locale={locale} as="p" />
              </EntryRow>
            ))}
          </Entries>
        </Section>
      )}
    </>
  );
}
