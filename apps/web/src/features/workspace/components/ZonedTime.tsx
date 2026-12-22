import { zoned } from '../time';

/** A time with its zone label (FR-052): "23 Dec 2026, 14:02 GMT+7"; ISO in `datetime`. */
export function ZonedTime({
  value,
  zone,
  lang,
  seconds,
  timeOnly,
  dateOnly,
}: {
  value: string | Date;
  zone: string;
  lang: 'en' | 'vi';
  seconds?: boolean;
  timeOnly?: boolean;
  dateOnly?: boolean;
}) {
  const z = zoned(value, zone, lang, { seconds, timeOnly, dateOnly });
  if (!z) return null;
  return (
    <time dateTime={z.iso} title={z.iso} className="ws-time">
      {z.text}{' '}
      <abbr className="ws-tz" title={z.zone}>
        {z.label}
      </abbr>
    </time>
  );
}
