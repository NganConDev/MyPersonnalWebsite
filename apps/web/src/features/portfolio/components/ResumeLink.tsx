import type { Locale } from '@/content/model';
import { Icon } from '@/features/design-system/icons';

/** View and download actions for the résumé file; hreflang marks a fallback language. */
export function ResumeLink({
  href,
  downloadHref,
  fileLocale,
  locale,
  labels,
}: {
  /** Inline view (`viewUrl`). */
  href: string;
  /** The attachment URL. */
  downloadHref: string;
  fileLocale: Locale;
  locale: Locale;
  labels: { view: string; download: string };
}) {
  const hrefLang = fileLocale === locale ? undefined : fileLocale;
  return (
    <div className="actions">
      <a
        className="action primary with-icon"
        href={href}
        hrefLang={hrefLang}
        type="application/pdf"
      >
        <Icon name="ResumeView" />
        {labels.view}
      </a>
      <a
        className="action secondary with-icon"
        href={downloadHref}
        hrefLang={hrefLang}
        type="application/pdf"
        download
      >
        <Icon name="ResumeDownload" />
        {labels.download}
      </a>
    </div>
  );
}
