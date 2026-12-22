import type { ReactNode } from 'react';
import { Container, ReadingColumn } from '../components/Layout';
import { Heading } from '../components/Typography';
import { TextLink } from '../components/Actions';
import { sections, type Locale } from '../locales/location';
import { dictionaries, message } from '../locales/messages';
import type { Mode } from '../preferences';
import { LanguageSwitch } from './LanguageSwitch';
import { Appearance } from './Appearance';
import { Navigation, type NavItem } from './Navigation';

export type ShellProps = {
  locale: Locale;
  mode: Mode;
  /** The masthead identity: plain text or a link home. */
  identity: ReactNode;
  items: NavItem[];
  action?: ReactNode;
  languages: { scope: 'preview' | 'site'; unavailable?: string[] };
  copy: {
    skip: string;
    menu: string;
    nav: string;
    language: string;
    mode: string;
    system: string;
    light: string;
    dark: string;
  };
  footer: ReactNode;
  children: ReactNode;
};

/** The shared page frame: skip link, masthead, compact menu, main landmark and footer. */
export function Shell({
  locale,
  mode,
  identity,
  items,
  action,
  languages,
  copy,
  footer,
  children,
}: ShellProps) {
  return (
    <>
      <header id="top" tabIndex={-1}>
        <a className="skip" href="#main">
          {copy.skip}
        </a>
        <Container>
          <div className="masthead">
            <span className="identity">{identity}</span>
            <Navigation labels={{ menu: copy.menu, nav: copy.nav }} items={items} action={action}>
              <LanguageSwitch
                locale={locale}
                label={copy.language}
                scope={languages.scope}
                unavailable={languages.unavailable}
              />
              <Appearance
                initial={mode}
                labels={{
                  system: copy.system,
                  light: copy.light,
                  dark: copy.dark,
                  mode: copy.mode,
                }}
              />
            </Navigation>
          </div>
        </Container>
      </header>
      <main id="main" tabIndex={-1}>
        <Container>{children}</Container>
      </main>
      <footer>
        <Container>{footer}</Container>
      </footer>
    </>
  );
}

/** The Feature 002 specimen page frame. */
export function PreviewShell({
  locale,
  mode,
  children,
}: {
  locale: Locale;
  mode: Mode;
  children: ReactNode;
}) {
  const copy = dictionaries[locale];
  const intro = message(copy, 'intro', locale);
  return (
    <Shell
      locale={locale}
      mode={mode}
      identity={copy.name}
      items={sections.map((id) => ({ href: '#' + id, label: copy[id] }))}
      languages={{ scope: 'preview' }}
      copy={copy}
      footer={
        <div className="end">
          <span>{copy.name}</span>
          <TextLink href="#top">{copy.back}</TextLink>
        </div>
      }
    >
      <ReadingColumn>
        <div className="opening">
          <Heading level={1}>{copy.title}</Heading>
          <p lang={intro.lang}>{intro.text}</p>
        </div>
      </ReadingColumn>
      {children}
    </Shell>
  );
}
