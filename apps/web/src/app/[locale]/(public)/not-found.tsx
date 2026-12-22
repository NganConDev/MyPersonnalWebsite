import type { Metadata } from 'next';
import { headers } from 'next/headers';

import { Heading, ReadingColumn, TextLink } from '@/features/design-system';
import { portfolioCopy, routes } from '@/features/portfolio/copy';
import { Icon } from '@/features/design-system/icons';

export async function generateMetadata(): Promise<Metadata> {
  const path = (await headers()).get('x-pathname') ?? '';
  return { title: portfolioCopy[/^\/vi(\/|$)/.test(path) ? 'vi' : 'en'].notFoundTitle };
}

/** Localized 404: Vietnamese under /vi, English everywhere else. */
export default async function NotFound() {
  // not-found receives no params; the proxy forwards the original path.
  const path = (await headers()).get('x-pathname') ?? '';
  const locale = /^\/vi(\/|$)/.test(path) ? 'vi' : 'en';
  const copy = portfolioCopy[locale];
  return (
    <ReadingColumn>
      <div className="opening">
        <Heading level={1}>
          <span className="with-icon">
            <Icon name="NotFound" />
            {copy.notFoundTitle}
          </span>
        </Heading>
        <p>{copy.notFoundText}</p>
        <p>
          <TextLink href={routes(locale).home} className="text-link with-icon">
            <Icon name="Home" />
            {copy.home}
          </TextLink>
        </p>
      </div>
    </ReadingColumn>
  );
}
