/** Web runtime configuration rules (FR-014, audit M01). Messages name variables, never values. */
export const APP_ENVS = ['development', 'test', 'production'] as const;
const REQUIRED = ['APP_ENV', 'API_INTERNAL_URL'] as const;

export function validateWebEnv(env: Record<string, string | undefined>): string[] {
  const missing = REQUIRED.filter((name) => !env[name]?.trim());
  if (missing.length > 0) {
    return [`missing required variables: ${missing.join(', ')}`];
  }
  const problems: string[] = [];
  if (!(APP_ENVS as readonly string[]).includes(env.APP_ENV ?? '')) {
    problems.push(`APP_ENV must be one of ${APP_ENVS.join('|')}`);
  }
  if (!isHttpOrigin(env.API_INTERNAL_URL ?? '')) {
    problems.push('API_INTERNAL_URL must be an http(s) origin without credentials');
  }
  return problems;
}

function isHttpOrigin(value: string): boolean {
  try {
    const url = new URL(value);
    return (
      (url.protocol === 'http:' || url.protocol === 'https:') && !url.username && !url.password
    );
  } catch {
    return false;
  }
}
