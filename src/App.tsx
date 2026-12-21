import { useEffect, useRef, useState } from 'react';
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
import { LibraryPage } from './pages/library/LibraryPage';
import { OverlayPage } from './pages/OverlayPage';
import { SettingsPage } from './pages/SettingsPage';
import { WrappedPage } from './pages/WrappedPage';
import { Sidebar, type Page } from './shell/Sidebar';
import { WindowControls } from './shell/WindowControls';
import './App.css';

interface Message {
  icon: IconName;
  tone?: 'plain' | 'good' | 'warning';
  text: string;
  actions?: { label: string; run: () => void }[];
}

export function App() {
  const [page, setPage] = useState<Page>('library');
  const [databaseError, setDatabaseError] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [message, setMessage] = useState<Message>();
  const starting = useRef<GameRow>(null);
  const main = useRef<HTMLElement>(null);

  useEffect(() => {
    loadStartup().then(
      (startup) => setDatabaseError(startup.databaseError),
      (reason: unknown) => setDatabaseError(String(reason)),
    );
  }, []);

  const navigate = (target: Page) => {
    setPage(target);
    main.current?.scrollTo(0, 0);
  };

  const dismiss = () => setMessage(undefined);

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
    <div className="app">
      <Sidebar page={page} onNavigate={navigate} />
      <div className="app-main">
        <main ref={main} className="page" aria-labelledby="page-title">
          {databaseError && (
            <div className="page-banner">
              <Banner kind="warning">
                Atelier can’t open its database, so changes won’t be saved. Reason: {databaseError}
              </Banner>
            </div>
          )}
          {page === 'library' && (
            <LibraryPage
              onAddGame={() => setAdding(true)}
              onPlay={start}
              onMessage={(text) =>
                setMessage({ icon: 'triangle-alert', tone: 'warning', text, actions: [{ label: 'OK', run: dismiss }] })
              }
            />
          )}
          {page === 'overlay' && <OverlayPage />}
          {page === 'wrapped' && <WrappedPage />}
          {page === 'settings' && <SettingsPage />}
        </main>
        {/* After the page, so Tab reaches the content first. */}
        <div className="titlebar">
          <div className="titlebar-drag" data-tauri-drag-region />
          <WindowControls />
        </div>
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
  );
}
