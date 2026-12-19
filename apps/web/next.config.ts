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
};

export default config;
