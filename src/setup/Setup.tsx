import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { Button } from '../components/Button';
import { CoverFallback } from '../components/CoverFallback';
import { ListGroup, ListRow } from '../components/ListRow';
import { Toggle } from '../components/Toggle';
import { Icon } from '../icons/Icon';
import { Logo } from '../icons/Logo';
import {
  artworkUrl,
  libraryOverview,
  libraryPage,
  loadStartup,
  saveFlag,
  saveTheme,
  setStartWithWindows,
  settingsOverview,
  useBackendEvent,
  type Flag,
  type GameRow,
  type Overview,
  type ScanProgress,
  type Source,
} from '../lib/backend';
import { count, sourceNames } from '../lib/format';
import { applyAnimations } from '../lib/motion';
import { applyTheme, currentTheme, type Theme } from '../lib/theme';
import { WindowControls } from '../shell/WindowControls';
import './Setup.css';

const STEPS = 5;
/** As long as the last fade in Setup.css. */
const LEAVE_MS = 250;
const STORES: Source[] = ['steam', 'epic', 'gog'];

/** The first steps, as in the design's "09 Setup": words and buttons on the
 * left, one choice on the right, and a dot that slides down the line. */
export function Setup({ onDone }: { onDone: () => void }) {
  const [step, setStep] = useState(0);
  const [leaving, setLeaving] = useState(false);
  const library = useLibrary();
  const { looking, total, covers } = library;

  const finish = () => {
    if (leaving) return;
    setLeaving(true);
    // Downloads only begin now, so "no" on the fourth page means none at all.
    saveFlag('setupDone', true).catch(() => undefined);
    window.setTimeout(onDone, document.documentElement.dataset.motion === 'off' ? 0 : LEAVE_MS);
  };

  const forward = () => (step === STEPS - 1 ? finish() : setStep(step + 1));

  // Enter moves on without having to reach the button first.
  useEffect(() => {
    const enter = (event: KeyboardEvent) => {
      if (event.key === 'Enter' && document.activeElement === document.body) forward();
    };
    window.addEventListener('keydown', enter);
    return () => window.removeEventListener('keydown', enter);
  });

  const pages: { title: string; text: string; next?: string; back?: string; panel: ReactNode }[] = [
    {
      title: 'Welcome to Atelier',
      text: 'All your games in one simple place. A minute of setup, and you’re in.',
      next: 'Get started',
      back: 'Skip setup',
      panel: (
        <div className="setup-logo">
          <Logo size={480} />
        </div>
      ),
    },
    {
      title: 'Pick your look',
      text: 'Dark, light, or whatever Windows is using.',
      panel: <Look />,
    },
    {
      title: looking
        ? 'Looking for your games'
        : total > 0
          ? `We found ${count(total, 'game', 'games')}`
          : 'No games yet',
      text: looking
        ? 'This only takes a moment.'
        : total > 0
          ? 'Atelier looks in Steam, Epic Games and GOG. New games show up by themselves.'
          : 'Install one from a store and it shows up here, or add any game yourself.',
      panel: <Games library={library} />,
    },
    {
      title: 'You’re in charge',
      text: 'Your hours stay on this PC. You can change all of this later in Settings.',
      panel: <Choices />,
    },
    {
      title: 'You’re all set',
      text:
        total > 0
          ? `${count(total, 'game is', 'games are')} ready. Have fun.`
          : 'Your library is ready for its first game.',
      next: 'Open library',
      panel:
        covers.length > 0 ? (
          <Covers games={covers} wall />
        ) : (
          <div className="setup-logo">
            <Logo size={320} />
          </div>
        ),
    },
  ];
  const page = pages[step] ?? pages[0]!;

  return (
    <div className={leaving ? 'setup setup-leaving' : 'setup'}>
      <div className="setup-line" aria-hidden="true">
        {pages.map((_, index) => (
          <span key={index} className="setup-stop" style={{ '--at': index } as React.CSSProperties} />
        ))}
        <span className="setup-dot" style={{ '--at': step } as React.CSSProperties}>
          <span className="setup-count">
            {step + 1} of {STEPS}
          </span>
        </span>
      </div>

      <main className="setup-words" aria-labelledby="setup-title">
        <div key={step} className="setup-rise" aria-live="polite">
          <p className="visually-hidden">
            Step {step + 1} of {STEPS}
          </p>
          <h1 id="setup-title" className="setup-title">
            {page.title}
          </h1>
          <p className="setup-text">{page.text}</p>
        </div>
        {/* Always the same buttons, so the focus stays on Continue. */}
        <div className="setup-buttons">
          <Button
            kind="primary"
            size="large"
            onClick={forward}
          >
            {page.next ?? 'Continue'}
          </Button>
          <Button
            kind="ghost"
            size="large"
            onClick={() => (step === 0 ? finish() : setStep(step - 1))}
          >
            {page.back ?? 'Back'}
          </Button>
        </div>
      </main>

      <div key={`panel-${step}`} className={step === STEPS - 1 ? 'setup-panel setup-panel-full' : 'setup-panel'}>
        {page.panel}
      </div>

      {/* Last, so Tab reaches the choices first. */}
      <div className="setup-titlebar">
        <div className="titlebar-drag" data-tauri-drag-region />
        <WindowControls />
      </div>
    </div>
  );
}

