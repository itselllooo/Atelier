import type { ReactNode } from 'react';
import { Icon, type IconName } from '../icons/Icon';
import './Banner.css';

const icons = {
  info: 'info',
  warning: 'triangle-alert',
  offline: 'wifi-off',
} satisfies Record<string, IconName>;

interface BannerProps {
  kind: keyof typeof icons;
  children: ReactNode;
  /** Usually one secondary button. */
  action?: ReactNode;
}

export function Banner({ kind, children, action }: BannerProps) {
  return (
    <div className={`banner banner-${kind}`} role="status">
      <Icon name={icons[kind]} size={20} />
      <p className="banner-message">{children}</p>
      {action}
    </div>
  );
}
