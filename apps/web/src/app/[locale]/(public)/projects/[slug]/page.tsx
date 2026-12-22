import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { localize, shown } from '@/content/load';
import type { Locale, Project } from '@/content/model';
import { Heading, ReadingColumn, Section, TextLink, validLocale } from '@/features/design-system';
import { period } from '@/features/portfolio/copy';
import { Figure } from '@/features/portfolio/components/Figure';
import { workLd } from '@/features/portfolio/seo';
import { JsonLd, meta, origin } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';
import { T } from '@/features/portfolio/text';
import { Icon } from '@/features/design-system/icons';

type Props = { params: Promise<{ locale: string; slug: string }> };

function find(locale: Locale, slug: string): Project | undefined {
  const project = site(locale).set.projects.find((p) => p.slug === slug);
  return project?.caseStudy && shown(project, locale) ? project : undefined;
}

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { locale, slug } = await params;
  if (!validLocale(locale)) return {};
  const project = find(locale, slug);
  if (!project) return {};
  return meta(locale, `/projects/${slug}`, {
    title: localize(project.title, locale).text,
    description: localize(project.summary, locale).text,
    locales: (['en', 'vi'] as const).filter((l) => shown(project, l)),
    type: 'article',
  });
}

export default async function CaseStudy({ params }: Props) {
  const { locale, slug } = await params;
  if (!validLocale(locale)) notFound();
  const project = find(locale, slug);
  if (!project) notFound();
  const { set, copy, routes, pages } = site(locale);
  const study = project.caseStudy!;
  const skills = new Map(set.skills.flatMap((g) => g.skills.map((s) => [s.id, s.name])));
  const diagrams = study.architecture?.diagrams ?? [];
  return (
    <>
      <JsonLd data={workLd(project, locale, await origin(), site(locale).name?.text)} />
      <ReadingColumn>
        <div className="opening">
          <Heading level={1}>
            <T value={project.title} locale={locale} />
          </Heading>
          <T value={project.summary} locale={locale} as="p" />
        </div>
      </ReadingColumn>

      <Section id="overview" title={copy.overview}>
        <dl className="facts">
          <div>
            <dt className="with-icon">
              <Icon name="Role" />
              {copy.role}
            </dt>
            <T value={project.role} locale={locale} as="dd" />
          </div>
          <div>
            <dt className="with-icon">
              <Icon name="Period" />
              {copy.period}
            </dt>
            <dd>{period(project.period, locale, copy.present)}</dd>
          </div>
          {study.overview?.team && (
            <div>
              <dt className="with-icon">
                <Icon name="Team" />
                {copy.team}
              </dt>
              <T value={study.overview.team} locale={locale} as="dd" />
            </div>
          )}
          {project.technologies.length > 0 && (
            <div>
              <dt className="with-icon">
                <Icon name="Technologies" />
                {copy.technologies}
              </dt>
              <dd className="cluster">
                {project.technologies.map((id) =>
                  pages.about && skills.has(id) ? (
                    <TextLink key={id} href={`${routes.about}#skills`}>
                      {skills.get(id)}
                    </TextLink>
                  ) : (
                    <span key={id}>{skills.get(id) ?? id}</span>
                  ),
                )}
              </dd>
            </div>
          )}
        </dl>
      </Section>

      {study.context && study.context.length > 0 && (
        <Section id="context" title={copy.context}>
          {study.context.map((text, i) => (
            <T key={i} value={text} locale={locale} as="p" />
          ))}
        </Section>
      )}

      {study.architecture && (study.architecture.text.length > 0 || diagrams.length > 0) && (
        <Section id="architecture" title={copy.architecture}>
          {study.architecture.text.map((text, i) => (
            <T key={i} value={text} locale={locale} as="p" />
          ))}
          {diagrams.map((m) => (
            <Figure key={m.file} media={m} locale={locale} />
          ))}
        </Section>
      )}

      {study.challenges && study.challenges.length > 0 && (
        <Section id="challenges" title={copy.challenges}>
          {study.challenges.map((c, i) => (
            <dl key={i} className="facts">
              <div>
                <dt>{copy.challenge}</dt>
                <T value={c.challenge} locale={locale} as="dd" />
              </div>
              <div>
                <dt>{copy.solution}</dt>
                <T value={c.solution} locale={locale} as="dd" />
              </div>
            </dl>
          ))}
        </Section>
      )}

      {study.screenshots && study.screenshots.length > 0 && (
        <Section id="screenshots" title={copy.screenshots}>
          {study.screenshots.map((m) => (
            <Figure key={m.file} media={m} locale={locale} />
          ))}
        </Section>
      )}

      {study.results && study.results.length > 0 && (
        <Section id="results" title={copy.results}>
          <ul className="contributions">
            {study.results.map((r, i) => (
              <T key={i} value={r.text} locale={locale} as="li" />
            ))}
          </ul>
        </Section>
      )}

      {project.links.length > 0 && (
        <Section id="links" title={copy.links}>
          <p className="cluster">
            {project.links.map((l) => (
              <TextLink key={l.url} href={l.url}>
                <T value={l.label} locale={locale} />
              </TextLink>
            ))}
          </p>
        </Section>
      )}
    </>
  );
}
