'use client';
import { localized, type Locale } from '../locales/location';
import { languages, savePreference } from '../preferences';
const names = { en: 'English', vi: 'Tiếng Việt' };
export function LanguageSwitch({ locale, label }: { locale: Locale; label: string }) {
  return (
    <div role="group" aria-label={label} className="languages">
      {languages.map((lang) => (
        <a
          key={lang}
          href={localized(lang)}
          lang={lang}
          hrefLang={lang}
          aria-current={lang === locale ? 'page' : undefined}
          onClick={(event) => {
            if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
            event.currentTarget.href = localized(lang, window.location);
            savePreference('language', lang);
          }}
        >
          {names[lang]}
        </a>
      ))}
    </div>
  );
}
