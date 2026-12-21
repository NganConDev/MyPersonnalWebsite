import type { MetadataRoute } from 'next';

/** Web app manifest for home-screen shortcuts (Feature 003A, FR-005). Icons come from scripts/brand.mjs. */
export default function manifest(): MetadataRoute.Manifest {
  return {
    name: 'NNK',
    short_name: 'NNK',
    start_url: '/',
    display: 'browser',
    background_color: '#f7fafc',
    theme_color: '#0866d9',
    icons: [
      { src: '/brand/icon-192.png', sizes: '192x192', type: 'image/png' },
      { src: '/brand/icon-512.png', sizes: '512x512', type: 'image/png' },
      { src: '/brand/maskable-512.png', sizes: '512x512', type: 'image/png', purpose: 'maskable' },
    ],
  };
}
