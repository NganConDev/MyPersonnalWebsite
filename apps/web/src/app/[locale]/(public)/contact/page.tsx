import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { Heading, ReadingColumn, Section, validLocale } from '@/features/design-system';
import { CopyAddress } from '@/features/portfolio/components/CopyAddress';
import { ProfileLinks } from '@/features/portfolio/components/ProfileLinks';
import { meta } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';
import { T } from '@/features/portfolio/text';
import { Icon } from '@/features/design-system/icons';

type Props = { params: Promise<{ locale: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { locale } = await params;
  if (!validLocale(locale)) return {};
  const { copy } = await site(locale);
  return meta(locale, '/contact', { title: copy.contact, description: copy.contactIntro });
}

export default async function Contact({ params }: Props) {
  const { locale } = await params;
  if (!validLocale(locale)) notFound();
  const { set, copy } = await site(locale);
  const contact = set.contact;
  if (!contact) notFound();
  const profiles = set.social.filter((p) => p.link.verified);
  return (
    <>
      <ReadingColumn>
        <div className="opening">
          <Heading level={1}>{copy.contact}</Heading>
          <p>{copy.contactIntro}</p>
          <p className="address">
            <a className="text-link with-icon" href={`mailto:${contact.address}`}>
              <Icon name="Email" />
              {contact.address}
            </a>
          </p>
          <CopyAddress
            address={contact.address}
            labels={{ copy: copy.copy, copied: copy.copied, copyFailed: copy.copyFailed }}
            icons={{
              copy: <Icon name="Copy" />,
              copied: <Icon name="Copied" />,
              failed: <Icon name="CopyFailed" />,
            }}
          />
          {contact.responseTime && (
            <dl className="facts">
              <div>
                <dt>{copy.responseTime}</dt>
                <T value={contact.responseTime} locale={locale} as="dd" />
              </div>
            </dl>
          )}
        </div>
      </ReadingColumn>
      {profiles.length > 0 && (
        <Section id="profiles" title={copy.profiles}>
          <p className="cluster">
            <ProfileLinks profiles={profiles} locale={locale} external={copy.external} />
          </p>
        </Section>
      )}
    </>
  );
}
