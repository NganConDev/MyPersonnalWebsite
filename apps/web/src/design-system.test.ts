import assert from 'node:assert/strict';
import { test } from 'node:test';
import { existsSync, readFileSync, readdirSync } from 'node:fs';

const dir = new URL('./features/design-system/', import.meta.url);

function ratio(a: string, b: string) {
  const luminance = (hex: string) => {
    const linear = (n: number) => (n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4);
    assert.match(hex, /^#[a-f0-9]{6}$/i);
    const v = (start: number) => linear(parseInt(hex.slice(start, start + 2), 16) / 255);
    return v(1) * 0.2126 + v(3) * 0.7152 + v(5) * 0.0722;
  };
  const x = luminance(a),
    y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

test('both schemes define every semantic role and pass contrast without rounding', () => {
  assert.ok(existsSync(new URL('tokens.css', dir)), 'missing semantic palette');
  const css = readFileSync(new URL('tokens.css', dir), 'utf8');
  const palettes = [...css.matchAll(/--ds-([a-z-]+):\s*(#[a-f\d]{6})/gi)];
  const roles = [
    'canvas',
    'surface',
    'text',
    'muted',
    'accent',
    'emphasis',
    'on-accent',
    'rule',
    'border',
    'error',
    'success',
    'warning',
  ];
  for (const family of ['space', 'font', 'radius', 'focus', 'duration', 'disabled', 'measure'])
    assert.ok(css.includes('--ds-' + family), family);
  for (const mode of ['light', 'dark']) {
    const color = (key: string) => {
      const token = palettes.find((m) => m[1] === mode + '-' + key)?.[2];
      assert.ok(token, mode + ' ' + key);
      return token;
    };
    for (const key of roles) color(key);
    for (const bg of ['canvas', 'surface']) {
      for (const role of [
        'text',
        'muted',
        'accent',
        'emphasis',
        'error',
        'success',
        'warning',
        'border',
      ])
        assert.ok(
          ratio(color(role), color(bg)) >= (role === 'border' ? 3 : 4.5),
          role + ' on ' + bg,
        );
    }
    for (const tone of ['accent', 'emphasis'])
      assert.ok(ratio(color('on-accent'), color(tone)) >= 4.5);
  }
  for (const path of readdirSync(dir, { recursive: true, encoding: 'utf8' })) {
    if (path !== 'tokens.css' && /\.(css|tsx)$/.test(path))
      assert.doesNotMatch(
        readFileSync(new URL(path, dir), 'utf8'),
        /#[a-f\d]{3,8}\b|(?:rgb|hsl|oklch)a?\(/i,
        path,
      );
  }
});

test('appearance accepts only a single valid choice and expires on schedule', async () => {
  assert.ok(existsSync(new URL('preferences.ts', dir)), 'appearance preference support missing');
  const { readPreference, preferenceCookie, savePreference } =
    await import('./features/design-system/preferences.ts');
  for (const value of [undefined, '', 'Dark', 'light; other=1', 'auto'])
    assert.equal(readPreference('appearance', value), 'system');
  assert.equal(readPreference('appearance', 'dark'), 'dark');
  assert.equal(readPreference('appearance', 'dark', 'dark'), 'system');
  assert.equal(
    preferenceCookie('appearance', 'dark', new URL('https://example.org')),
    'ds_appearance=dark; Max-Age=31536000; Path=/; SameSite=Lax; Secure',
  );
  assert.equal(preferenceCookie('appearance', 'invalid', new URL('https://example.org')), null);
  assert.equal(preferenceCookie('appearance', 'light', new URL('http://example.org')), null);
  assert.doesNotMatch(
    preferenceCookie('appearance', 'system', new URL('http://localhost')) ?? 'Secure',
    /Secure|Domain/,
  );
  assert.doesNotThrow(() =>
    savePreference('appearance', 'light', {
      location: new URL('http://localhost'),
      set cookie(_s: string) {
        throw Error('denied');
      },
    }),
  );
  const css = readFileSync(new URL('tokens.css', dir), 'utf8');
  assert.match(css, /color-scheme:\s*light dark/);
  for (const mode of ['light', 'dark'])
    assert.match(
      css,
      new RegExp(`data-mode=['"]${mode}['"]\\]\\s*\\{\\s*color-scheme:\\s*${mode};`),
    );
});