const themes: { value: Theme; label: string }[] = [
  { value: 'dark', label: 'Dark' },
  { value: 'light', label: 'Light' },
  { value: 'system', label: 'Same as Windows' },
];

function Look() {
  const [theme, setTheme] = useState(currentTheme);
  const [animations, setAnimations] = useState(
    () => document.documentElement.dataset.motion !== 'off',
  );
  return (
    <>
      <div className="setup-themes" role="group" aria-label="Theme">
        {themes.map(({ value, label }) => (
          <button
            key={value}
            type="button"
            className="setup-theme"
            aria-pressed={theme === value}
            onClick={() => {
              setTheme(value);
              applyTheme(value);
              saveTheme(value).catch(() => undefined);
            }}
          >
            <span className={`theme-preview theme-preview-${value}`} aria-hidden="true">
              {Array.from({ length: 8 }, (_, index) => (
                <span key={index} />
              ))}
            </span>
            <span className="setup-theme-name">
              {theme === value && <Icon name="check" size={20} />}
              {label}
            </span>
          </button>
        ))}
      </div>
      <ListGroup>
        <ListRow
          title="Animations"
          description="Small movements when pages open"
          trailing={
            <Toggle
              label="Animations"
              checked={animations}
              onChange={(on) => {
                setAnimations(on);
                applyAnimations(on);
                saveFlag('animations', on).catch(() => undefined);
              }}
            />
          }
        />
      </ListGroup>
    </>
  );
}

interface Library {
  overview?: Overview;
  progress: ScanProgress | null;
  looking: boolean;
  total: number;
  covers: GameRow[];
}

/** What the first scan has found so far. */
function useLibrary(): Library {
  const [overview, setOverview] = useState<Overview>();
  const [progress, setProgress] = useState<ScanProgress | null>(null);
  const [covers, setCovers] = useState<GameRow[]>([]);

  const load = useCallback(() => {
    libraryOverview().then(
      (now) => {
        setOverview(now);
        setProgress(now.scanning);
      },
      () => undefined,
    );
    libraryPage({ source: null, favorites: false, search: '', sort: 'lastPlayed' }, 0, 9).then(
      setCovers,
      () => undefined,
    );
  }, []);
  useEffect(load, [load]);
  useBackendEvent('library-changed', load);
  useBackendEvent<ScanProgress | null>('scan-progress', (now) => {
    setProgress(now);
    // Shows each store's games as soon as that store is done.
    load();
  });

  return {
    overview,
    progress,
    looking: overview === undefined || progress !== null,
    total: overview?.total ?? 0,
    covers,
  };
}

