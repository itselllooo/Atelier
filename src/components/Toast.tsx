import type { ReactNode } from 'react';
import { Icon, type IconName } from '../icons/Icon';
import './Toast.css';

interface ToastProps {
  icon: IconName;
  /** `good` shows the icon in green, `warning` in amber. */
  tone?: 'plain' | 'good' | 'warning';
  children: ReactNode;
  /** Ghost buttons, like Play and Undo. */
  actions?: ReactNode;
}

/** A short message at the bottom of the window. It stays until replaced or
 * dismissed, so nobody has to read against a timer. */
export function Toast({ icon, tone = 'plain', children, actions }: ToastProps) {
  return (
    <div className={`toast toast-${tone}`} role="status">
      <Icon name={icon} size={20} />
      <p className="toast-message">{children}</p>
      {actions && <div className="toast-actions">{actions}</div>}
    </div>
  );
}
