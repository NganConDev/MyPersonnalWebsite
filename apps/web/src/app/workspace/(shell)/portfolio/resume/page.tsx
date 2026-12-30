import { ResumePage } from '@/features/portfolio-admin/ResumePage';

export const metadata = { title: 'Résumé' };

export default function Page(props: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  return <ResumePage searchParams={props.searchParams} />;
}
