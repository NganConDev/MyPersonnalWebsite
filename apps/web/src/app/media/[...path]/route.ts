import { readFile } from 'node:fs/promises';

import { appEnv, assetPath, content } from '@/content';
import { mediaFiles } from '@/content/load';

/**
 * Content images (plan §6). Serves only files the loaded content shows, so drafts,
 * documents and source files are never reachable. Rasters reach visitors through
 * /_next/image; SVG diagrams are served directly with a sandboxing policy.
 */
const TYPES: Record<string, string> = {
  png: 'image/png',
  jpg: 'image/jpeg',
  jpeg: 'image/jpeg',
  webp: 'image/webp',
  avif: 'image/avif',
  svg: 'image/svg+xml',
};

const missing = () => new Response(null, { status: 404, headers: { 'Cache-Control': 'no-store' } });

export async function GET(_: Request, { params }: { params: Promise<{ path: string[] }> }) {
  const file = (await params).path.join('/');
  const type = TYPES[file.split('.').pop()?.toLowerCase() ?? ''];
  const at = assetPath(file);
  if (!type || !at || !mediaFiles(content().set).has(file)) return missing();
  let body: Buffer;
  try {
    body = await readFile(at);
  } catch {
    return missing();
  }
  return new Response(new Uint8Array(body), {
    headers: {
      'Content-Type': type,
      'Content-Security-Policy': "default-src 'none'; style-src 'unsafe-inline'; sandbox",
      'X-Content-Type-Options': 'nosniff',
      'Cross-Origin-Resource-Policy': 'same-origin',
      // Drafts and fixtures change while editing; published images are stable.
      'Cache-Control': appEnv() === 'production' ? 'public, max-age=3600' : 'no-store',
    },
  });
}
