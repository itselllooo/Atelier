import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { Banner } from '../components/Banner';
import { Button } from '../components/Button';
import { Field } from '../components/Field';
import { ListGroup, ListRow } from '../components/ListRow';
import { PageHeader } from '../components/PageHeader';
import { Select } from '../components/Select';
import { Toggle } from '../components/Toggle';
import {
  addLibraryFolder,
  clearArtwork,
  findSteam,
  loadStartup,
  removeLibraryFolder,
  saveFlag,
  saveSteamGridDbKey,
  saveTheme,
  setHidden,
  setStartWithWindows,
  settingsOverview,
  useBackendEvent,
  type Flag,
  type SettingsOverview,
} from '../lib/backend';
import { ago, bytes, count, sourceNames } from '../lib/format';
import { applyAnimations } from '../lib/motion';
import { applyTheme, currentTheme, type Theme } from '../lib/theme';
import './SettingsPage.css';

const themes = [
  { value: 'dark', label: 'Dark' },
  { value: 'light', label: 'Light' },
  { value: 'system', label: 'Same as Windows' },
] as const satisfies readonly { value: Theme; label: string }[];

interface SettingsPageProps {
  onAddGame: () => void;
  onShowMemory: (on: boolean) => void;
  onSetup: () => void;
}

export function SettingsPage({ onAddGame, onShowMemory, onSetup }: SettingsPageProps) {
  const [theme, setTheme] = useState(currentTheme);
  const [flags, setFlags] = useState<Record<Flag, boolean>>();
  const [overview, setOverview] = useState<SettingsOverview>();
  const [error, setError] = useState<string>();

  const load = useCallback(() => {
    settingsOverview().then(setOverview, () => undefined);
  }, []);
  useEffect(load, [load]);
  useBackendEvent('library-changed', load);

  useEffect(() => {
    loadStartup().then(
      ({ databaseError: _, ...saved }) => setFlags({ ...saved, setupDone: true }),
      () =>
        setFlags({
          scanOnStart: true,
          closeOnPlay: true,
          downloads: true,
          countPlaytime: true,
          animations: true,
          showMemory: true,
          setupDone: true,
        }),
    );
  }, []);

  const saved = (promise: Promise<unknown>) =>
    promise.then(
      () => {
        setError(undefined);
        load();
      },
      (reason: unknown) => setError(String(reason)),
    );

  const pickTheme = (picked: Theme) => {
    setTheme(picked);
    applyTheme(picked);
    saved(saveTheme(picked));
  };

  const toggle = (flag: Flag, label: string) =>
    flags && (
      <Toggle
        label={label}
        checked={flags[flag]}
        onChange={(on) => {
          setFlags({ ...flags, [flag]: on });
          if (flag === 'animations') applyAnimations(on);
          if (flag === 'showMemory') onShowMemory(on);
          saved(saveFlag(flag, on));
        }}
      />
    );

  return (
    <>
      <PageHeader title="Settings" />
      {error && (
        <div className="settings-error">
          <Banner kind="warning" action={<Button onClick={() => setError(undefined)}>OK</Button>}>
            {error}
          </Banner>
        </div>
      )}
      <div className="settings">
        <div className="settings-column">
          {overview && (
            <Section title="Stores">
              {overview.stores.map(({ source, games, state }) => {
                const missing = state === 'notInstalled' || state === 'launcherMissing';
                const updated = overview.scannedAt ? `, updated ${ago(overview.scannedAt)}` : '';
                return (
                  <ListRow
                    key={source}
                    title={sourceNames[source]}
                    description={
                      missing && source !== 'custom'
                        ? 'Not found on this PC'
                        : count(games, 'game', 'games') + (source === 'custom' ? '' : updated)
                    }
                    trailing={
                      source === 'steam' ? (
                        <Button onClick={() => saved(findSteam())}>
                          {missing ? 'Find' : 'Change folder'}
                        </Button>
                      ) : source === 'custom' ? (
                        <Button onClick={onAddGame}>Add game</Button>
                      ) : undefined
                    }
                  />
                );
              })}
            </Section>
          )}
          {overview && (
            <Section
              title="Library folders"
              action={
                <Button kind="ghost" icon="plus" onClick={() => saved(addLibraryFolder())}>
                  Add folder
                </Button>
              }
            >
              {overview.folders.length === 0 && (
                <ListRow
                  title="No folders yet"
                  description="Add a folder with games, and “Add game” lists what’s in it"
                />
              )}
              {overview.folders.map((folder) => (
                <ListRow
                  key={folder.path}
                  title={folder.path}
                  description={
                    folder.missing
                      ? 'Not found. Is its drive connected?'
                      : [
                          `${count(folder.games, 'game', 'games')} in your library`,
                          folder.freeBytes !== null && `${bytes(folder.freeBytes)} free`,
                        ]
                          .filter(Boolean)
                          .join(', ')
                  }
                  trailing={
                    <Button
                      aria-label={`Remove ${folder.path}`}
                      onClick={() => saved(removeLibraryFolder(folder.path))}
                    >
                      Remove
                    </Button>
                  }
                />
              ))}
            </Section>
          )}
          <Section title="Appearance">
            <ListRow
              title="Theme"
              description="Dark, light, or the same as Windows"
              trailing={
                <Select label="Theme" options={themes} value={theme} onChange={pickTheme} />
              }
            />
            {flags && (
              <ListRow
                title="Animations"
                description="Small movements, and a short intro when you first open Atelier"
                trailing={toggle('animations', 'Animations')}
              />
            )}
            {flags && (
              <ListRow
                title="Memory in the sidebar"
                description="How much Atelier itself is using right now"
                trailing={toggle('showMemory', 'Memory in the sidebar')}
              />
            )}
            <ListRow
              title="Setup"
              description="Go through the welcome pages again"
              trailing={<Button onClick={onSetup}>Open</Button>}
            />
          </Section>
        </div>
        <div className="settings-column">
          {flags && (
            <Section title="Startup">
              <ListRow
                title="Look for new games on start"
                description="Otherwise press Refresh in the library to look"
                trailing={toggle('scanOnStart', 'Look for new games on start')}
              />
              <ListRow
                title="Close Atelier when a game starts"
                description="Off: minimizes the window instead"
                trailing={toggle('closeOnPlay', 'Close Atelier when a game starts')}
              />
              {overview && flags.countPlaytime && (
                <ListRow
                  title="Start with Windows"
                  description="Counts games you open without Atelier. No window opens"
                  trailing={
                    <Toggle
                      label="Start with Windows"
                      checked={overview.startWithWindows}
                      onChange={(on) => saved(setStartWithWindows(on))}
                    />
                  }
                />
              )}
            </Section>
          )}
          {flags && overview && (
            <Section title="Privacy and downloads">
              <ListRow
                title="Count playtime"
                description={
                  flags.countPlaytime && !overview.helperRunning
                    ? 'Not counting now: Atelier’s helper isn’t running. Try off and on again'
                    : 'Saved only on this PC'
                }
                trailing={toggle('countPlaytime', 'Count playtime')}
              />
              <ListRow
                title="Download artwork and reviews"
                description="Turn this off to keep Atelier fully offline"
                trailing={toggle('downloads', 'Download artwork and reviews')}
              />
              <ListRow
                title="Saved artwork"
                description={`${bytes(overview.artworkBytes)} on this PC`}
                trailing={
                  <Button
                    disabled={overview.artworkBytes === 0}
                    onClick={() => saved(clearArtwork())}
                  >
                    Clear
                  </Button>
                }
              />
              <KeyRow hasKey={overview.hasSteamgriddbKey} onSaved={load} />
            </Section>
          )}
          {overview && overview.hidden.length > 0 && (
            <Section title="Hidden games">
              {overview.hidden.map((game) => (
                <ListRow
                  key={game.id}
                  title={game.title}
                  description={
                    game.notAGame
                      ? `Hidden by Atelier: ${sourceNames[game.source]} lists it as software`
                      : 'Hidden by you'
                  }
                  trailing={
                    <Button
                      aria-label={`Show ${game.title}`}
                      onClick={() => saved(setHidden(game.id, false))}
                    >
                      Show
                    </Button>
                  }
                />
              ))}
            </Section>
          )}
        </div>
      </div>
    </>
  );
}

