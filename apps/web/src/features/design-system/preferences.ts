export const modes = ['system', 'light', 'dark'] as const;
export type Mode = (typeof modes)[number];
const preferences = {
  appearance: { choices: modes, path: '/' },
};
type Key = keyof typeof preferences;

export function readPreference(key: Key, ...values: (string | undefined)[]) {
  const { choices } = preferences[key];
  return choices.find((choice) => values.length === 1 && choice === values[0]) ?? choices[0];
}

type Origin = Pick<Location, 'hostname' | 'protocol'>;
export function preferenceCookie(key: Key, value: string, origin: Origin) {
  if (readPreference(key, value) !== value) return null;
  const secure = origin.protocol === 'https:';
  if (
    !secure &&
    !(origin.protocol === 'http:' && ['localhost', '127.0.0.1', '[::1]'].includes(origin.hostname))
  )
    return null;
  return (
    'ds_' +
    key +
    '=' +
    value +
    '; Max-Age=31536000; Path=' +
    preferences[key].path +
    '; SameSite=Lax' +
    (secure ? '; Secure' : '')
  );
}

export function savePreference(
  key: Key,
  value: string,
  target: { location: Origin; cookie: string } = document,
) {
  const cookie = preferenceCookie(key, value, target.location);
  if (!cookie) return;
  try {
    target.cookie = cookie;
  } catch {
    // The current page still works when the browser blocks storage.
  }
}
