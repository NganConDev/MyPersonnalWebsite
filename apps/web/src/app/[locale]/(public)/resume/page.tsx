import type { Metadata } from 'next';
import { notFound } from 'next/navigation';

import { Heading, ReadingColumn, validLocale } from '@/features/design-system';
import { format } from '@/features/portfolio/copy';
import { ResumeLink } from '@/features/portfolio/components/ResumeLink';
import { fileSize } from '@/features/portfolio/api';
import { pickResume, sizeLabel } from '@/features/portfolio/resume';
import { meta } from '@/features/portfolio/seo/server';
import { site } from '@/features/portfolio/site';

type Props = { params: Promise<{ locale: string }> };

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { locale } = await params;
  if (!validLocale(locale)) return {};
  const { copy } = await site(locale);
  return meta(locale, '/resume', { title: copy.resume, description: copy.resumeIntro });
}

export default async function ResumePage({ params }: Props) {
  const { locale } = await params;
  if (!validLocale(locale)) notFound();
  const { set, copy } = await site(locale);
  const picked = pickResume(set, locale);
  if (!picked) notFound();
  const bytes = await fileSize(picked.resume.file);
  const { resume, fallback } = picked;
  const date = new Intl.DateTimeFormat(locale === 'vi' ? 'vi-VN' : 'en-US', {
    dateStyle: 'long',
    timeZone: 'UTC',
  }).format(new Date(resume.updatedOn));
  return (
    <ReadingColumn>
      <div className="opening">
        <Heading level={1}>{copy.resume}</Heading>
        <p>{copy.resumeIntro}</p>
        {fallback && <p>{copy.englishOnly}</p>}
        <p className="meta facts-line">
          {format(bytes === undefined ? copy.fileFactsNoSize : copy.fileFacts, {
            language: resume.locale === 'vi' ? copy.vietnamese : copy.english,
            size: bytes === undefined ? '' : sizeLabel(bytes, locale),
            date,
          })}
        </p>
        <ResumeLink
          href={resume.file}
          fileLocale={resume.locale}
          locale={locale}
          labels={{ view: copy.view, download: copy.download }}
        />
      </div>
    </ReadingColumn>
  );
}
