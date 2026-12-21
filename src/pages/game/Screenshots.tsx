import { useState } from 'react';
import { Button } from '../../components/Button';
import {
  openScreenshotsFolder,
  screenshotUrl,
  type GamePageData,
  type Screenshot,
} from '../../lib/backend';
import { taken } from '../../lib/format';
import { Notice } from './Notice';
import { LargePicture, Viewer } from './Viewer';
import './Screenshots.css';

interface ScreenshotsProps {
  game: GamePageData['game'];
  /** The newest first. */
  shots: Screenshot[];
  onError: (reason: unknown) => void;
}

/** The latest four of the user's own screenshots, and all of them in a
 * dialog. */
export function Screenshots({ game, shots, onError }: ScreenshotsProps) {
  const [open, setOpen] = useState<number>();

  if (shots.length === 0) {
    return (
      <Notice icon="camera" title="No screenshots yet">
        {game.source === 'steam'
          ? 'Press F12 while playing to save one here.'
          : 'Press Windows + Alt + Print Screen while playing to save one here.'}
      </Notice>
    );
  }
  return (
    <section className="game-section" aria-labelledby="screenshots-heading">
      <div className="game-section-header">
        <h2 id="screenshots-heading" className="game-heading">
          Your screenshots
        </h2>
        <span className="screenshots-actions">
          {shots.length > 4 && (
            <Button kind="ghost" onClick={() => setOpen(0)}>
              See all {shots.length}
            </Button>
          )}
          <Button kind="ghost" onClick={() => openScreenshotsFolder(game.id).catch(onError)}>
            Open folder
          </Button>
        </span>
      </div>
      <ul className="screenshots">
        {shots.slice(0, 4).map((shot, index) => (
          <li key={shot.key}>
            <ShotButton game={game} shot={shot} onClick={() => setOpen(index)} />
          </li>
        ))}
      </ul>
      {open !== undefined && (
        <Viewer
          title={game.title}
          start={open}
          total={shots.length}
          onClose={() => setOpen(undefined)}
        >
          {(at) => {
            const shot = shots[at];
            return (
              shot && (
                <LargePicture
                  key={shot.key}
                  src={screenshotUrl(game.id, shot.key, Math.min(window.innerWidth, 1920), true)}
                  alt={`Your screenshot, ${taken(shot.takenAt)}`}
                  problem="This screenshot couldn’t be opened. It may have been moved or deleted."
                />
              )
            );
          }}
        </Viewer>
      )}
    </section>
  );
}

function ShotButton({
  game,
  shot,
  onClick,
}: {
  game: GamePageData['game'];
  shot: Screenshot;
  onClick: () => void;
}) {
  const [failed, setFailed] = useState(false);
  const when = taken(shot.takenAt);
  return (
    <>
      <button
        type="button"
        className="media-photo screenshot"
        aria-label={`Open screenshot, ${when}`}
        onClick={onClick}
      >
        {!failed && (
          <img
            src={screenshotUrl(game.id, shot.key, 310)}
            alt=""
            loading="lazy"
            onError={() => setFailed(true)}
          />
        )}
      </button>
      <p className="screenshot-time">{when}</p>
    </>
  );
}
