import type { Metadata } from 'next';

import { ProfilePreviewPage } from '@/features/portfolio-admin/ProfilePreviewPage';

export const metadata: Metadata = {
  title: 'Preview — not public',
  robots: { index: false, follow: false, nocache: true },
};

export default function Page({
  searchParams,
}: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  return <ProfilePreviewPage searchParams={searchParams} />;
}
