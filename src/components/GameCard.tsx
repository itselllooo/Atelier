import { useState } from 'react';
import { Icon } from '../icons/Icon';
import { CoverFallback } from './CoverFallback';
import { StoreBadge, storeNames, type StoreId } from './StoreBadge';
import './GameCard.css';

interface GameCardProps {
  title: string;
  store: StoreId;
  /** The line under the title, for example "186 hours". */
  meta: string;
  /** Address of the cover, already resized to the size it's shown at. */
  cover?: string;
  /** The store's launcher is gone, so the game can't start. */
  storeMissing?: boolean;
  /** Opens the game's page. Without it the cover isn't a button. */
  onOpen?: () => void;
  onPlay: () => void;
}

export function GameCard({
  title,
  store,
  meta,
  cover,
  storeMissing = false,
  onOpen,
  onPlay,
}: GameCardProps) {
  // A cover that fails to load shows the plain cover, never a broken image.
  const [failed, setFailed] = useState<string>();
  const art = cover && cover !== failed ? cover : undefined;

  const content = (
    <>
      <span className={storeMissing ? 'game-card-cover store-missing' : 'game-card-cover'}>
        {art ? (
          <img
            className="game-card-art"
            src={art}
            alt=""
            decoding="async"
            onError={() => setFailed(art)}
          />
        ) : (
          <CoverFallback title={title} />
        )}
        {storeMissing && (
          <span className="game-card-notice">
            <Icon name="triangle-alert" size={16} />
            <span>Store not found</span>
          </span>
        )}
        <span className="game-card-badge">
          <StoreBadge store={store} variant="logo" />
        </span>
      </span>
      <span className="game-card-text">
        <span className="game-card-title">{title}</span>
        <span className="game-card-meta">{meta}</span>
      </span>
    </>
  );

  const details = [title, meta, storeNames[store], storeMissing && 'Store not found'];
  return (
    <article className="game-card">
      {onOpen ? (
        <button
          type="button"
          className="game-card-open"
          aria-label={details.filter(Boolean).join(', ')}
          onClick={onOpen}
        >
          {content}
        </button>
      ) : (
        <div className="game-card-open">{content}</div>
      )}
      {!storeMissing && (
        <button
          type="button"
          className="game-card-play"
          aria-label={`Play ${title}`}
          title={`Play ${title}`}
          onClick={onPlay}
        >
          <Icon name="play" size={18} />
        </button>
      )}
    </article>
  );
}

/** Stands in for a card while games load. */
export function GameCardPlaceholder() {
  return (
    <div className="game-card" aria-hidden="true">
      <span className="game-card-cover" />
      <span className="placeholder placeholder-title" />
      <span className="placeholder placeholder-meta" />
    </div>
  );
}
