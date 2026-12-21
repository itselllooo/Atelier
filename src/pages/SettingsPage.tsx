import { useEffect, useState } from 'react';
import { Banner } from '../components/Banner';
import { ListGroup, ListRow } from '../components/ListRow';
import { PageHeader } from '../components/PageHeader';
import { Select } from '../components/Select';
import { Toggle } from '../components/Toggle';
import { loadStartup, saveFlag, saveTheme } from '../lib/backend';
import { applyTheme, currentTheme, type Theme } from '../lib/theme';
import './SettingsPage.css';

const themes = [
  { value: 'dark', label: 'Dark' },
  { value: 'light', label: 'Light' },
  { value: 'system', label: 'Same as Windows' },
] as const satisfies readonly { value: Theme; label: string }[];

type Flag = 'scanOnStart' | 'closeOnPlay';

export function SettingsPage() {
  const [theme, setTheme] = useState(currentTheme);
  const [flags, setFlags] = useState<Record<Flag, boolean>>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    loadStartup().then(
      ({ scanOnStart, closeOnPlay }) => setFlags({ scanOnStart, closeOnPlay }),
      () => setFlags({ scanOnStart: true, closeOnPlay: true }),
    );
  }, []);

  const saved = (promise: Promise<void>) =>
    promise.then(
      () => setError(undefined),
      (reason: unknown) => setError(String(reason)),
    );

  const pickTheme = (picked: Theme) => {
    setTheme(picked);
    applyTheme(picked);
    saved(saveTheme(picked));
  };

  const toggle = (flag: Flag) => (on: boolean) => {
    setFlags((current) => current && { ...current, [flag]: on });
    saved(saveFlag(flag, on));
  };

  return (
    <>
      <PageHeader title="Settings" />
      <div className="settings">
        {error && (
          <div className="settings-wide">
            <Banner kind="warning">That change couldn’t be saved. Reason: {error}</Banner>
          </div>
        )}
        <section className="settings-section" aria-labelledby="settings-appearance">
          <h2 id="settings-appearance" className="settings-heading">
            Appearance
          </h2>
          <ListGroup>
            <ListRow
              title="Theme"
              description="Dark, light, or the same as Windows"
              trailing={
                <Select label="Theme" options={themes} value={theme} onChange={pickTheme} />
              }
            />
          </ListGroup>
        </section>
        {flags && (
          <section className="settings-section" aria-labelledby="settings-startup">
            <h2 id="settings-startup" className="settings-heading">
              Startup
            </h2>
            <ListGroup>
              <ListRow
                title="Look for new games on start"
                description="Otherwise press Refresh in the library to look"
                trailing={
                  <Toggle
                    label="Look for new games on start"
                    checked={flags.scanOnStart}
                    onChange={toggle('scanOnStart')}
                  />
                }
              />
              <ListRow
                title="Free memory while a game runs"
                description="Closes this window when a game starts. Off: minimizes it instead"
                trailing={
                  <Toggle
                    label="Free memory while a game runs"
                    checked={flags.closeOnPlay}
                    onChange={toggle('closeOnPlay')}
                  />
                }
              />
            </ListGroup>
          </section>
        )}
      </div>
    </>
  );
}
