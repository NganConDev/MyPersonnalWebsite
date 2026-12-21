import type { ReactNode } from 'react';
import { Container, ReadingColumn } from '../components/Layout';
import { Heading } from '../components/Typography';
import { TextLink } from '../components/Actions';
import type { Locale } from '../locales/location';
import { dictionaries, message } from '../locales/messages';
import type { Mode } from '../preferences';
import { LanguageSwitch } from './LanguageSwitch';
import { Appearance } from './Appearance';
import { Navigation } from './Navigation';

export function Shell({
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
    <>
      <header id="top" tabIndex={-1}>
        <a className="skip" href="#main">
          {copy.skip}
        </a>
        <Container>
          <div className="masthead">
            <span className="identity">{copy.name}</span>
            <Navigation
              labels={{
                menu: copy.menu,
                close: copy.close,
                nav: copy.nav,
                typography: copy.typography,
                color: copy.color,
                components: copy.components,
              }}
            >
              <LanguageSwitch locale={locale} label={copy.language} />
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
        <Container>
          <ReadingColumn>
            <div className="opening">
              <Heading level={1}>{copy.title}</Heading>
              <p lang={intro.lang}>{intro.text}</p>
            </div>
          </ReadingColumn>
          {children}
        </Container>
      </main>
      <footer>
        <Container>
          <div className="end">
            <span>{copy.name}</span>
            <TextLink href="#top">{copy.back}</TextLink>
          </div>
        </Container>
      </footer>
    </>
  );
}
