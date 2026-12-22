import { Specimens, Palette } from '@/features/design-system/showcase/Specimens';
import { PreviewShell } from '@/features/design-system/shell/Shell';
import { Section } from '@/features/design-system/components/Layout';
import { Components } from '@/features/design-system/showcase/Components';
import { Brand } from '@/features/design-system/showcase/Brand';
import type { Metadata } from 'next';
import { headers } from 'next/headers';
import { previewLocale, previewOrigin, initialAppearance } from '@/features/design-system/access';
import { dictionaries } from '@/features/design-system/locales/messages';
import { sections, localized } from '@/features/design-system/locales/location';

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
  const mode = await initialAppearance();
  return (
    <PreviewShell locale={locale} mode={mode}>
      {sections.map((id) => (
        <Section key={id} id={id} title={copy[id]}>
          {id === 'typography' && <Specimens locale={locale} />}
          {id === 'color' && <Palette mode={mode} copy={copy} />}
          {id === 'components' && (
            <div className="examples">
              <p>{copy.keyboard}</p>
              <p>{copy.motionHelp}</p>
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
                  samples: copy.samples,
                }}
              />
              <Brand copy={copy} />
            </div>
          )}
        </Section>
      ))}
    </PreviewShell>
  );
}
