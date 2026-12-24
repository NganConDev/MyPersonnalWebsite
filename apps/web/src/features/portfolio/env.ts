export type AppEnv = 'development' | 'test' | 'production';

/** This process's environment; anything but production or test is development. */
export const appEnv = (): AppEnv => {
  const env = process.env.APP_ENV;
  return env === 'production' || env === 'test' ? env : 'development';
};
