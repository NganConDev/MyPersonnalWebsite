import type { Metadata } from 'next';
import type { ReactNode } from 'react';

import {
  designCopy,
  initialAppearance,
  Shell,
  TextLink,
  validLocale,
} from '@/features/design-system';
import { format } from '@/features/portfolio/copy';
import { ProfileLinks } from '@/features/portfolio/components/ProfileLinks';
import { isIndexable } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';
import '@/app/globals.css';
import '@/features/design-system/tokens.css';

type Params = { params: Promise<{ locale: string }> };

export async function generateMetadata({ params }: Params): Promise<Metadata> {
  const { locale: raw } = await params;
  const s = site(validLocale(raw) ? raw : 'en');
  const name = s.name?.text ?? s.copy.homeTitle;
  return {
    title: { default: name, template: `%s · ${name}` },
    ...(!isIndexable() && { robots: { index: false, follow: false } }),
  };
}

export default async function PublicLayout({
  children,
  params,
}: {
  children: ReactNode;
  params: Promise<{ locale: string }>;
}) {
  const { locale: raw } = await params;
  // Unknown locales render the English 404 inside the same frame.
  const locale = validLocale(raw) ? raw : 'en';
  const mode = await initialAppearance();
  const s = site(locale);
  const { copy } = s;
  const contact = s.set.contact;
  return (
    <html lang={locale} data-mode={mode} className="ds">
      <body>
        <Shell
          locale={locale}
          mode={mode}
          identity={
            <a href={s.routes.home} lang={s.name?.lang}>
              {s.name?.text ?? copy.homeTitle}
            </a>
          }
          items={s.items}
          action={
            s.pages.contact && (
              <a className="action primary" href={s.routes.contact}>
                {copy.contact}
              </a>
            )
          }
          languages={{ scope: 'site', unavailable: s.unavailable }}
          copy={{ ...designCopy[locale], ...copy }}
          footer={
            <>
              <div className="end">
                <span className="cluster">
                  <span lang={s.name?.lang}>{s.name?.text}</span>
                  {contact && (
                    <a className="text-link" href={`mailto:${contact.address}`}>
                      {contact.address}
                    </a>
                  )}
                  {s.pages.resume && <TextLink href={s.routes.resume}>{copy.resume}</TextLink>}
                  <ProfileLinks profiles={s.set.social} locale={locale} />
                </span>
                <span className="cluster">
                  {s.updated && <span>{format(copy.updated, { year: s.updated })}</span>}
                  <TextLink href="#top">{copy.back}</TextLink>
                </span>
              </div>
              {s.sample && <p className="caption sample">{copy.sample}</p>}
            </>
          }
        >
          {children}
        </Shell>
      </body>
    </html>
  );
}
