import { defineConfig, globalIgnores } from 'eslint/config';
import nextVitals from 'eslint-config-next/core-web-vitals';
import nextTs from 'eslint-config-next/typescript';

export default defineConfig([
  ...nextVitals,
  ...nextTs,
  {
    // Principle III / AT-07: API types come only from @platform/api-client.
    files: ['src/**/*.{ts,tsx}'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          paths: [{ name: 'openapi-fetch', message: 'Use @platform/api-client.' }],
          patterns: [
            {
              group: ['@platform/api-client/*', '**/schema', '**/schema.d.ts'],
              message: 'Import API types from @platform/api-client only.',
            },
          ],
        },
      ],
      '@typescript-eslint/no-explicit-any': 'error',
    },
  },
  {
    files: ['src/lib/api.ts'],
    rules: {
      'no-restricted-syntax': [
        'error',
        {
          selector: 'TSInterfaceDeclaration, TSTypeAliasDeclaration',
          message: 'Do not declare API types here; use the generated types.',
        },
      ],
    },
  },
  {
    // 003A: Lucide is drawn from path data in one module, so no Lucide runtime ships (research R2).
    files: ['src/**/*.{ts,tsx}'],
    ignores: ['src/features/design-system/icons/index.tsx'],
    rules: {
      'no-restricted-imports': [
        'error',
        {
          paths: [{ name: 'openapi-fetch', message: 'Use @platform/api-client.' }],
          patterns: [
            {
              group: ['@platform/api-client/*', '**/schema', '**/schema.d.ts'],
              message: 'Import API types from @platform/api-client only.',
            },
            {
              group: ['lucide-react', 'lucide-react/*'],
              message: 'Use <Icon> from features/design-system/icons.',
            },
          ],
        },
      ],
    },
  },
  globalIgnores(['.next/**', 'out/**', 'build/**', 'next-env.d.ts']),
]);