function Section({
  title,
  action,
  children,
}: {
  title: string;
  action?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="settings-section" aria-label={title}>
      <div className="settings-section-header">
        <h2 className="settings-heading">{title}</h2>
        {action}
      </div>
      <ListGroup>{children}</ListGroup>
    </section>
  );
}

/** The optional key for more covers. A saved key is never shown again. */
function KeyRow({ hasKey, onSaved }: { hasKey: boolean; onSaved: () => void }) {
  const [editing, setEditing] = useState(false);
  const [key, setKey] = useState('');
  const [problem, setProblem] = useState<string>();
  const [checking, setChecking] = useState(false);

  const save = (value: string) => {
    setChecking(true);
    saveSteamGridDbKey(value)
      .then(
        () => {
          setEditing(false);
          setKey('');
          setProblem(undefined);
          onSaved();
        },
        (reason: unknown) => setProblem(String(reason)),
      )
      .finally(() => setChecking(false));
  };

  if (!editing) {
    return (
      <ListRow
        title="SteamGridDB key"
        description={
          hasKey
            ? 'Saved, encrypted on this PC'
            : 'Optional. Finds covers for games without one, with your own free key'
        }
        trailing={
          hasKey ? (
            <Button onClick={() => save('')} disabled={checking}>
              Remove
            </Button>
          ) : (
            <Button onClick={() => setEditing(true)}>Add key</Button>
          )
        }
      />
    );
  }
  return (
    <form
      className="settings-key"
      onSubmit={(event) => {
        event.preventDefault();
        if (key.trim()) save(key);
      }}
    >
      <Field
        label="SteamGridDB key"
        type="password"
        autoComplete="off"
        placeholder="From steamgriddb.com, Preferences, API"
        value={key}
        onChange={(event) => setKey(event.target.value)}
        error={problem}
      />
      <div className="settings-key-actions">
        <Button
          onClick={() => {
            setEditing(false);
            setProblem(undefined);
          }}
        >
          Cancel
        </Button>
        <Button kind="primary" type="submit" disabled={checking || !key.trim()}>
          {checking ? 'Checking…' : 'Save'}
        </Button>
      </div>
    </form>
  );
}
