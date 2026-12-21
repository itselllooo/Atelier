import { useEffect, useRef, useState } from 'react';
import { Button } from '../../components/Button';
import { Icon } from '../../icons/Icon';
import { onlineArtUrl, type GameDetails, type GamePageData } from '../../lib/backend';
import { LargePicture, Viewer } from './Viewer';
import './Media.css';

interface MediaProps {
  game: GamePageData['game'];
  details: GameDetails;
  /** Goes up when "Watch trailer" is pressed. */
  trailerAsked: number;
}

/** One trailer or photo large, four photos next to it, and all of them in a
 * dialog. */
export function Media({ game, details, trailerAsked }: MediaProps) {
  const [open, setOpen] = useState<number>();
  const section = useRef<HTMLElement>(null);
  const { trailers, photos } = details;
  const total = trailers.length + photos.length;
  const hasTrailer = trailers.length > 0;
  // The first photo is the trailer's still: Steam's own ones are tiny.
  const small = photos.slice(1, 5);

  useEffect(() => {
    if (trailerAsked > 0) section.current?.scrollIntoView({ block: 'center' });
  }, [trailerAsked]);

  return (
    <section ref={section} className="game-section" aria-labelledby="media-heading">
      <div className="game-section-header">
        <h2 id="media-heading" className="game-heading">
          {hasTrailer ? 'Trailers and photos' : 'Photos'}
        </h2>
        {total > 5 && (
          <Button kind="ghost" onClick={() => setOpen(0)}>
            See all {total}
          </Button>
        )}
      </div>
      <div className={small.length > 0 ? 'media-grid' : 'media-grid media-grid-single'}>
        {hasTrailer ? (
          <TrailerPlayer game={game} details={details} index={0} playRequest={trailerAsked} />
        ) : (
          <PhotoButton game={game} index={0} width={640} onClick={() => setOpen(0)} />
        )}
        {small.map((photo, index) => (
          <PhotoButton
            key={photo.thumbnail}
            game={game}
            index={index + 1}
            width={308}
            onClick={() => setOpen(trailers.length + index + 1)}
          />
        ))}
      </div>
      {open !== undefined && (
        <Viewer
          title={game.title}
          start={open}
          total={total}
          onClose={() => setOpen(undefined)}
        >
          {(at) =>
            at < trailers.length ? (
              <TrailerPlayer key={at} game={game} details={details} index={at} />
            ) : (
              <LargePicture
                key={at}
                src={onlineArtUrl(
                  game.id,
                  'full',
                  at - trailers.length,
                  Math.min(window.innerWidth, 1920),
                )}
                alt={`Photo ${at - trailers.length + 1} of ${game.title}`}
                problem="This photo couldn’t load. Is there an internet connection?"
              />
            )
          }
        </Viewer>
      )}
    </section>
  );
}

function PhotoButton({
  game,
  index,
  width,
  onClick,
}: {
  game: MediaProps['game'];
  index: number;
  width: number;
  onClick: () => void;
}) {
  const [failed, setFailed] = useState(false);
  return (
    <button
      type="button"
      className="media-photo"
      aria-label={`Open photo ${index + 1}`}
      onClick={onClick}
    >
      {!failed && (
        <img
          src={onlineArtUrl(game.id, 'photo', index, width)}
          alt=""
          loading="lazy"
          onError={() => setFailed(true)}
        />
      )}
    </button>
  );
}

/** A still with a play button. The video loads only after a click, and is
 * fully unloaded when it leaves the page. */
function TrailerPlayer({
  game,
  details,
  index,
  playRequest = 0,
}: {
  game: MediaProps['game'];
  details: GameDetails;
  index: number;
  playRequest?: number;
}) {
  const [playing, setPlaying] = useState(false);
  const [failed, setFailed] = useState(false);
  const video = useRef<HTMLVideoElement>(null);
  const trailer = details.trailers[index];

  useEffect(() => {
    if (playRequest > 0) setPlaying(true);
  }, [playRequest]);

  useEffect(() => {
    const element = video.current;
    if (!playing || !element) return;
    return () => {
      // Removing the address and loading nothing makes the browser let go of
      // the stream and its buffers right away.
      element.pause();
      element.removeAttribute('src');
      element.load();
    };
  }, [playing]);

  if (!trailer) return null;
  if (playing && !failed) {
    return (
      <video
        ref={video}
        className="media-video"
        src={trailer.stream}
        controls
        autoPlay
        aria-label={trailer.name}
        onError={() => setFailed(true)}
      />
    );
  }
  const still = details.photos.length > 0
    ? onlineArtUrl(game.id, 'photo', Math.min(index, details.photos.length - 1), 640)
    : onlineArtUrl(game.id, 'trailer', index, 640);
  return (
    <button
      type="button"
      className="media-trailer"
      aria-label={`Play trailer: ${trailer.name}`}
      onClick={() => {
        setFailed(false);
        setPlaying(true);
      }}
    >
      <img src={still} alt="" onError={(event) => event.currentTarget.remove()} />
      <span className="media-play">
        <Icon name="play" size={28} />
      </span>
      <span className="media-caption">
        {failed ? 'The trailer couldn’t load. Click to try again.' : trailer.name}
      </span>
    </button>
  );
}
