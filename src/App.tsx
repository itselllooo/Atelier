import { useCallback, useEffect, useRef, useState } from 'react';
import { AddGameDialog } from './add-game/AddGameDialog';
import { Banner } from './components/Banner';
import { Button } from './components/Button';
import { Toast } from './components/Toast';
import type { IconName } from './icons/Icon';
import {
  loadStartup,
  play,
  removeGame,
  stopWaiting,
  useBackendEvent,
  type GameRow,
  type LaunchStatus,
} from './lib/backend';
import { AnalyticsPage } from './pages/AnalyticsPage';
import { GamePage } from './pages/game/GamePage';
import { LibraryPage, type LibraryView } from './pages/library/LibraryPage';
import { SettingsPage } from './pages/SettingsPage';
import { introWanted, setupWanted } from './lib/motion';
import { Setup } from './setup/Setup';
import { Intro } from './shell/Intro';
import { Sidebar, type Page } from './shell/Sidebar';
import { WindowControls } from './shell/WindowControls';
import './App.css';

interface Message {
  icon: IconName;
  tone?: 'plain' | 'good' | 'warning';
  text: string;
  actions?: { label: string; run: () => void }[];
}

const libraryTop = (): LibraryView => ({ source: 'all', search: '', scroll: 0, opened: null });

