import { fileURLToPath } from 'node:url';

import type { NextConfig } from 'next';

const config: NextConfig = {
  output: 'standalone',
  poweredByHeader: false,
  reactStrictMode: true,
  // Monorepo: trace workspace dependencies from the repository root.
  outputFileTracingRoot: fileURLToPath(new URL('../../', import.meta.url)),
  // The generated client is shipped as TypeScript source.
  transpilePackages: ['@platform/api-client'],
  // Content assets are read at request time by /media and the résumé route. A release
  // build has no fixtures and must not even name their folder (release-scan).
  outputFileTracingIncludes: {
    '/**': [
      './src/content/assets/**/*',
      ...(process.env.CONTENT_RELEASE === '1' ? [] : ['./src/content/fixtures/assets/**/*']),
    ],
  },
};

export default config;
