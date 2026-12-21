// Every component in every state, for development only. Open it with
// `npm run gallery`. It isn't part of the built app.
import { useState, type ReactNode } from 'react';
import { AddGameDialog } from '../add-game/AddGameDialog';
import { Banner } from '../components/Banner';
import { Button } from '../components/Button';
import { Field } from '../components/Field';
import { GameCard, GameCardPlaceholder } from '../components/GameCard';
import { IconButton } from '../components/IconButton';
import { ListGroup, ListRow } from '../components/ListRow';
import { Menu, MenuItem } from '../components/Menu';
import { RecentCard, RecentCardPlaceholder } from '../components/RecentCard';
import { Select } from '../components/Select';
import { StatTile } from '../components/StatTile';
import { StoreBadge, storeNames, type StoreId } from '../components/StoreBadge';
import { Tabs } from '../components/Tabs';
import { Toast } from '../components/Toast';
import { Toggle } from '../components/Toggle';
import { Notice } from '../pages/game/Notice';
import { ReviewList } from '../pages/game/ReviewList';
import { WeeksChart } from '../pages/game/WeeksChart';
import { ScanLine } from '../pages/library/ScanLine';
import { SortButton } from '../pages/library/SortButton';
import { Icon, type IconName } from '../icons/Icon';
import { icons } from '../icons/icons';
import { weekEdges } from '../lib/format';
import { applyTheme, currentTheme, type Theme } from '../lib/theme';
import { RailItem } from '../shell/Sidebar';
import { WindowControls } from '../shell/WindowControls';
import './Gallery.css';

const nothing = () => undefined;
const stores = Object.keys(storeNames) as StoreId[];
const kinds = ['primary', 'secondary', 'ghost'] as const;
const themes = [
  { value: 'dark', label: 'Dark' },
  { value: 'light', label: 'Light' },
  { value: 'system', label: 'System' },
] as const;

