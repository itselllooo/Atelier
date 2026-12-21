import type { ReactNode } from 'react';
import { Icon, type IconName } from '../../icons/Icon';
import './Notice.css';

interface NoticeProps {
  icon: IconName;
  title: string;
  children: ReactNode;
  action?: ReactNode;
}

/** Takes the place of something that can't be shown, and says why. */
export function Notice({ icon, title, children, action }: NoticeProps) {
  return (
    <div className="notice" role="status">
      <Icon name={icon} size={24} />
      <div className="notice-text">
        <p className="notice-title">{title}</p>
        <p>{children}</p>
      </div>
      {action}
    </div>
  );
}
