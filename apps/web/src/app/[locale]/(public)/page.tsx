import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { localize } from '@/content/load';
import { validLocale } from '@/features/design-system';
import { HomeBody } from '@/features/portfolio/components/HomeBody';
import { personLd } from '@/features/portfolio/seo';
import { JsonLd, meta, origin } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';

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
  const { set, pages } = await site(locale);
  if (!set.profile || !pages.home) notFound();
  return (
    <>
      <JsonLd data={personLd(set, locale, await origin())} />
      <HomeBody set={set} locale={locale} />
    </>
  );
}