/** Sample artwork, drawn here so no real game art ends up in the project. */
const sampleArt = (hue: number, width: number, height: number) =>
  `data:image/svg+xml,${encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${width} ${height}">
      <rect width="${width}" height="${height}" fill="hsl(${hue} 45% 28%)"/>
      <circle cx="${width * 0.7}" cy="${height * 0.3}" r="${width * 0.22}" fill="hsl(${hue + 40} 70% 62%)"/>
      <path d="M0 ${height} L${width * 0.4} ${height * 0.5} L${width * 0.7} ${height * 0.8} L${width} ${height * 0.6} V${height}Z" fill="hsl(${hue} 50% 16%)"/>
    </svg>`,
  )}`;

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section>
      <h2 className="gallery-heading">{title}</h2>
      <div className="gallery-row">{children}</div>
    </section>
  );
}

export function Gallery() {
  const [theme, setTheme] = useState<Theme>(currentTheme);
  const [store, setStore] = useState<StoreId | 'all'>('all');
  const [on, setOn] = useState(true);
  const [size, setSize] = useState('medium');
  const [dialog, setDialog] = useState<'none' | 'choose' | 'details'>('none');
  const [sort, setSort] = useState<'lastPlayed' | 'name' | 'playtime' | 'recentlyAdded'>('lastPlayed');

  return (
    <div className="gallery">
      <header className="gallery-header">
        <h1 className="gallery-title">Components</h1>
        <Tabs
          label="Theme"
          options={themes}
          value={theme}
          onChange={(picked) => {
            setTheme(picked);
            applyTheme(picked);
          }}
        />
      </header>
      <p className="gallery-hint">Hover to see hover states. Press Tab to see focus states.</p>

      <Section title="Buttons">
        {(['large', 'medium'] as const).map((buttonSize) =>
          kinds.map((kind) => (
            <div key={kind + buttonSize} className="gallery-pair">
              <Button kind={kind} size={buttonSize} icon="play">
                Play
              </Button>
              <Button kind={kind} size={buttonSize} icon="play" disabled>
                Play
              </Button>
            </div>
          )),
        )}
      </Section>

      <Section title="Icon buttons">
        <IconButton icon="heart" label="Add to favorites" />
        <IconButton icon="ellipsis" label="More" />
        <IconButton icon="ellipsis" label="More" disabled />
        <IconButton icon="arrow-left" label="Back" surface="art" />
      </Section>

      <Section title="Tabs">
        <Tabs
          label="Store"
          options={[
            { value: 'all', label: 'All', count: 14 },
            ...stores.map((id, index) => ({ value: id, label: storeNames[id], count: index + 1 })),
          ]}
          value={store}
          onChange={setStore}
        />
      </Section>

      <Section title="Toggles and select">
        <Toggle label="Sample" checked={on} onChange={setOn} />
        <Toggle label="Sample, on and disabled" checked onChange={nothing} disabled />
        <Toggle label="Sample, off and disabled" checked={false} onChange={nothing} disabled />
        <Select
          label="Size"
          options={[
            { value: 'small', label: 'Small' },
            { value: 'medium', label: 'Medium' },
            { value: 'large', label: 'Large' },
          ]}
          value={size}
          onChange={setSize}
        />
      </Section>

      <Section title="Fields">
        <div className="gallery-field">
          <Field label="Search" hideLabel icon="search" placeholder="Search your games" />
        </div>
        <div className="gallery-field">
          <Field label="Name" defaultValue="Tidewater" />
        </div>
        <div className="gallery-field">
          <Field
            label="File"
            defaultValue="C:\Games\notes.txt"
            error="Choose a file that ends in .exe, .lnk or .url."
          />
        </div>
      </Section>

      <Section title="Sidebar items and window controls">
        <RailItem label="Library" icon="library" current onClick={nothing} />
        <RailItem label="Analytics" icon="chart" current={false} onClick={nothing} />
        <WindowControls />
        <div className="gallery-art">
          <WindowControls surface="art" />
        </div>
      </Section>

      <Section title="Store badges">
        {stores.map((id) => (
          <StoreBadge key={id} store={id} />
        ))}
        <StoreBadge store="custom" variant="logo" />
      </Section>

      <Section title="Game cards">
        <div className="gallery-grid">
          <GameCard
            title="Paper Lanterns"
            store="steam"
            meta="186 hours"
            cover={sampleArt(170, 200, 300)}
            onOpen={nothing}
            onPlay={nothing}
          />
          <GameCard
            title="Kitbash Racer, a title too long for one line"
            store="gog"
            meta="Not played yet"
            cover={sampleArt(10, 200, 300)}
            onOpen={nothing}
            onPlay={nothing}
          />
          <GameCard
            title="Tidewater"
            store="custom"
            meta="3 hours"
            onOpen={nothing}
            onPlay={nothing}
          />
          <GameCard
            title="Store Gone Missing"
            store="epic"
            meta="71 hours"
            cover={sampleArt(260, 200, 300)}
            storeMissing
            onOpen={nothing}
            onPlay={nothing}
          />
          <GameCardPlaceholder />
        </div>
        <div className="gallery-narrow">
          <GameCard
            title="Tidewater"
            store="custom"
            meta="160px cover"
            onOpen={nothing}
            onPlay={nothing}
          />
        </div>
      </Section>

      <Section title="Recently played">
        <div className="gallery-recent">
          <RecentCard
            title="Paper Lanterns"
            meta="Played today"
            art={sampleArt(170, 374, 175)}
            onOpen={nothing}
            onPlay={nothing}
          />
          <RecentCard title="Tidewater" meta="Played Friday" onOpen={nothing} onPlay={nothing} />
          <RecentCardPlaceholder />
        </div>
      </Section>

      <Section title="Stat tiles">
        <StatTile label="Playtime" value="186 hours" note="12 hours this week" />
        <StatTile label="Size on disk" value="58.4 GB" note="On C:, SSD" />
      </Section>

      <Section title="List rows">
        <div className="gallery-wide">
          <ListGroup>
            <ListRow
              title="Setting name"
              description="What it does, in one line"
              leading={<Icon name="folder" size={20} />}
              trailing={<Toggle label="Setting name" checked={on} onChange={setOn} />}
            />
            <ListRow
              title="Setting name"
              description="What it does, in one line"
              leading={<StoreBadge store="custom" variant="logo" />}
              trailing={<Button>Change</Button>}
            />
            <ListRow title="Only a title" />
          </ListGroup>
        </div>
      </Section>

      <Section title="Banners">
        <div className="gallery-wide gallery-stack">
          <Banner kind="info" action={<Button>Review</Button>}>
            3 new games found on this PC
          </Banner>
          <Banner kind="warning" action={<Button>Find launcher</Button>}>
            Epic Games Launcher was not found. Its 3 games can’t start until it’s back.
          </Banner>
          <Banner kind="offline" action={<Button>Try again</Button>}>
            You’re offline. New artwork will load when you reconnect.
          </Banner>
        </div>
      </Section>

      <Section title="Game page">
        <Menu label="More">
          {(close) => (
            <>
              <MenuItem icon="pencil" onClick={close}>
                Edit name and cover
              </MenuItem>
              <MenuItem icon="folder" onClick={close}>
                Open folder
              </MenuItem>
            </>
          )}
        </Menu>
        <div className="gallery-wide">
          <Notice
            icon="wifi-off"
            title="Trailers and photos need the internet"
            action={<Button>Try again</Button>}
          >
            Play still works. These will load when you reconnect.
          </Notice>
        </div>
        <div className="gallery-wide">
          <ReviewList
            reviews={[
              { recommended: true, text: 'Calm, clever and over too soon.', hours: 12 },
              { recommended: false, text: 'It stops with an error on my PC.', hours: 0 },
            ]}
          />
        </div>
      </Section>

      <Section title="Last 12 weeks">
        {[
          [3, 5, 4, 6, 7, 6, 8, 5, 6, 6, 4, 5],
          [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.1, 0.7],
          [0, 0, 1, 0, 0, 14, 0, 0, 0, 2, 0, 0],
        ].map((hours, index) => (
          <div key={index} className="gallery-weeks">
            <WeeksChart weeks={hours.map((h) => h * 3600)} starts={weekEdges().slice(0, -1)} />
          </div>
        ))}
      </Section>

      <Section title="Library controls">
        <SortButton value={sort} onChange={setSort} />
        <div className="gallery-wide">
          <ScanLine progress={{ done: 1, total: 4, current: 'epic', previous: 'steam' }} />
        </div>
      </Section>

      <Section title="Add a game">
        <Button onClick={() => setDialog('choose')}>Open step 1</Button>
        <Button onClick={() => setDialog('details')}>Open step 2</Button>
        {dialog !== 'none' && (
          <AddGameDialog
            onClose={() => setDialog('none')}
            onAdded={() => setDialog('none')}
            initialFile={
              dialog === 'details'
                ? {
                    name: 'Tidewater',
                    file: 'C:\\Games\\Tidewater\\tidewater.exe',
                    target: 'C:\\Games\\Tidewater\\tidewater.exe',
                    args: null,
                    workingDir: 'C:\\Games\\Tidewater',
                  }
                : undefined
            }
          />
        )}
      </Section>

      <Section title="Messages">
        <div className="gallery-toast">
          <Toast
            icon="circle-check"
            tone="good"
            actions={
              <>
                <Button kind="ghost">Play</Button>
                <Button kind="ghost">Undo</Button>
              </>
            }
          >
            Tidewater is in your library
          </Toast>
        </div>
      </Section>

      <Section title="Icons">
        {(Object.keys(icons) as IconName[]).map((name) => (
          <span key={name} title={name}>
            <Icon name={name} size={24} />
          </span>
        ))}
      </Section>
    </div>
  );
}
