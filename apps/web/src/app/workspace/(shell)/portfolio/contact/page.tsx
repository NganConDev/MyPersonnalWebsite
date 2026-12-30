import { EditorPage } from '@/features/portfolio-admin/EditorPage';
import { ListPage } from '@/features/portfolio-admin/ListPage';

export const metadata = { title: 'Contact and social' };

export default function Page(props: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  return (
    <EditorPage
      kind="contact"
      id={null}
      searchParams={props.searchParams}
      after={<ListPage kind="social" searchParams={props.searchParams} embedded />}
    />
  );
}
