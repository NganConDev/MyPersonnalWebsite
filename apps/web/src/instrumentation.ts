/** Fail fast at server start when required configuration is missing (FR-014). */
const REQUIRED = ['APP_ENV', 'API_INTERNAL_URL'] as const;

export function register() {
  const missing = REQUIRED.filter((name) => !process.env[name]?.trim());
  if (missing.length > 0) {
    // Names only: never print values.
    console.error(`invalid configuration: missing required variables: ${missing.join(', ')}`);
    process.exit(2);
  }
}
