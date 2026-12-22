import { Appearance } from '../shell/Appearance';
import type { Mode } from '../preferences';
import type { Locale } from '../locales/location';
import { dictionaries, type Copy } from '../locales/messages';
import { Caption } from '../components/Typography';
import { TokenValues } from './TokenValues';

const roles = [
  'canvas',
  'surface',
  'text',
  'muted',
  'accent',
  'emphasis',
  'sky',
  'accent-surface',
  'on-accent',
  'rule',
  'border',
  'focus',
  'disabled-text',
  'disabled-border',
  'disabled-surface',
  'success',
  'warning',
  'error',
] as const;
export function Palette({ copy, mode }: { copy: Copy; mode: Mode }) {
  return (
    <>
      <p>{copy.paletteGuide}</p>
      <Appearance
        inline
        initial={mode}
        labels={{ light: copy.light, dark: copy.dark, system: copy.system, mode: copy.mode }}
      />
      <TokenValues>
        {roles.map((role) => (
          <li key={role}>
            <span data-swatch={role} aria-hidden="true" />
            <span>{copy[role]}</span>
            <code />
          </li>
        ))}
      </TokenValues>
    </>
  );
}

const types = {
  title: ['System sans', '700'],
  heading: ['System sans', '650'],
  subheading: ['System sans', '600'],
  body: ['System sans', '400'],
  article: ['System sans', '400'],
  control: ['System sans', '500'],
  caption: ['System sans', '400'],
  code: ['System mono', '400'],
} as const;
export function Specimens({ locale }: { locale: Locale }) {
  const copy = dictionaries[locale];
  const order = locale === 'en' ? (['en', 'vi'] as const) : (['vi', 'en'] as const);
  return (
    <>
      <p>{copy.typeGuide}</p>
      <ul className="specimens">
        {(Object.keys(types) as (keyof typeof types)[]).map((key) => (
          <li key={key}>
            <Caption>
              {copy[`role_${key}`]} · {types[key].join(' ')}
            </Caption>
            <div data-type={key}>
              {order.map((lang) => (
                <div key={lang} lang={lang}>
                  {dictionaries[lang][`sample_${key}`]}
                </div>
              ))}
            </div>
          </li>
        ))}
      </ul>
      <details>
        <summary>{copy.metrics}</summary>
        <dl className="metrics">
          <dt>{copy.spacing}</dt>
          <dd>4 / 8 / 12 / 16 / 24 / 32 / 48 / 64 / 96 px</dd>
          <dt>{copy.measure}</dt>
          <dd>64 ch · 1152 px</dd>
          <dt>{copy.geometry}</dt>
          <dd>1 px · 4 px · 44 px</dd>
          <dt>{copy.focus}</dt>
          <dd>2 px + 3 px</dd>
          <dt>{copy.motion}</dt>
          <dd>120 ms · 180 ms</dd>
        </dl>
      </details>
    </>
  );
}
