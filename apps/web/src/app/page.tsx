import { notFound } from 'next/navigation';
import { connection } from 'next/server';

import { api } from '@/lib/api';

/**
 * Temporary, non-product status page (spec FR-011). It is not a public route: production
 * returns 404 here (not just noindex), and the first public-site feature replaces it.
 */
export default async function StatusPage() {
  await connection();
  if (process.env.APP_ENV === 'production') {
    notFound();
  }

  const result = await api().getReadiness();
  const ready = result.kind === 'ok' && result.data.status === 'ready';
  const summary =
    result.kind === 'unavailable'
      ? 'API unavailable'
      : result.kind === 'problem'
        ? 'API error'
        : ready
          ? 'Ready'
          : 'Not ready';

  return (
    <main className="mx-auto max-w-xl px-6 py-16">
      <h1 className="text-2xl font-semibold">Platform status</h1>
      <p className="mt-2 text-neutral-700">
        Development placeholder. Shows whether the API can serve traffic.
      </p>

      <dl className="mt-8 divide-y divide-neutral-200 border-y border-neutral-200">
        <Row label="API readiness" value={summary} testId="readiness" />
        {result.kind === 'ok' && (
          <>
            <Row label="Database" value={result.data.checks.database} />
            <Row label="Migrations" value={result.data.checks.migrations} />
            <Row label="Version" value={result.data.version} />
          </>
        )}
      </dl>

      {!ready && (
        <p className="mt-6 text-neutral-700">
          Degraded: the web app is running, but the API is not ready. It recovers automatically once
          its dependencies are back.
        </p>
      )}
    </main>
  );
}

function Row({ label, value, testId }: { label: string; value: string; testId?: string }) {
  return (
    <div className="flex justify-between gap-4 py-3">
      <dt className="text-neutral-700">{label}</dt>
      <dd className="font-medium" data-testid={testId}>
        {value}
      </dd>
    </div>
  );
}
