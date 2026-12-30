import { Icon } from '@/features/design-system/icons';
import { fill } from '../admin/copy';
import { ZonedTime } from '../workspace/components/ZonedTime';
import type { PortfolioCopy } from './copy';

/** The Chrome bar over every owner preview: "Preview — not public", saved time, EN | VI, back. */
export function PreviewBar({
  p,
  lang,
  wsLang,
  zone,
  langHref,
  back,
  saved,
}: {
  p: PortfolioCopy;
  lang: 'en' | 'vi';
  wsLang: 'en' | 'vi';
  zone: string;
  langHref: (l: 'en' | 'vi') => string;
  back: string;
  /** ISO time the draft was last saved, when known. */
  saved?: string | null;
}) {
  return (
    <div className="pf-previewbar">
      <span className="ws-pill warn">
        <Icon name="Preview" />
        {p.pvBar}
      </span>
      <span className="pf-grow ws-hint">
        {saved ? (
          <>
            {fill(p.pvSaved, { time: '' }).trim()}{' '}
            <ZonedTime value={saved} zone={zone} lang={wsLang} />
          </>
        ) : null}
      </span>
      <nav className="pf-langswitch" aria-label={p.pvLang}>
        {(['en', 'vi'] as const).map((l) => (
          <a
            key={l}
            className="ws-btn secondary"
            href={langHref(l)}
            lang={l}
            aria-current={l === lang ? 'true' : undefined}
          >
            {l.toUpperCase()}
          </a>
        ))}
      </nav>
      <a className="ws-btn secondary" href={back}>
        <Icon name="Back" />
        {p.pvBack}
      </a>
    </div>
  );
}
