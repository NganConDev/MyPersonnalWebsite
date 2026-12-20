import type { ComponentPropsWithoutRef } from 'react';
export function Button({
  variant = 'secondary',
  ...props
}: Omit<ComponentPropsWithoutRef<'button'>, 'className'> & { variant?: 'primary' | 'secondary' }) {
  return <button type="button" className={'action ' + variant} {...props} />;
}
export function TextLink(props: ComponentPropsWithoutRef<'a'>) {
  return <a className="text-link" {...props} />;
}
