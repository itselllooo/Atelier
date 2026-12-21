import { useState } from 'react';
import { IconButton } from '../../components/IconButton';
import { artworkUrl, type GamePageData } from '../../lib/backend';
import { sourceNames } from '../../lib/format';
import './Hero.css';

interface HeroProps {
  game: GamePageData['game'];
  loading: boolean;
  onBack: () => void;
}

/** The large picture at the top, with the game's logo. Without a picture, the
 * game's name on a plain background, with the line and dot. */
export function Hero({ game, loading, onBack }: HeroProps) {
  const [failed, setFailed] = useState<string[]>([]);
  const fail = (url: string) => setFailed((urls) => [...urls, url]);
  // Measured once: resizing the window shouldn't load the picture again.
  const [width] = useState(() => Math.max(window.innerWidth - 80, 1200));

  const picture = game.hero && artworkUrl(game.id, 'hero', game.hero, width);
  const logo = game.logo && artworkUrl(game.id, 'logo', game.logo, 420);
  const hasPicture = picture && !failed.includes(picture);
  const hasLogo = logo && !failed.includes(logo);

  return (
    <div className={hasPicture ? 'hero' : 'hero hero-plain'} data-tauri-drag-region>
      {hasPicture && (
        <>
          <img className="hero-picture" src={picture} alt="" onError={() => fail(picture)} />
          <span className="hero-scrim" />
        </>
      )}
      <div className="hero-back">
        <IconButton icon="arrow-left" label="Back to library" surface="art" onClick={onBack} />
      </div>
      {hasPicture && hasLogo ? (
        <h1 id="page-title" className="hero-logo">
          <img src={logo} alt={game.title} onError={() => fail(logo)} />
        </h1>
      ) : (
        <div className="hero-name">
          <h1 id="page-title" className="hero-title">
            {game.title}
          </h1>
          {!hasPicture && !loading && <p className="hero-store">{sourceNames[game.source]}</p>}
        </div>
      )}
    </div>
  );
}
