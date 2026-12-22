import type { ContentSet, Locale, Resume } from '@/content/model';

/** RFC 6266: an ASCII `filename` fallback plus the exact UTF-8 `filename*`. */
export function disposition(kind: 'inline' | 'attachment', filename: string) {
  const ascii = filename
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .replace(/đ/g, 'd')
    .replace(/Đ/g, 'D')
    .replace(/[^\x20-\x7e]|["\\]/g, '_');
  const encoded = encodeURIComponent(filename).replace(
    /['()*]/g,
    (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`,
  );
  return `${kind}; filename="${ascii}"; filename*=UTF-8''${encoded}`;
}

/** The page language's résumé, else the English one, labeled as a fallback (D3). */
export function pickResume(
  set: ContentSet,
  locale: Locale,
): { resume: Resume; fallback: boolean } | undefined {
  const own = set.resumes.find((r) => r.locale === locale);
  if (own) return { resume: own, fallback: false };
  const english = set.resumes.find((r) => r.locale === 'en');
  return english && { resume: english, fallback: true };
}

export function sizeLabel(bytes: number, locale: Locale) {
  const tag = locale === 'vi' ? 'vi-VN' : 'en-US';
  if (bytes < 1024 * 1024)
    return `${new Intl.NumberFormat(tag).format(Math.max(1, Math.ceil(bytes / 1024)))} KB`;
  return `${new Intl.NumberFormat(tag, { maximumFractionDigits: 1 }).format(bytes / 1024 / 1024)} MB`;
}
