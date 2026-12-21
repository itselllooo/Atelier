// The grid of all games. Only the rows on screen (plus one above and below)
// exist in the page, and only the games around them are loaded from the
// database, a page of 48 at a time.
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { GameCard, GameCardPlaceholder } from '../../components/GameCard';
import { artworkUrl, libraryPage, type GameRow, type Query, type Source } from '../../lib/backend';
import { cardMeta } from '../../lib/format';

const GAP = 32;
/** Space under the cover: 12 gap, 20 title, 4 gap, 18 meta. */
const TEXT = 54;
const PAGE = 48;
/** Pages kept around the ones on screen. */
const KEEP = 2;

/** 6 columns at 1280 and 8 at 1920, as designed, and more on wider screens. */
export function columnsFor(width: number): number {
  if (width < 1000) return 5;
  if (width < 1400) return 6;
  if (width < 1700) return 7;
  return Math.max(8, Math.round((width + GAP) / 232));
}

interface GameGridProps {
  query: Query;
  total: number;
  /** Changes when the library changes, so loaded pages are dropped. */
  version: number;
  missingStores: ReadonlySet<Source>;
  onPlay: (game: GameRow) => void;
}

export function GameGrid({ query, total, version, missingStores, onPlay }: GameGridProps) {
  const grid = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  const [view, setView] = useState({ top: 0, height: 0 });
  const pages = useRef(new Map<number, GameRow[]>());
  const loading = useRef(new Set<number>());
  const generation = useRef(0);
  const [, setLoaded] = useState(0);

  useLayoutEffect(() => {
    const element = grid.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setWidth(entry.contentRect.width);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  // The page scrolls as a whole; follow it to know which rows are visible.
  useEffect(() => {
    const element = grid.current;
    const scroller = element?.closest('.page');
    if (!element || !scroller) return;
    let frame = 0;
    const measure = () => {
      frame = 0;
      const top = scroller.getBoundingClientRect().top - element.getBoundingClientRect().top;
      setView({ top, height: scroller.clientHeight });
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(measure);
    };
    measure();
    scroller.addEventListener('scroll', schedule, { passive: true });
    window.addEventListener('resize', schedule);
    return () => {
      cancelAnimationFrame(frame);
      scroller.removeEventListener('scroll', schedule);
      window.removeEventListener('resize', schedule);
    };
  }, []);

  // A new search, filter, sort or scan result drops what was loaded, and
  // answers still on their way for the old one are ignored.
  const queryKey = `${query.source ?? ''}|${query.sort}|${query.search}|${version}`;
  const loadedFor = useRef('');
  if (loadedFor.current !== queryKey) {
    loadedFor.current = queryKey;
    generation.current += 1;
    pages.current.clear();
    loading.current.clear();
  }

  const columns = columnsFor(width);
  const cardWidth = width > 0 ? (width - GAP * (columns - 1)) / columns : 0;
  const rowPitch = cardWidth * 1.5 + TEXT + GAP;
  const rows = Math.ceil(total / columns);
  const height = rows > 0 ? rows * rowPitch - GAP : 0;

  const firstRow = rowPitch > 0 ? Math.max(0, Math.floor(view.top / rowPitch) - 1) : 0;
  const lastRow =
    rowPitch > 0 ? Math.min(rows - 1, Math.floor((view.top + view.height) / rowPitch) + 1) : -1;
  const first = firstRow * columns;
  const last = Math.min(total - 1, (lastRow + 1) * columns - 1);

  useEffect(() => {
    if (last < first) return;
    const firstPage = Math.floor(first / PAGE);
    const lastPage = Math.floor(last / PAGE);
    // Forget pages far from the screen.
    for (const page of pages.current.keys()) {
      if (page < firstPage - KEEP || page > lastPage + KEEP) pages.current.delete(page);
    }
    const current = generation.current;
    for (let page = firstPage; page <= lastPage; page++) {
      if (pages.current.has(page) || loading.current.has(page)) continue;
      loading.current.add(page);
      libraryPage(query, page * PAGE, PAGE).then(
        (games) => {
          if (generation.current !== current) return;
          loading.current.delete(page);
          pages.current.set(page, games);
          setLoaded((n) => n + 1);
        },
        () => {
          if (generation.current === current) loading.current.delete(page);
        },
      );
    }
    // `query` and `version` are part of `queryKey`.
  }, [first, last, queryKey]);

  const cells = [];
  for (let index = first; index <= last && cardWidth > 0; index++) {
    const row = Math.floor(index / columns);
    const column = index % columns;
    const game = pages.current.get(Math.floor(index / PAGE))?.[index % PAGE];
    cells.push(
      <div
        key={game ? game.id : `slot-${index}`}
        className="game-grid-cell"
        role="listitem"
        aria-posinset={index + 1}
        aria-setsize={total}
        style={{
          width: cardWidth,
          transform: `translate(${column * (cardWidth + GAP)}px, ${row * rowPitch}px)`,
        }}
      >
        {game ? (
          <GameCard
            title={game.title}
            store={game.source}
            meta={cardMeta(game)}
            cover={game.cover ? artworkUrl(game.id, 'cover', game.cover, cardWidth) : undefined}
            storeMissing={missingStores.has(game.source)}
            onPlay={() => onPlay(game)}
          />
        ) : (
          <GameCardPlaceholder />
        )}
      </div>,
    );
  }

  return (
    <div ref={grid} className="game-grid" role="list" aria-label="Games" style={{ height }}>
      {cells}
    </div>
  );
}

/** Two rows of placeholders while the first scan runs. */
export function GameGridPlaceholder() {
  const grid = useRef<HTMLDivElement>(null);
  const [columns, setColumns] = useState(6);
  useLayoutEffect(() => {
    const element = grid.current;
    if (element) setColumns(columnsFor(element.clientWidth));
  }, []);
  return (
    <div
      ref={grid}
      className="game-grid-placeholder"
      style={{ gridTemplateColumns: `repeat(${columns}, 1fr)` }}
      aria-hidden="true"
    >
      {Array.from({ length: columns * 2 }, (_, index) => (
        <GameCardPlaceholder key={index} />
      ))}
    </div>
  );
}
