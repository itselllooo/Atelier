import { useState, type ReactNode } from 'react';
import { Dialog } from '../../components/Dialog';
import { IconButton } from '../../components/IconButton';
import './Viewer.css';

interface ViewerProps {
  title: string;
  /** Which one to show first. */
  start: number;
  total: number;
  onClose: () => void;
  children: (at: number) => ReactNode;
}

/** One picture at a time, large, with the arrow keys to move between them. */
export function Viewer({ title, start, total, onClose, children }: ViewerProps) {
  const [at, setAt] = useState(start);
  const move = (step: number) => setAt((now) => (now + step + total) % total);

  return (
    <Dialog labelledBy="viewer-title" onClose={onClose} wide>
      <div
        className="viewer"
        onKeyDown={(event) => {
          // The arrow keys belong to a video while it has focus.
          if (event.target instanceof HTMLVideoElement) return;
          if (event.key === 'ArrowRight') move(1);
          if (event.key === 'ArrowLeft') move(-1);
        }}
      >
        <div className="viewer-header">
          <h2 id="viewer-title" className="viewer-title">
            {title}
          </h2>
          <p className="game-section-note" role="status">
            {at + 1} of {total}
          </p>
          <IconButton icon="chevron-left" label="Previous" onClick={() => move(-1)} />
          <IconButton icon="chevron-right" label="Next" onClick={() => move(1)} data-autofocus />
          <IconButton icon="x" label="Close" onClick={onClose} />
        </div>
        <div className="viewer-picture">{children(at)}</div>
      </div>
    </Dialog>
  );
}

/** Give it a `key` that changes with the picture, so a problem with one
 * doesn't stick to the next. */
export function LargePicture({ src, alt, problem }: { src: string; alt: string; problem: string }) {
  const [failed, setFailed] = useState(false);
  if (failed) return <p className="viewer-problem">{problem}</p>;
  return <img src={src} alt={alt} onError={() => setFailed(true)} />;
}
