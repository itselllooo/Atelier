import { Icon, type IconName } from '../icons/Icon';
import { Logo } from '../icons/Logo';
import { MemoryReadout } from './MemoryReadout';
import './Sidebar.css';

export type Page = 'library' | 'analytics' | 'settings';

interface SidebarProps {
  page: Page;
  onNavigate: (page: Page) => void;
  showMemory: boolean;
}

export function Sidebar({ page, onNavigate, showMemory }: SidebarProps) {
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
      {item('analytics', 'Analytics', 'chart')}
      <div className="sidebar-space" data-tauri-drag-region />
      {item('settings', 'Settings', 'settings')}
      {showMemory && <MemoryReadout />}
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
