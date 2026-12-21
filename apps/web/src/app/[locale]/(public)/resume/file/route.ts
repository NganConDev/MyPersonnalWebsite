import { readFile } from 'node:fs/promises';

import { assetPath, content } from '@/content';
import { validLocale } from '@/features/design-system';
import { disposition, pickResume } from '@/features/portfolio/resume';

/** The approved résumé PDF (contracts/routes.md). Production content is approved-only. */
export async function GET(request: Request, { params }: { params: Promise<{ locale: string }> }) {
  const { locale } = await params;
  const missing = new Response(null, { status: 404, headers: { 'Cache-Control': 'no-store' } });
  if (!validLocale(locale)) return missing;
  const picked = pickResume(content().set, locale);
  const at = picked && assetPath(picked.resume.file);
  if (!picked || !at) return missing;
  let body: Buffer;
  try {
    body = await readFile(at);
  } catch {
    return missing;
  }
  const download = new URL(request.url).searchParams.get('download') === '1';
  return new Response(new Uint8Array(body), {
    headers: {
      'Content-Type': 'application/pdf',
      'Content-Disposition': disposition(
        download ? 'attachment' : 'inline',
        picked.resume.filename,
      ),
      'Content-Security-Policy': "default-src 'none'; sandbox",
      'X-Content-Type-Options': 'nosniff',
      'X-Robots-Tag': 'noindex',
      'Cache-Control': 'public, max-age=3600',
    },
  });
}
