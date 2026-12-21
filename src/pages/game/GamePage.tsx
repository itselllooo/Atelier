import { useCallback, useEffect, useRef, useState } from 'react';
import { Banner } from '../../components/Banner';
import { Button } from '../../components/Button';
import { IconButton } from '../../components/IconButton';
import { StatTile } from '../../components/StatTile';
import {
  findSteam,
  openPage,
  refreshLibrary,
  retryDetails,
  setFavorite,
  storeIsGone,
  useBackendEvent,
  type GamePageData,
  type GameRow,
} from '../../lib/backend';
import { bytes, count, day, onDay, playtime, sourceNames, time } from '../../lib/format';
import { EditGameDialog } from './EditGameDialog';
import { GameMenu } from './GameMenu';
import { Hero } from './Hero';
import { Media } from './Media';
import { Notice } from './Notice';
import { ReviewList } from './ReviewList';
import './GamePage.css';

/** The slim bar's height, as in GamePage.css. */
const BAR_HEIGHT = 64;

interface GamePageProps {
  id: number;
  onBack: () => void;
  onPlay: (game: GameRow) => void;
  onSettings: () => void;
  onMessage: (text: string) => void;
  /** The bar with Play is showing, because the page is scrolled. */
  onPinned: (pinned: boolean) => void;
}

