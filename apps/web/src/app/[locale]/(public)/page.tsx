import { notFound } from 'next/navigation';

import { localize } from '@/content/load';
import { Heading, ReadingColumn, validLocale } from '@/features/design-system';
import { site } from '@/features/portfolio/site';

export default async function Home({ params }: { params: Promise<{ locale: string }> }) {
  const { locale } = await params;
  if (!validLocale(locale)) notFound();
  const profile = site(locale).set.profile;
  if (!profile) notFound();
  const name = localize(profile.name, locale);
  const positioning = localize(profile.positioning, locale);
  return (
    <ReadingColumn>
      <div className="opening">
        <Heading level={1}>
          <span lang={name.lang}>{name.text}</span>
        </Heading>
        <p lang={positioning.lang}>{positioning.text}</p>
      </div>
    </ReadingColumn>
  );
}
