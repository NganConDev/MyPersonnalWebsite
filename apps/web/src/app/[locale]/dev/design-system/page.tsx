import { Appearance } from '@/features/design-system/shell/Appearance';
import type { Metadata } from 'next';
import { headers } from 'next/headers';
import { previewLocale, previewOrigin, initialAppearance } from '@/features/design-system/access';
import { dictionaries, message } from '@/features/design-system/locales/messages';
import { sections, localized } from '@/features/design-system/locales/location';
import { LanguageSwitch } from '@/features/design-system/shell/LanguageSwitch';

type Props = { params: Promise<{ locale: string }> };
export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const locale = await previewLocale(params);
  const copy = dictionaries[locale];
  const request = await headers();
  return {
    metadataBase: previewOrigin(request),
    title: copy.title + ' · ' + copy.name,
    description: copy.intro,
    robots: { index: false, follow: false },
    alternates: { languages: { en: localized('en'), vi: localized('vi') } },
  };
}

export default async function Preview({ params }: Props) {
  const locale = await previewLocale(params);
  const copy = dictionaries[locale];
  const intro = message(copy, 'intro', locale);
  return (
    <>
      <header>
        <LanguageSwitch locale={locale} label={copy.language} />
        <Appearance
          initial={await initialAppearance()}
          labels={{ system: copy.system, light: copy.light, dark: copy.dark, mode: copy.mode }}
        />
      </header>
      <main>
        <h1>{copy.title}</h1>
        <p lang={intro.lang}>{intro.text}</p>
        {sections.map((id) => (
          <h2 key={id} id={id} tabIndex={-1}>
            {copy[id]}
          </h2>
        ))}
      </main>
    </>
  );
}
