import { notFound, redirect } from 'next/navigation';

import { ListPage } from '@/features/portfolio-admin/ListPage';
import { listKind } from '@/features/portfolio-admin/types';

export const metadata = { title: 'Portfolio' };

export default async function Page({
  params,
  searchParams,
}: {
  params: Promise<{ kind: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const kind = listKind((await params).kind);
  if (!kind) notFound();
  // Social profiles are managed beside the contact channel.
  if (kind === 'social') redirect('/workspace/portfolio/contact');
  return <ListPage kind={kind} searchParams={searchParams} />;
}
