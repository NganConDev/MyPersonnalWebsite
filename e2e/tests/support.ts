import AxeBuilder from '@axe-core/playwright';
import { expect, type Locator, type Page } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

export const isProd = (baseURL: string | undefined) => !!baseURL?.startsWith('https://');

const root = fileURLToPath(new URL('../../', import.meta.url));

/** Runs `docker compose` for the dev stack (used by the degraded-mode test). */
export function compose(...args: string[]) {
  execFileSync('docker', ['compose', '--env-file', '.env', '-f', 'infra/compose.yaml', ...args], {
    cwd: root,
    stdio: 'pipe',
  });
}

/**
 * Capture-only forced full repaint for the visual suites (D-087-5, D-092-1): a no-op layout
 * toggle, then two frames. The first raster after load anti-aliased rounded borders differently
 * between launches (1-3 levels); call this just before each `toHaveScreenshot`.
 */
export async function forceRepaint(page: Page) {
  await page.evaluate(async () => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync('html { padding-bottom: 1px; }');
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    document.documentElement.getBoundingClientRect();
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((x) => x !== sheet);
    document.documentElement.getBoundingClientRect();
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  });
}

// Shared accessibility probes (Feature 002, reused by Feature 003).
export async function checkAxe(page: Page) {
  const scan = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze();
  expect(scan.violations.map((v) => [v.id, v.nodes.map((n) => n.target)])).toEqual([]);
}
export async function noOverflow(page: Page) {
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    ),
  ).toBe(0);
}
export async function stateContrast(locator: Locator) {
  const values = await locator.evaluate((el) => {
    function luminance(rgb: string) {
      const channels = (rgb.match(/[\d.]+/g) ?? [])
        .map((s) => Number(s) / 255)
        .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
      return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
    }
    function ratio(a: string, b: string) {
      const x = luminance(a),
        y = luminance(b);
      return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
    }
    function bg(node: Element | null): string {
      if (!node) throw Error('No opaque background');
      const color = getComputedStyle(node).backgroundColor;
      return color === 'rgba(0, 0, 0, 0)' ? bg(node.parentElement) : color;
    }
    const style = getComputedStyle(el);
    const outer = bg(el.parentElement);
    return {
      text: ratio(style.color, bg(el)),
      edge: style.borderTopStyle === 'none' ? null : ratio(style.borderTopColor, outer),
      ring: style.outlineStyle === 'none' ? null : ratio(style.outlineColor, outer),
    };
  });
  expect(values.text).toBeGreaterThanOrEqual(4.5);
  if (values.edge !== null) expect(values.edge).toBeGreaterThanOrEqual(3);
  if (values.ring !== null) expect(values.ring).toBeGreaterThanOrEqual(3);
}

/** Opens the masthead language or appearance dropdown (003A FR-016, FR-017) if it is closed. */
export async function openDropdown(scope: Page | Locator, which: 'language' | 'appearance') {
  const button = scope.locator(`.dropdown.${which} > .dropdown-button`).first();
  if ((await button.getAttribute('aria-expanded')) !== 'true') await button.click();
}
