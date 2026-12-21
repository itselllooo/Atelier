import type { ComponentProps } from 'react';
import { Icon, type IconName } from '../icons/Icon';
import './Button.css';

interface ButtonProps extends Omit<ComponentProps<'button'>, 'className' | 'type'> {
  /** `submit` sends the form it's in. */
  type?: 'button' | 'submit';
  kind?: 'primary' | 'secondary' | 'ghost';
  size?: 'medium' | 'large';
  icon?: IconName;
}

export function Button({
  type = 'button',
  kind = 'secondary',
  size = 'medium',
  icon,
  children,
  ...rest
}: ButtonProps) {
  return (
    <button type={type} className={`button button-${kind} button-${size}`} {...rest}>
      {icon && <Icon name={icon} size={size === 'large' ? 20 : 16} />}
      {children}
    </button>
  );
}
