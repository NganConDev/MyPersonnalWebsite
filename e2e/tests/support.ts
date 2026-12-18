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
