import { notFound } from 'next/navigation';

import { EditorPage } from '@/features/portfolio-admin/EditorPage';
import { listKind } from '@/features/portfolio-admin/types';

export const metadata = { title: 'New item' };

export default async function Page({
  params,
  searchParams,
}: {
  params: Promise<{ kind: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const kind = listKind((await params).kind);
  if (!kind) notFound();
  return <EditorPage kind={kind} id={null} searchParams={searchParams} />;
}