export function App() {
  const [page, setPage] = useState<Page>('library');
  const [intro, setIntro] = useState(introWanted);
  const [setup, setSetup] = useState(setupWanted);
  const [showMemory, setShowMemory] = useState(false);
  const endIntro = useCallback(() => setIntro(false), []);
  // The game whose page is open, on top of the library.
  const [openGame, setOpenGame] = useState<number>();
  const [pinned, setPinned] = useState(false);
  // Where the user was in the library, for coming back from a game.
  const view = useRef<LibraryView>(libraryTop());
  const [databaseError, setDatabaseError] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [message, setMessage] = useState<Message>();
  const starting = useRef<GameRow>(null);
  const main = useRef<HTMLElement>(null);

  useEffect(() => {
    loadStartup().then(
      (startup) => {
        setDatabaseError(startup.databaseError);
        setShowMemory(startup.showMemory);
      },
      (reason: unknown) => setDatabaseError(String(reason)),
    );
  }, []);

  const navigate = (target: Page) => {
    // Library in the sidebar starts at the top; the back button doesn't.
    if (target === 'library') view.current = libraryTop();
    setOpenGame(undefined);
    setPage(target);
    main.current?.scrollTo(0, 0);
  };

  const openPageOf = (id: number) => {
    if (page === 'library') view.current.scroll = main.current?.scrollTop ?? 0;
    setPage('library');
    setOpenGame(id);
    main.current?.scrollTo(0, 0);
    // The card that had the focus is gone. Screen readers now say the title.
    main.current?.focus();
  };
  const closeGame = useCallback(() => setOpenGame(undefined), []);
  const inGame = page === 'library' && openGame !== undefined;
  const warn = (text: string) =>
    setMessage({
      icon: 'triangle-alert',
      tone: 'warning',
      text,
      actions: [{ label: 'OK', run: () => setMessage(undefined) }],
    });

  // Alt + Left, like in a browser.
  useEffect(() => {
    if (!inGame) return;
    const back = (event: KeyboardEvent) => {
      if (event.altKey && event.key === 'ArrowLeft') {
        event.preventDefault();
        closeGame();
      }
    };
    window.addEventListener('keydown', back);
    return () => window.removeEventListener('keydown', back);
  }, [inGame, closeGame]);

  const dismiss = () => setMessage(undefined);

  // Good news goes away by itself. Problems wait for the user.
  useEffect(() => {
    if (message?.tone !== 'good') return;
    const timer = window.setTimeout(() => setMessage(undefined), 10_000);
    return () => window.clearTimeout(timer);
  }, [message]);

  const start = (game: GameRow) => {
    starting.current = game;
    setMessage({
      icon: 'play',
      text: `Starting ${game.title}…`,
      actions: [
        {
          label: 'Stop waiting',
          run: () => {
            starting.current = null;
            void stopWaiting();
            dismiss();
          },
        },
      ],
    });
    play(game.id).catch((reason: unknown) => {
      starting.current = null;
      setMessage({ icon: 'triangle-alert', tone: 'warning', text: String(reason), actions: [{ label: 'OK', run: dismiss }] });
    });
  };

  useBackendEvent<LaunchStatus>('launch-status', ({ id, status }) => {
    const game = starting.current;
    if (!game || game.id !== id) return;
    starting.current = null;
    if (status === 'started') {
      // The window usually closes now. When it only minimizes, this is what
      // the user sees on return.
      setMessage({ icon: 'circle-check', tone: 'good', text: `${game.title} is running`, actions: [{ label: 'OK', run: dismiss }] });
    } else {
      setMessage({
        icon: 'triangle-alert',
        tone: 'warning',
        text: `${game.title} didn’t start. If its store is updating it, try again when that’s done.`,
        actions: [
          { label: 'Try again', run: () => start(game) },
          { label: 'Close', run: dismiss },
        ],
      });
    }
  });

  const added = (id: number, title: string) => {
    setAdding(false);
    navigate('library');
    const game: GameRow = {
      id,
      title,
      source: 'custom',
      lastPlayedAt: null,
      playtimeMinutes: null,
      cover: null,
      wide: null,
      favorite: false,
    };
    setMessage({
      icon: 'circle-check',
      tone: 'good',
      text: `${title} is in your library`,
      actions: [
        { label: 'Play', run: () => start(game) },
        {
          label: 'Undo',
          run: () => {
            dismiss();
            removeGame(id).catch((reason: unknown) =>
              setMessage({ icon: 'triangle-alert', tone: 'warning', text: String(reason) }),
            );
          },
        },
      ],
    });
  };

  return (
    <>
      {/* Nothing behind the setup pages can be reached. */}
      <div className="app" inert={setup}>
        <Sidebar page={page} onNavigate={navigate} showMemory={showMemory} />
        <div className="app-main">
          <main
            ref={main}
            tabIndex={-1}
            className={inGame ? 'page page-game' : 'page'}
            aria-labelledby="page-title"
          >
            {databaseError && (
              <div className="page-banner">
                <Banner kind="warning">
                  Atelier can’t open its database, so changes won’t be saved. Reason: {databaseError}
                </Banner>
              </div>
            )}
            {/* A new key each time, so every page slides in. */}
            <div key={inGame ? openGame : page} className="page-in">
              {inGame && (
                <GamePage
                  id={openGame}
                  onBack={closeGame}
                  onPlay={start}
                  onSettings={() => navigate('settings')}
                  onMessage={warn}
                  onPinned={setPinned}
                />
              )}
              {page === 'library' && !inGame && (
                <LibraryPage
                  view={view.current}
                  onAddGame={() => setAdding(true)}
                  onOpen={openPageOf}
                  onPlay={start}
                  onMessage={warn}
                />
              )}
              {page === 'analytics' && <AnalyticsPage onOpen={openPageOf} />}
              {page === 'settings' && (
                <SettingsPage
                  onAddGame={() => setAdding(true)}
                  onShowMemory={setShowMemory}
                  onSetup={() => setSetup(true)}
                />
              )}
            </div>
          </main>
          {/* After the page, so Tab reaches the content first. */}
          {inGame ? (
            // The page's own top moves the window here.
            <div className={pinned ? 'titlebar titlebar-game titlebar-pinned' : 'titlebar titlebar-game'}>
              <WindowControls surface={pinned ? 'app' : 'art'} />
            </div>
          ) : (
            <div className="titlebar">
              <div className="titlebar-drag" data-tauri-drag-region />
              <WindowControls />
            </div>
          )}
        </div>
        {adding && <AddGameDialog onClose={() => setAdding(false)} onAdded={added} />}
        {message && (
          <Toast
            icon={message.icon}
            tone={message.tone}
            actions={message.actions?.map((action) => (
              <Button key={action.label} kind="ghost" onClick={action.run}>
                {action.label}
              </Button>
            ))}
          >
            {message.text}
          </Toast>
        )}
      </div>
      {setup && (
        <Setup
          onDone={() => {
            setSetup(false);
            navigate('library');
          }}
        />
      )}
      {intro && <Intro onDone={endIntro} />}
    </>
  );
}
