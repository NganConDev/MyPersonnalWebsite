import Link from 'next/link';

import { workspaceCopy } from '@/features/workspace/server';

/**
 * A workspace URL without a page, inside the shell: the layout's session check has already run,
 * so only the signed-in owner learns the page does not exist (FR-016).
 */
export default async function WorkspaceNotFoundPage() {
  const { t } = await workspaceCopy();
  return (
    <main className="ws-main" id="main">
      <div className="ws-pagehead">
        <h1 className="ws-title">{t.notFound}</h1>
        <p className="ws-sub">
          <Link className="ws-link" href="/workspace" prefetch={false}>
            {t.overview}
          </Link>
        </p>
      </div>
    </main>
  );
}
