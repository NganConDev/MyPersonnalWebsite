import assert from 'node:assert/strict';
import { test } from 'node:test';

import { imageAttrs } from './image.ts';

const v = (w: number) => ({ width: w, url: `/media/i/abc12345/${w}.webp` });

test('srcset lists the served variants; src is the first one wide enough for the column', () => {
  const a = imageAttrs(
    {
      url: '/media/i/abc12345/original.png',
      width: 2000,
      height: 1000,
      variants: [v(1280), v(320), v(960), v(640)],
    },
    's',
  );
  assert.equal(a.src, '/media/i/abc12345/960.webp');
  assert.equal(
    a.srcSet,
    '/media/i/abc12345/320.webp 320w, /media/i/abc12345/640.webp 640w, /media/i/abc12345/960.webp 960w, /media/i/abc12345/1280.webp 1280w',
  );
  assert.equal(a.sizes, 's');
  assert.deepEqual([a.width, a.height], [2000, 1000]);
});

test('a small image uses its largest variant; one without variants uses its own url', () => {
  assert.equal(
    imageAttrs({ url: 'u', width: 500, height: 300, variants: [v(320), v(500)] }, 's').src,
    '/media/i/abc12345/500.webp',
  );
  assert.deepEqual(imageAttrs({ url: '/media/i/h/original.png', width: 10, height: 5 }, 's'), {
    src: '/media/i/h/original.png',
    width: 10,
    height: 5,
  });
});
