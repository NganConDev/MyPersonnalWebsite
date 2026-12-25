import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { localize, shown } from '@/content/load';
import { Heading, ReadingColumn, Section, validLocale } from '@/features/design-system';
import { evidence } from '@/features/portfolio/evidence';
import { personLd } from '@/features/portfolio/seo';
import { JsonLd, meta, origin } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';
import { T } from '@/features/portfolio/text';

type Props = { params: Promise<{ locale: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { locale } = await params;
  if (!validLocale(locale)) return {};
  const { copy, set } = await site(locale);
  return meta(locale, '/about', {
    title: copy.about,
    description: localize(set.profile?.bioShort, locale).text,
    type: 'profile',
  });
}

export default async function About({ params }: Props) {
  const { locale } = await params;
  if (!validLocale(locale)) notFound();
  const { set, copy, pages } = await site(locale);
  const profile = set.profile;
  if (!profile || !pages.about) notFound();
  const groups = set.skills.filter((g) => shown(g, locale));
  return (
    <>
      <JsonLd data={personLd(set, locale, await origin())} />
      <ReadingColumn>
        <div className="opening">
          <Heading level={1}>{copy.about}</Heading>
          {(profile.bioLong ?? [profile.bioShort]).map((paragraph, i) => (
            <T key={i} value={paragraph} locale={locale} as="p" />
          ))}
          <T value={profile.location} locale={locale} as="p" className="meta" />
        </div>
      </ReadingColumn>
      {groups.length > 0 && (
        <Section id="skills" title={copy.skills}>
          <p>{copy.skillsIntro}</p>
          {groups.map((g) => (
            <div key={g.id} className="skill-group">
              <h3>
                <T value={g.area} locale={locale} />
              </h3>
              <ul className="skills">
                {g.skills.map((skill) => {
                  const used = evidence(set, skill.id, locale);
                  return (
                    <li key={skill.id}>
                      <strong>{skill.name}</strong>
                      {used.length > 0 && (
                        <span className="meta">
                          {' '}
                          {copy.usedIn}{' '}
                          {used.map((u, i) => (
                            <span key={u.href}>
                              {i > 0 && ', '}
                              <a
                                className="text-link"
                                href={u.href}
                                lang={u.label.lang === locale ? undefined : u.label.lang}
                              >
                                {u.label.text}
                              </a>
                            </span>
                          ))}
                        </span>
                      )}
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </Section>
      )}
    </>
  );
}
