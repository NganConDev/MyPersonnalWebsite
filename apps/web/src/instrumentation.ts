import { validateWebEnv } from './config.ts';

/** Fail fast at server start on missing or invalid configuration (FR-014). */
export function register() {
  const problems = validateWebEnv(process.env);
  if (problems.length > 0) {
    // Names only: never print values.
    console.error(`invalid configuration: ${problems.join('; ')}`);
    process.exit(2);
  }
}
