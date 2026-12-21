import { useEffect } from 'react';
import { Logo } from '../icons/Logo';
import './Intro.css';

/** Atelier's name for a moment, while the library loads behind it. A click or
 * any key skips it. */
export function Intro({ onDone }: { onDone: () => void }) {
  useEffect(() => {
    window.addEventListener('keydown', onDone);
    return () => window.removeEventListener('keydown', onDone);
  }, [onDone]);

  return (
    <div
      className="intro"
      aria-hidden="true"
      onClick={onDone}
      onAnimationEnd={(event) => event.animationName === 'intro-out' && onDone()}
    >
      <span className="intro-mark">
        <Logo size={128} />
      </span>
      <span className="intro-name">Atelier</span>
    </div>
  );
}
