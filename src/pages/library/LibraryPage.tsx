import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Banner } from '../../components/Banner';
import { Button } from '../../components/Button';
import { Field } from '../../components/Field';
import { IconButton } from '../../components/IconButton';
import { PageHeader } from '../../components/PageHeader';
import { RecentCard, RecentCardPlaceholder } from '../../components/RecentCard';
import { Tabs } from '../../components/Tabs';
import {
  artworkUrl,
  findSteam,
  libraryCount,
  libraryOverview,
  refreshLibrary,
  storeIsGone,
  useBackendEvent,
  type GameRow,
  type Overview,
  type Query,
  type ScanProgress,
  type Sort,
  type Source,
} from '../../lib/backend';
import { count, played, sourceNames } from '../../lib/format';
import { EmptyLibrary } from './EmptyLibrary';
import { GameGrid, GameGridPlaceholder } from './GameGrid';
import { ScanLine } from './ScanLine';
import { SortButton } from './SortButton';
import './LibraryPage.css';

const SORT_KEY = 'library-sort';
const sorts: readonly Sort[] = ['lastPlayed', 'name', 'playtime', 'recentlyAdded'];

/** What to come back to after a game's page. Kept up to date while the library
 * is open. */
export interface LibraryView {
  source: Source | 'all' | 'favorites';
  search: string;
  scroll: number;
  /** The card whose game was opened. */
  opened: { id: number; recent: boolean } | null;
}

interface LibraryPageProps {
  view: LibraryView;
  onAddGame: () => void;
  onOpen: (id: number) => void;
  onPlay: (game: GameRow) => void;
  /** Shows a message from the page, like an error from Find Steam. */
  onMessage: (text: string) => void;
}

