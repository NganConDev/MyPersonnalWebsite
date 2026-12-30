import { notFound } from 'next/navigation';

import { EditorPage } from '@/features/portfolio-admin/EditorPage';
import { itemId, listKind } from '@/features/portfolio-admin/types';

export const metadata = { title: 'Edit' };

export default async function Page({
  params,
  searchParams,
}: {
  params: Promise<{ kind: string; id: string }>;
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  const p = await params;
  const kind = listKind(p.kind);
  const id = itemId(p.id);
  if (!kind || !id) notFound();
  return <EditorPage kind={kind} id={id} searchParams={searchParams} />;
}