export function GamePage({ id, onBack, onPlay, onSettings, onMessage, onPinned }: GamePageProps) {
  const [page, setPage] = useState<GamePageData | null>();
  const [editing, setEditing] = useState(false);
  const [pinned, setPinned] = useState(false);
  const [trailerAsked, setTrailerAsked] = useState(0);
  const actions = useRef<HTMLDivElement>(null);

  const load = useCallback(() => {
    openPage(id).then(setPage, () => setPage(null));
  }, [id]);
  useEffect(load, [load]);
  useBackendEvent<number>('details-changed', (changed) => changed === id && load());
  useBackendEvent('library-changed', load);

  // When Play scrolls out of view, a slim bar keeps it in reach.
  const shown = page != null;
  useEffect(() => {
    const element = actions.current;
    if (!element) return;
    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries.at(-1);
        const above =
          entry !== undefined && !entry.isIntersecting && entry.boundingClientRect.top < BAR_HEIGHT;
        setPinned(above);
        onPinned(above);
      },
      { rootMargin: `-${BAR_HEIGHT}px 0px 0px 0px` },
    );
    observer.observe(element);
    return () => {
      observer.disconnect();
      onPinned(false);
    };
    // The buttons exist once the page has loaded.
  }, [shown]);

  // Uninstalled while the page was open.
  useEffect(() => {
    if (page === null) onBack();
  }, [page]);

  if (!page) return null;
  const { game, details, reviews, state } = page;
  const fail = (reason: unknown) => onMessage(String(reason));
  const hasMedia = details != null && details.trailers.length + details.photos.length > 0;
  const custom = game.source === 'custom';
  const store = sourceNames[game.source];
  const cantPlay = storeIsGone(game.source, page.store) && !game.directStart;

  const about: [string, string][] = [];
  if (details?.developers.length) about.push(['Developer', details.developers.join(', ')]);
  if (details?.genres.length) about.push(['Genre', details.genres.slice(0, 3).join(', ')]);
  if (details?.released) about.push(['Released', details.released]);

  return (
    <div className="game-page">
      <div className={pinned ? 'pinned-bar pinned-bar-shown' : 'pinned-bar'} inert={!pinned}>
        <div className="pinned-bar-content" data-tauri-drag-region>
          <IconButton icon="arrow-left" label="Back to library" onClick={onBack} />
          <p className="pinned-bar-title">{game.title}</p>
          <Button kind="primary" icon="play" disabled={cantPlay} onClick={() => onPlay(game)}>
            Play
          </Button>
        </div>
      </div>

      <Hero game={game} loading={state === 'loading'} onBack={onBack} />

      <div className="game-body">
        {cantPlay && (
          <Banner
            kind="warning"
            action={
              game.source === 'steam' ? (
                <Button onClick={() => findSteam().catch(fail)}>Find Steam</Button>
              ) : (
                <Button onClick={() => refreshLibrary().catch(fail)}>Check again</Button>
              )
            }
          >
            {store} was not found on this PC. {game.title} can’t start until {store} is back.
          </Banner>
        )}
        <div ref={actions} className="game-actions">
          <Button
            kind="primary"
            size="large"
            icon="play"
            disabled={cantPlay}
            onClick={() => onPlay(game)}
          >
            Play
          </Button>
          {details?.trailers.length ? (
            <Button size="large" onClick={() => setTrailerAsked((n) => n + 1)}>
              Watch trailer
            </Button>
          ) : (
            state === 'nothing' && (
              <Button size="large" onClick={() => setEditing(true)}>
                Edit details
              </Button>
            )
          )}
          <span className={game.favorite ? 'favorite favorite-on' : 'favorite'}>
            <IconButton
              icon="heart"
              label={game.favorite ? 'Remove from favorites' : 'Add to favorites'}
              aria-pressed={game.favorite}
              onClick={() => setFavorite(id, !game.favorite).catch(fail)}
            />
          </span>
          <GameMenu
            game={game}
            onEdit={() => setEditing(true)}
            onGone={onBack}
            onError={fail}
          />
          <p className="game-source">
            {custom
              ? `Added by you ${onDay(game.addedAt)}`
              : cantPlay
                ? `${store} not found`
                : `Installed from ${store}`}
          </p>
        </div>

        <div className={about.length > 0 || details?.description ? 'game-columns' : ''}>
          <div className="game-main">
            <div className="game-stats">
              {playtime(game.playtimeMinutes) && (
                <StatTile
                  label="Playtime"
                  value={playtime(game.playtimeMinutes) ?? ''}
                  note={`Counted by ${sourceNames[game.source]}`}
                />
              )}
              <StatTile
                label="Last played"
                value={game.lastPlayedAt ? day(game.lastPlayedAt) : 'Not yet'}
                note={game.lastPlayedAt ? `At ${time(game.lastPlayedAt)}` : 'Press Play to start'}
              />
              {game.achievementsTotal !== null && (
                <StatTile
                  label="Achievements"
                  value={`${game.achievementsDone ?? 0} of ${game.achievementsTotal}`}
                  note={`Counted by ${sourceNames[game.source]}`}
                />
              )}
              {game.sizeBytes !== null && (
                <StatTile
                  label="Size on disk"
                  value={bytes(game.sizeBytes)}
                  note={game.installDir ? `On ${game.installDir.slice(0, 2).toUpperCase()}` : ''}
                />
              )}
            </div>

            {state === 'offline' && (
              <Notice
                icon="wifi-off"
                title="Trailers and photos need the internet"
                action={<Button onClick={() => retry()}>Try again</Button>}
              >
                {!cantPlay && 'Play still works. '}These will load when you reconnect.
              </Notice>
            )}
            {state === 'unavailable' && (
              <Notice
                icon="info"
                title="The store didn’t answer"
                action={<Button onClick={() => retry()}>Try again</Button>}
              >
                {!cantPlay && 'Play still works. '}Trailers, photos and reviews may load later.
              </Notice>
            )}
            {state === 'nothing' && (
              <Notice
                icon="info"
                title="No details found for this game"
                action={<Button onClick={() => setEditing(true)}>Edit details</Button>}
              >
                Everything still works. If its name is different in stores, change it here.
              </Notice>
            )}
            {state === 'off' && (
              <Notice
                icon="info"
                title="Downloads are turned off"
                action={<Button onClick={onSettings}>Open Settings</Button>}
              >
                Turn on “Download artwork and reviews” to see trailers, photos and reviews.
              </Notice>
            )}
            {state === 'loading' && (
              <section className="game-section" aria-label="Loading details">
                <h2 className="game-heading">Trailers and photos</h2>
                <div className="media-grid" aria-hidden="true">
                  {Array.from({ length: 5 }, (_, index) => (
                    <span key={index} className="media-placeholder" />
                  ))}
                </div>
              </section>
            )}
            {hasMedia && <Media game={game} details={details} trailerAsked={trailerAsked} />}
            {reviews && reviews.items.length > 0 && (
              <section className="game-section" aria-labelledby="reviews-heading">
                <div className="game-section-header">
                  <h2 id="reviews-heading" className="game-heading">
                    Reviews
                  </h2>
                  {reviews.total > 0 && (
                    <p className="game-section-note">
                      {reviews.summary}: {Math.round((100 * reviews.positive) / reviews.total)}% of{' '}
                      {count(reviews.total, 'review', 'reviews')} on Steam
                    </p>
                  )}
                </div>
                <ReviewList reviews={reviews.items} />
              </section>
            )}
          </div>

          {(about.length > 0 || details?.description) && (
            <aside className="game-side">
              <section className="about" aria-labelledby="about-heading">
                <h2 id="about-heading" className="about-heading">
                  About
                </h2>
                {details?.description && <p className="about-text">{details.description}</p>}
                {about.length > 0 && (
                  <dl className="about-rows">
                    {about.map(([name, value]) => (
                      <div key={name} className="about-row">
                        <dt>{name}</dt>
                        <dd>{value}</dd>
                      </div>
                    ))}
                  </dl>
                )}
              </section>
            </aside>
          )}
        </div>
      </div>

      {editing && (
        <EditGameDialog
          game={game}
          onClose={() => setEditing(false)}
          onSaved={() => {
            setEditing(false);
            load();
          }}
        />
      )}
    </div>
  );

  function retry() {
    retryDetails(id).then(load, fail);
  }
}
