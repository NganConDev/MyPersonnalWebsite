import { EditorPage } from '@/features/portfolio-admin/EditorPage';

export const metadata = { title: 'Profile' };

export default function Page(props: {
  searchParams: Promise<Record<string, string | string[] | undefined>>;
}) {
  return <EditorPage kind="profile" id={null} searchParams={props.searchParams} />;
}
