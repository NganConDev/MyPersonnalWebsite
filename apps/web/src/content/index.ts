import 'server-only';

import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { cache } from 'react';

import { fixtures } from './fixtures/index.ts';
import { select, type AppEnv } from './load.ts';
import { published } from './published/index.ts';
import type { ContentSet } from './schema.ts';

/** Server entry: the content set for this process's environment (plan §2). */
export const appEnv = (): AppEnv => {
  const env = process.env.APP_ENV;
  return env === 'production' || env === 'test' ? env : 'development';
};

// The standalone server and `next dev` both run with the app directory as cwd.
const contentDir = () => path.join(process.cwd(), 'src', 'content');
const localDir = () => path.join(process.cwd(), 'content.local');

function localDrafts(): Partial<ContentSet> | undefined {
  try {
    return JSON.parse(readFileSync(path.join(localDir(), 'content.json'), 'utf8'));
  } catch {
    return undefined;
  }
}

export const content = cache(() =>
  select(appEnv(), {
    published,
    fixtures,
    local: appEnv() === 'development' ? localDrafts() : undefined,
  }),
);

/**
 * Absolute path of a content asset, or undefined when the path escapes its folder or
 * points at local drafts outside development.
 */
export function assetPath(file: string): string | undefined {
  const local = file.startsWith('local/');
  if (local && appEnv() !== 'development') return undefined;
  const base = local ? path.join(localDir(), 'assets') : contentDir();
  const resolved = path.resolve(base, local ? file.slice('local/'.length) : file);
  return resolved.startsWith(base + path.sep) ? resolved : undefined;
}

export function assetSize(file: string): number | undefined {
  const at = assetPath(file);
  try {
    return at ? statSync(at).size : undefined;
  } catch {
    return undefined;
  }
}
