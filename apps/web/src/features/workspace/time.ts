/**
 * Zoned times (FR-052, W5). The zone is the browser's IANA zone, kept in the `ws_tz` preference
 * cookie and validated here before every use; anything else means UTC, labelled "UTC".
 */
export const TZ_COOKIE = 'ws_tz';
export const UTC = 'UTC';

const ZONE = /^[A-Za-z][A-Za-z0-9_+\-]*(\/[A-Za-z0-9_+\-]+){0,2}$/;
let known: Set<string> | null = null;

/** A valid IANA zone name, or null. */
export function validZone(raw: string | null | undefined): string | null {
  if (!raw || raw.length > 64 || !ZONE.test(raw)) return null;
  if (raw === UTC) return UTC;
  known ??= new Set(Intl.supportedValuesOf('timeZone'));
  if (known.has(raw)) return raw;
  try {
    // Aliases ("Asia/Ho_Chi_Minh" where ICU's canonical name is "Asia/Saigon") are valid zones
    // that the canonical list leaves out; Intl throws a RangeError for anything else.
    new Intl.DateTimeFormat('en', { timeZone: raw });
    return raw;
  } catch {
    return null;
  }
}

export type Zoned = { iso: string; text: string; zone: string; label: string };

/** "23 Dec 2026, 14:02" plus its label ("GMT+7", or "UTC"). Null for an unparseable time. */
export function zoned(
  value: string | Date,
  rawZone: string | null | undefined,
  lang: 'en' | 'vi',
  opts: { seconds?: boolean; dateOnly?: boolean; timeOnly?: boolean } = {},
): Zoned | null {
  const date = typeof value === 'string' ? new Date(value) : value;
  if (Number.isNaN(date.getTime())) return null;
  const zone = validZone(rawZone) ?? UTC;
  const locale = lang === 'vi' ? 'vi-VN' : 'en-GB';
  const parts: Intl.DateTimeFormatOptions = { timeZone: zone, hourCycle: 'h23' };
  if (!opts.timeOnly) Object.assign(parts, { day: 'numeric', month: 'short', year: 'numeric' });
  if (!opts.dateOnly)
    Object.assign(parts, {
      hour: '2-digit',
      minute: '2-digit',
      ...(opts.seconds && { second: '2-digit' }),
    });
  const text = new Intl.DateTimeFormat(locale, parts).format(date);
  const label =
    zone === UTC
      ? UTC
      : (new Intl.DateTimeFormat('en', { timeZone: zone, timeZoneName: 'shortOffset' })
          .formatToParts(date)
          .find((p) => p.type === 'timeZoneName')?.value ?? zone);
  return { iso: date.toISOString(), text, zone, label: label === 'GMT' ? 'GMT+0' : label };
}
