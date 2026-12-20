import localFont from 'next/font/local';

export const newsreader = localFont({
  src: './newsreader.woff2',
  weight: '200 800',
  variable: '--editorial',
  fallback: ['Georgia', 'serif'],
  adjustFontFallback: 'Times New Roman',
  display: 'swap',
  preload: false,
});
export const geist = localFont({
  src: './geist.woff2',
  weight: '100 900',
  variable: '--sans',
  fallback: ['system-ui', 'sans-serif'],
  display: 'swap',
  preload: false,
});
export const jetbrains = localFont({
  src: './jetbrainsmono.woff2',
  weight: '100 800',
  variable: '--mono',
  fallback: ['monospace'],
  adjustFontFallback: false,
  display: 'swap',
  preload: false,
});