function Games({ library }: { library: Library }) {
  const { overview, progress, covers } = library;
  const at = progress ? progress.done : STORES.length;
  return (
    <>
      <ListGroup>
        {STORES.map((store, index) => {
          const games = overview?.counts.find((entry) => entry.source === store)?.count ?? 0;
          const state = overview?.sources.find((entry) => entry.source === store)?.state;
          const done = overview !== undefined && index < at;
          const missing = done && games === 0 && state !== 'found';
          return (
            <ListRow
              key={store}
              title={sourceNames[store]}
              description={
                !done
                  ? index === at
                    ? 'Looking…'
                    : 'Next'
                  : missing
                    ? 'Not found on this PC'
                    : count(games, 'game', 'games')
              }
              trailing={
                done && !missing ? (
                  <span className="setup-found">
                    <Icon name="check" size={20} />
                  </span>
                ) : undefined
              }
            />
          );
        })}
      </ListGroup>
      {covers.length > 0 && <Covers games={covers.slice(0, 5)} />}
    </>
  );
}

function Covers({ games, wall = false }: { games: GameRow[]; wall?: boolean }) {
  return (
    <div className={wall ? 'setup-covers setup-wall' : 'setup-covers'} aria-hidden="true">
      {games.map((game) => (
        <Cover key={game.id} game={game} width={wall ? 240 : 146} />
      ))}
    </div>
  );
}

function Cover({ game, width }: { game: GameRow; width: number }) {
  const [failed, setFailed] = useState(false);
  return (
    <span className="setup-cover">
      {game.cover && !failed ? (
        <img
          src={artworkUrl(game.id, 'cover', game.cover, width)}
          alt=""
          onError={() => setFailed(true)}
        />
      ) : (
        <CoverFallback title={game.title} />
      )}
    </span>
  );
}

const choices: { flag: Flag; title: string; text: string }[] = [
  { flag: 'countPlaytime', title: 'Count playtime', text: 'Saved only on this PC' },
  {
    flag: 'downloads',
    title: 'Download artwork and reviews',
    text: 'Trailers, photos and covers from the stores',
  },
  {
    flag: 'closeOnPlay',
    title: 'Close Atelier when a game starts',
    text: 'Off: minimizes the window instead',
  },
];

function Choices() {
  const [flags, setFlags] = useState<Record<Flag, boolean>>();
  const [withWindows, setWithWindows] = useState(false);
  const [error, setError] = useState<string>();

  useEffect(() => {
    loadStartup().then(
      ({ databaseError: _, ...saved }) => setFlags({ ...saved, setupDone: false }),
      (reason: unknown) => setError(String(reason)),
    );
    settingsOverview().then(
      (overview) => setWithWindows(overview.startWithWindows),
      () => undefined,
    );
  }, []);
  if (!flags) return error ? <p className="setup-error">{error}</p> : null;

  return (
    <>
      <ListGroup>
        {choices.map(({ flag, title, text }) => (
          <ListRow
            key={flag}
            title={title}
            description={text}
            trailing={
              <Toggle
                label={title}
                checked={flags[flag]}
                onChange={(on) => {
                  setFlags({ ...flags, [flag]: on });
                  saveFlag(flag, on).catch((reason: unknown) => setError(String(reason)));
                }}
              />
            }
          />
        ))}
        <ListRow
          title="Start with Windows"
          description="Counts games you open without Atelier. No window opens"
          trailing={
            <Toggle
              label="Start with Windows"
              checked={withWindows && flags.countPlaytime}
              disabled={!flags.countPlaytime}
              onChange={(on) => {
                setStartWithWindows(on).then(
                  () => {
                    setWithWindows(on);
                    setError(undefined);
                  },
                  (reason: unknown) => setError(String(reason)),
                );
              }}
            />
          }
        />
      </ListGroup>
      {error && (
        <p className="setup-error" role="status">
          {error}
        </p>
      )}
    </>
  );
}
