import { Section, Container, ReadingColumn } from '@/features/design-system/components/Layout';
import { Components } from '@/features/design-system/showcase/Components';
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
        <Container>
          <ReadingColumn>
            <h1>{copy.title}</h1>
            <p lang={intro.lang}>{intro.text}</p>
          </ReadingColumn>
          {sections.map((id, index) => (
            <Section key={id} id={id} index={index} title={copy[id]}>
              {id === 'components' && (
                <Components
                  labels={{
                    show: copy.show,
                    reset: copy.reset,
                    shown: copy.shown,
                    disabled: copy.disabled,
                    reason: copy.reason,
                    success: copy.success,
                    error: copy.error,
                    warning: copy.warning,
                    successText: copy.successText,
                    errorText: copy.errorText,
                    warningText: copy.warningText,
                    typography: copy.typography,
                  }}
                />
              )}
            </Section>
          ))}
        </Container>
      </main>
    </>
  );
}
