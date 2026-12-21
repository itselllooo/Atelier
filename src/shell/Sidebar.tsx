import { Icon, type IconName } from '../icons/Icon';
import { Logo } from '../icons/Logo';
import { MemoryReadout } from './MemoryReadout';
import './Sidebar.css';

export type Page = 'library' | 'overlay' | 'wrapped' | 'settings';

interface SidebarProps {
  page: Page;
  onNavigate: (page: Page) => void;
}

export function Sidebar({ page, onNavigate }: SidebarProps) {
  const item = (target: Page, label: string, icon: IconName) => (
    <RailItem
      label={label}
      icon={icon}
      current={page === target}
      onClick={() => onNavigate(target)}
    />
  );
  return (
    <nav className="sidebar" aria-label="Main">
      <div className="sidebar-brand" data-tauri-drag-region="deep">
        <Logo size={48} />
        Atelier
      </div>
      {item('library', 'Library', 'library')}
      {item('overlay', 'Overlay', 'gauge')}
      {item('wrapped', 'Wrapped', 'sparkles')}
      <div className="sidebar-space" data-tauri-drag-region />
      {item('settings', 'Settings', 'settings')}
      <MemoryReadout />
    </nav>
  );
}

interface RailItemProps {
  label: string;
  icon: IconName;
  current: boolean;
  onClick: () => void;
}

export function RailItem({ label, icon, current, onClick }: RailItemProps) {
  return (
    <button
      type="button"
      className="rail-item"
      aria-current={current ? 'page' : undefined}
      onClick={onClick}
    >
      <Icon name={icon} size={22} />
      {label}
    </button>
  );
}
