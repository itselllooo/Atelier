// Animations are plain CSS. This only switches them on and off.
declare global {
  interface Window {
    /** Set by the Rust side before the page loads (src-tauri/src/window.rs). */
    __ATELIER_ANIMATIONS__?: boolean;
    /** The first window since the user signed in to Windows. */
    __ATELIER_INTRO__?: boolean;
    /** The setup pages weren't finished or skipped yet. */
    __ATELIER_SETUP__?: boolean;
  }
}

export function applyAnimations(on: boolean) {
  document.documentElement.dataset.motion = on ? 'on' : 'off';
}

export function startMotion() {
  applyAnimations(window.__ATELIER_ANIMATIONS__ ?? true);
}

export const setupWanted = () => window.__ATELIER_SETUP__ === true;

/** Never for people who asked Windows for less movement. The setup pages begin
 * with the logo too, so there it would be one too many. */
export const introWanted = () =>
  window.__ATELIER_INTRO__ === true &&
  !setupWanted() &&
  !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
