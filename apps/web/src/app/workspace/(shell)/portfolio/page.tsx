import { OverviewPage } from '@/features/portfolio-admin/OverviewPage';

export const metadata = { title: 'Portfolio' };

export default function Page(props: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  return <OverviewPage searchParams={props.searchParams} />;
}
