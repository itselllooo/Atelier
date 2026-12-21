import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Icon, type IconName } from '../icons/Icon';
import { IconButton } from './IconButton';
import './Menu.css';

interface MenuProps {
  /** Says what the button opens, for example "More". */
  label: string;
  /** Called each time the menu opens. */
  onOpen?: () => void;
  /** Gets a function that closes the menu. */
  children: (close: () => void) => ReactNode;
}

/** The "…" button and its list. The arrow keys move through it, Esc and a
 * click elsewhere close it. */
export function Menu({ label, onOpen, children }: MenuProps) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);

  const items = () => [
    ...(box.current?.querySelectorAll<HTMLElement>('.menu button:not(:disabled)') ?? []),
  ];
  const close = () => {
    setOpen(false);
    box.current?.querySelector<HTMLElement>('.icon-button')?.focus();
  };

  useEffect(() => {
    if (!open) return;
    items()[0]?.focus();
    const outside = (event: PointerEvent) => {
      if (!box.current?.contains(event.target as Node)) setOpen(false);
    };
    document.addEventListener('pointerdown', outside);
    return () => document.removeEventListener('pointerdown', outside);
  }, [open]);

  return (
    <div
      ref={box}
      className="menu-box"
      onKeyDown={(event) => {
        if (!open) return;
        if (event.key === 'Escape') {
          close();
        } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
          event.preventDefault();
          const all = items();
          const at = all.indexOf(document.activeElement as HTMLElement);
          const step = event.key === 'ArrowDown' ? 1 : -1;
          all[(at + step + all.length) % all.length]?.focus();
        } else if (event.key === 'Home' || event.key === 'End') {
          event.preventDefault();
          items()
            .at(event.key === 'Home' ? 0 : -1)
            ?.focus();
        }
      }}
      onBlur={(event) => {
        // Tab leaves the menu and closes it.
        const next = event.relatedTarget;
        if (next && !box.current?.contains(next)) setOpen(false);
      }}
    >
      <IconButton
        icon="ellipsis"
        label={label}
        aria-expanded={open}
        onClick={() => {
          if (!open) onOpen?.();
          setOpen(!open);
        }}
      />
      {open && <div className="menu">{children(close)}</div>}
    </div>
  );
}

interface MenuItemProps {
  icon: IconName;
  onClick: () => void;
  children: ReactNode;
}

export function MenuItem({ icon, onClick, children }: MenuItemProps) {
  return (
    <button type="button" className="menu-item" onClick={onClick}>
      <Icon name={icon} size={18} />
      {children}
    </button>
  );
}
