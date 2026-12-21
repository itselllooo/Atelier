// Animations are plain CSS. This only switches them on and off.
declare global {
  interface Window {
    /** Set by the Rust side before the page loads (src-tauri/src/window.rs). */
    __ATELIER_ANIMATIONS__?: boolean;
    /** The first window since the user signed in to Windows. */
    __ATELIER_INTRO__?: boolean;
  }
}

export function applyAnimations(on: boolean) {
  document.documentElement.dataset.motion = on ? 'on' : 'off';
}

export function startMotion() {
  applyAnimations(window.__ATELIER_ANIMATIONS__ ?? true);
}

/** Never for people who asked Windows for less movement. */
export const introWanted = () =>
  window.__ATELIER_INTRO__ === true &&
  !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
