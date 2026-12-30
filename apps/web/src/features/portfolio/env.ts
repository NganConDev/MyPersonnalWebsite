export type AppEnv = 'development' | 'test' | 'production';

/** This process's environment; anything but production or test is development. */
export const appEnv = (): AppEnv => {
  const env = process.env.APP_ENV;
  return env === 'production' || env === 'test' ? env : 'development';
};

/**
 * Whether the footer says "Sample content": only when the API says the public content is
 * fixture-imported (`sample`), and never in production, whatever the API answers.
 */
export const showSample = (env: AppEnv, apiSample: boolean | undefined): boolean =>
  env !== 'production' && apiSample === true;
