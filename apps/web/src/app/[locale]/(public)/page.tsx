import { notFound } from 'next/navigation';

import { content } from '@/content';
import { localize } from '@/content/load';
import { validLocale } from '@/features/design-system/locales/location';

export default async function Home({ params }: { params: Promise<{ locale: string }> }) {
  const { locale } = await params;
  const profile = content().set.profile;
  if (!validLocale(locale) || !profile) notFound();
  const name = localize(profile.name, locale);
  return (
    <main>
      <h1 lang={name.lang}>{name.text}</h1>
    </main>
  );
}
