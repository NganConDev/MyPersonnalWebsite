'use client';

import type { ReactNode } from 'react';
import { usePathname } from 'next/navigation';

import { localized, type Locale } from '../locales/location';
import { languages, savePreference } from '../preferences';
import { Dropdown } from './Dropdown';
const names = { en: 'English', vi: 'Tiếng Việt' };

/**
 * `preview`: the design-system specimen (ds_language, Feature 002).
 * `site`: the public site (site_language, Feature 003). Links go to the equivalent route, or
 * to that language's home when the page is not available there (`unavailable`).
 * `workspace`: the owner workspace (ws_language, Feature 004). The URL has no language; each link
 * goes through `/workspace/preferences/language`, which sets the cookie and returns, so it also
 * works without JavaScript.
 */
export function LanguageSwitch({
  locale,
  label,
  scope = 'preview',
  unavailable = [],
  icon,
  expand,
}: {
  locale: Locale;
  label: string;
  /** A decorative icon on the button, rendered on the server. */
  icon?: ReactNode;
  /** The dropdown chevron, rendered on the server. */
  expand?: ReactNode;
  scope?: 'preview' | 'site' | 'workspace';
  unavailable?: string[];
}) {
  const pathname = usePathname();
  const route = (lang: Locale) => {
    if (scope === 'preview') return localized(lang);
    if (scope === 'workspace')
      return `/workspace/preferences/language?lang=${lang}&next=${encodeURIComponent(pathname)}`;
    const rest = /^\/(en|vi)(\/.*)?$/.exec(pathname)?.[2];
    if (rest === undefined) return '/' + lang;
    const target = '/' + lang + rest;
    return unavailable.includes(target) ? '/' + lang : target;
  };
  return (
    <Dropdown
      className="language"
      expand={expand}
      button={
        <>
          {icon}
          {/* Name: "Language: English, EN"; the visible code stays part of it. */}
          <span className="sr-only">
            {label}: <span lang={locale}>{names[locale]}</span>,{' '}
          </span>
          <span className="code">{locale.toUpperCase()}</span>
        </>
      }
    >
      <div role="group" aria-label={label} className="languages options">
        {languages.map((lang) => (
          <a
            key={lang}
            href={route(lang)}
            lang={lang}
            hrefLang={lang}
            aria-current={lang === locale ? 'page' : undefined}
            onClick={(event) => {
              if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
              if (scope === 'workspace') {
                const next = window.location.pathname + window.location.search;
                event.currentTarget.href = `/workspace/preferences/language?lang=${lang}&next=${encodeURIComponent(next)}`;
                return;
              }
              const keep = window.location.search + window.location.hash;
              event.currentTarget.href =
                scope === 'preview'
                  ? localized(lang, window.location)
                  : route(lang) +
                    (route(lang) === '/' + lang && pathname !== '/' + locale ? '' : keep);
              savePreference(scope === 'preview' ? 'language' : 'site', lang);
            }}
          >
            {names[lang]}
          </a>
        ))}
      </div>
    </Dropdown>
  );
}
