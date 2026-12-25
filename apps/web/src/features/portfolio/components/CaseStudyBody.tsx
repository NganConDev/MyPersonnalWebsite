import type { Locale, Project } from '@/content/model';
import { Heading, ReadingColumn, Section, TextLink } from '@/features/design-system';
import { Icon } from '@/features/design-system/icons';

import { period, portfolioCopy } from '../copy';
import { resultEvidenceHref } from '../result-evidence';
import { T } from '../text';
import { Figure } from './Figure';

/**
 * The case-study body: one component for the public project page and the owner's preview
 * (design C12), so what the owner previews is what visitors get. Sections without content are
 * omitted, never filled.
 */
export function CaseStudyBody({
  project,
  locale,
  skills,
  aboutHref,
}: {
  project: Project;
  locale: Locale;
  /** Skill id → name; an unknown id shows as is. */
  skills: ReadonlyMap<string, string>;
  /** Where a skill links to; absent when the About page does not exist. */
  aboutHref?: string;
}) {
  const copy = portfolioCopy[locale];
  const study = project.caseStudy ?? {};
  const diagrams = study.architecture?.diagrams ?? [];
  const pages = { about: !!aboutHref };
  const routes = { about: aboutHref ?? '' };
  return (
    <>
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
            {study.results.map((r, i) => {
              const href = resultEvidenceHref(r.evidence);
              return href ? (
                <li key={i}>
                  <T value={r.text} locale={locale} />{' '}
                  <TextLink href={href}>{copy.evidenceLink}</TextLink>
                </li>
              ) : (
                <T key={i} value={r.text} locale={locale} as="li" />
              );
            })}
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
