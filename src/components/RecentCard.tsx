import { useState } from 'react';
import { CoverFallback } from './CoverFallback';
import { IconButton } from './IconButton';
import './RecentCard.css';

interface RecentCardProps {
  /** Finds the card again after its game's page. */
  id?: number;
  title: string;
  /** The line under the title, for example "Played today". */
  meta: string;
  /** Address of the wide artwork, already resized to the size it's shown at. */
  art?: string;
  /** Opens the game's page. Without it the picture isn't a button. */
  onOpen?: () => void;
  onPlay: () => void;
  /** Set when the game can't start, with the reason. */
  playBlocked?: string;
}

export function RecentCard({ id, title, meta, art, onOpen, onPlay, playBlocked }: RecentCardProps) {
  const [failed, setFailed] = useState<string>();
  const picture =
    art && art !== failed ? (
      <img src={art} alt="" decoding="async" onError={() => setFailed(art)} />
    ) : (
      <CoverFallback title={title} />
    );
  return (
    <article className="recent-card">
      {onOpen ? (
        <button
          type="button"
          className="recent-card-art"
          data-recent={id}
          aria-label={`${title}, ${meta}`}
          onClick={onOpen}
        >
          {picture}
        </button>
      ) : (
        <div className="recent-card-art">{picture}</div>
      )}
      <div className="recent-card-row">
        <div className="recent-card-text" aria-hidden={onOpen ? true : undefined}>
          <p className="recent-card-title">{title}</p>
          <p className="recent-card-meta">{playBlocked ?? meta}</p>
        </div>
        <IconButton
          icon="play"
          label={playBlocked ? `${title} can’t start. ${playBlocked}` : `Play ${title}`}
          onClick={onPlay}
          disabled={Boolean(playBlocked)}
        />
      </div>
    </article>
  );
}

/** Stands in for a card while games load. */
export function RecentCardPlaceholder() {
  return (
    <div className="recent-card" aria-hidden="true">
      <span className="recent-card-art" />
      <span className="placeholder placeholder-title" />
      <span className="placeholder placeholder-meta" />
    </div>
  );
}
