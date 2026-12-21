import type { ComponentProps } from 'react';
import { Icon, type IconName } from '../icons/Icon';
import './IconButton.css';

interface IconButtonProps
  extends Omit<ComponentProps<'button'>, 'className' | 'type' | 'children' | 'aria-label'> {
  icon: IconName;
  /** Says what the button does: read aloud, and shown as a tooltip. */
  label: string;
  /** `art` keeps the button readable on top of artwork. */
  surface?: 'app' | 'art';
}

export function IconButton({ icon, label, surface = 'app', ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      className={`icon-button icon-button-${surface}`}
      aria-label={label}
      title={label}
      {...rest}
    >
      <Icon name={icon} size={18} />
    </button>
  );
}
