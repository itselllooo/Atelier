export type Theme = 'dark' | 'light' | 'system';

declare global {
  interface Window {
    /** Set by the Rust side before the page loads (src-tauri/src/window.rs). */
    __ATELIER_THEME__?: Theme;
  }
}

const windowsIsLight = window.matchMedia('(prefers-color-scheme: light)');
let current: Theme = window.__ATELIER_THEME__ ?? 'dark';

function paint() {
  const light = current === 'light' || (current === 'system' && windowsIsLight.matches);
  document.documentElement.dataset.theme = light ? 'light' : 'dark';
}

/** Applies the saved theme, and follows Windows while the choice is "system". */
export function startTheme() {
  paint();
  windowsIsLight.addEventListener('change', paint);
}

export function currentTheme(): Theme {
  return current;
}

export function applyTheme(theme: Theme) {
  current = theme;
  paint();
}
