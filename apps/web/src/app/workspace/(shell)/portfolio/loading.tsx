import { Skeleton } from '@/features/admin/components/States';
import { adminCopy } from '@/features/admin/copy';
import { workspaceCopy } from '@/features/workspace/server';
import '@/features/admin/admin.css';

/** Skeleton rows at the final row height while a portfolio page loads (§7). */
export default async function Loading() {
  const { lang } = await workspaceCopy();
  return (
    <main className="ws-main" id="main" aria-busy="true">
      <Skeleton rows={6} label={adminCopy(lang).loading} />
    </main>
  );
}
