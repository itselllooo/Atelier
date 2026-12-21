import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useState } from 'react';
import { Icon } from '../icons/Icon';
import './WindowControls.css';

interface WindowControlsProps {
  /** `art` keeps the buttons readable on top of artwork. */
  surface?: 'app' | 'art';
}

export function WindowControls({ surface = 'app' }: WindowControlsProps) {
  const maximized = useMaximized();
  return (
    <div className={`window-controls window-controls-${surface}`}>
      <button
        type="button"
        aria-label="Minimize"
        onClick={() => void getCurrentWindow().minimize()}
      >
        <Icon name="win-min" size={24} />
      </button>
      <button
        type="button"
        aria-label={maximized ? 'Restore' : 'Maximize'}
        onClick={() => void getCurrentWindow().toggleMaximize()}
      >
        <Icon name="win-max" size={24} />
      </button>
      <button
        type="button"
        className="window-close"
        aria-label="Close"
        onClick={() => void getCurrentWindow().close()}
      >
        <Icon name="win-close" size={24} />
      </button>
    </div>
  );
}

function useMaximized() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    // The component gallery runs in a normal browser.
    if (!isTauri()) return;
    // Every way of maximizing (button, double-click, Windows shortcuts)
    // resizes the page.
    const update = () => {
      getCurrentWindow().isMaximized().then(setMaximized, () => undefined);
    };
    update();
    window.addEventListener('resize', update);
    return () => window.removeEventListener('resize', update);
  }, []);

  return maximized;
}
