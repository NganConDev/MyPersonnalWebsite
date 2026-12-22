import type { Locale } from '@/content/model';

/** View and download actions for the résumé file; hreflang marks a fallback language. */
export function ResumeLink({
  href,
  fileLocale,
  locale,
  labels,
}: {
  href: string;
  fileLocale: Locale;
  locale: Locale;
  labels: { view: string; download: string };
}) {
  const hrefLang = fileLocale === locale ? undefined : fileLocale;
  return (
    <div className="actions">
      <a className="action primary" href={href} hrefLang={hrefLang} type="application/pdf">
        {labels.view}
      </a>
      <a
        className="action secondary"
        href={`${href}?download=1`}
        hrefLang={hrefLang}
        type="application/pdf"
        download
      >
        {labels.download}
      </a>
    </div>
  );
}