export function LibraryPage({ view, onAddGame, onOpen, onPlay, onMessage }: LibraryPageProps) {
  const [overview, setOverview] = useState<Overview>();
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [version, setVersion] = useState(0);
  const [source, setSource] = useState<LibraryView['source']>(view.source);
  const [sort, setSort] = useState<Sort>(() => {
    const saved = localStorage.getItem(SORT_KEY);
    return sorts.find((option) => option === saved) ?? 'lastPlayed';
  });
  const [typed, setTyped] = useState(view.search);
  const [search, setSearch] = useState(view.search);
  const [total, setTotal] = useState(0);
  const page = useRef<HTMLDivElement>(null);

  useEffect(() => {
    view.source = source;
    view.search = search;
  }, [view, source, search]);

  const gridFocus = useRef(view.opened && !view.opened.recent ? view.opened.id : null);
  const open = (id: number, recent: boolean) => {
    view.opened = { id, recent };
    onOpen(id);
  };

  // Back where the user was, once the grid is tall enough again.
  const ready = overview !== undefined && total > 0;
  useLayoutEffect(() => {
    if (!ready) return;
    if (view.opened?.recent) {
      page.current
        ?.querySelector<HTMLElement>(`[data-recent="${view.opened.id}"]`)
        ?.focus({ preventScroll: true });
    }
    view.opened = null;
    if (view.scroll === 0) return;
    const scroller = page.current?.closest('.page');
    // The grid knows its height one frame later, after measuring its width.
    const frame = requestAnimationFrame(() => scroller?.scrollTo(0, view.scroll));
    return () => cancelAnimationFrame(frame);
  }, [ready, view]);

  const reload = useCallback(() => {
    libraryOverview().then((next) => {
      setOverview(next);
      setProgress(next.scanning);
    }, () => undefined);
    setVersion((n) => n + 1);
  }, []);

  useEffect(reload, [reload]);
  useBackendEvent('library-changed', reload);
  useBackendEvent<ScanProgress | null>('scan-progress', setProgress);

  // Waits for a pause in typing before searching.
  useEffect(() => {
    const timer = window.setTimeout(() => setSearch(typed.trim()), 150);
    return () => window.clearTimeout(timer);
  }, [typed]);

  // A filter with no games left goes back to All.
  const counts = overview?.counts ?? [];
  const filterWorks =
    source === 'favorites'
      ? (overview?.favorites ?? 1) > 0
      : overview === undefined || counts.some((c) => c.source === source);
  const activeSource = filterWorks ? source : 'all';

  const query: Query = useMemo(
    () => ({
      source: activeSource === 'all' || activeSource === 'favorites' ? null : activeSource,
      favorites: activeSource === 'favorites',
      search,
      sort,
    }),
    [activeSource, search, sort],
  );

  useEffect(() => {
    libraryCount(query).then(setTotal, () => setTotal(0));
  }, [query, version]);

  const missingStores = useMemo(() => {
    const missing = new Set<Source>();
    for (const status of overview?.sources ?? []) {
      const hasGames = counts.some((c) => c.source === status.source && c.count > 0);
      if (hasGames && storeIsGone(status.source, status.state)) missing.add(status.source);
    }
    return missing;
  }, [overview, counts]);

  const changeSort = (next: Sort) => {
    setSort(next);
    localStorage.setItem(SORT_KEY, next);
  };

  const scan = () => void refreshLibrary();
  const scanning = progress !== null;

  if (!overview) return <PageHeader title="Library" />;

  // The very first scan: nothing to show yet.
  if (overview.total === 0 && scanning) {
    return (
      <div className="library">
        <PageHeader title="Library" note="Finding your games" />
        <section className="library-section" aria-label="Recently played">
          <h2 className="library-heading">Recently played</h2>
          <div className="recent-row">
            {Array.from({ length: 4 }, (_, index) => (
              <RecentCardPlaceholder key={index} />
            ))}
          </div>
        </section>
        <ScanLine progress={progress} />
        <GameGridPlaceholder />
      </div>
    );
  }

  if (overview.total === 0) {
    return (
      <div className="library">
        <PageHeader title="Library" />
        <EmptyLibrary
          sources={overview.sources}
          onAddGame={onAddGame}
          onScan={scan}
          onFindSteam={() => findSteam().catch((reason: unknown) => onMessage(String(reason)))}
        />
      </div>
    );
  }

  const tabs = [
    { value: 'all' as const, label: 'All', count: overview.total },
    ...(overview.favorites > 0
      ? [{ value: 'favorites' as const, label: 'Favorites', count: overview.favorites }]
      : []),
    ...counts.map((c) => ({ value: c.source, label: sourceNames[c.source], count: c.count })),
  ];
  const showRecent = search === '' && activeSource === 'all' && overview.recent.length > 0;

  return (
    <div ref={page} className="library">
      <PageHeader title="Library" note={count(overview.total, 'game', 'games')}>
        <div className="library-search">
          <Field
            label="Search your games"
            hideLabel
            icon="search"
            type="search"
            placeholder="Search your games"
            value={typed}
            onChange={(event) => setTyped(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Escape') setTyped('');
            }}
          />
        </div>
        <SortButton value={sort} onChange={changeSort} />
        <IconButton
          icon="refresh"
          label={scanning ? 'Looking for games…' : 'Look for new games'}
          onClick={scan}
          disabled={scanning}
        />
        <Button icon="plus" onClick={onAddGame}>
          Add game
        </Button>
      </PageHeader>

      {[...missingStores].map((store) => (
        <Banner
          key={store}
          kind="warning"
          action={
            store === 'steam' ? (
              <Button
                onClick={() =>
                  findSteam().catch((reason: unknown) => onMessage(String(reason)))
                }
              >
                Find Steam
              </Button>
            ) : (
              <Button onClick={scan} disabled={scanning}>
                Check again
              </Button>
            )
          }
        >
          {missingMessage(store, counts.find((c) => c.source === store)?.count ?? 0)}
        </Banner>
      ))}

      {showRecent && (
        <section className="library-section" aria-labelledby="recent-heading">
          <h2 id="recent-heading" className="library-heading">
            Recently played
          </h2>
          <div className="recent-row">
            {overview.recent.map((game) => (
              <RecentCard
                key={game.id}
                id={game.id}
                title={game.title}
                meta={game.lastPlayedAt ? played(game.lastPlayedAt) : ''}
                art={game.wide ? artworkUrl(game.id, 'wide', game.wide, 416) : undefined}
                playBlocked={missingStores.has(game.source) ? 'Store not found' : undefined}
                onOpen={() => open(game.id, true)}
                onPlay={() => onPlay(game)}
              />
            ))}
          </div>
        </section>
      )}

      {scanning ? (
        <ScanLine progress={progress} />
      ) : (
        tabs.length > 2 && (
          <Tabs label="Store" options={tabs} value={activeSource} onChange={setSource} />
        )
      )}

      {total === 0 && search !== '' ? (
        <div className="library-no-results">
          <p className="library-heading">No games match “{search}”</p>
          <Button onClick={() => setTyped('')}>Clear search</Button>
        </div>
      ) : (
        <GameGrid
          query={query}
          total={total}
          version={version}
          missingStores={missingStores}
          focus={gridFocus}
          onOpen={(id) => open(id, false)}
          onPlay={onPlay}
        />
      )}
    </div>
  );
}

function missingMessage(store: Source, games: number): string {
  const these = games === 1 ? 'Its game' : `Its ${games} games`;
  const they = games === 1 ? 'it' : 'they';
  switch (store) {
    case 'epic':
      return `Epic Games Launcher was not found. ${these} stay in your library, but ${they} can’t start until it’s back.`;
    default:
      return `${sourceNames[store]} was not found on this PC. ${these} can’t start until it’s back.`;
  }
}
