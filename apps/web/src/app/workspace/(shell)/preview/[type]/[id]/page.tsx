import type { Metadata } from 'next';

import { PreviewPage } from '@/features/portfolio-admin/PreviewPage';

export const metadata: Metadata = {
  title: 'Preview — not public',
  robots: { index: false, follow: false, nocache: true },
};

export default async function Page({
  params,
  searchParams,
}: {
  params: Promise<{ type: string; id: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const { type, id } = await params;
  return <PreviewPage type={type} id={id} searchParams={searchParams} />;
}
