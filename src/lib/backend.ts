// Everything the interface asks the Rust side for (src-tauri/src).
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { useEffect, useRef } from 'react';
import type { Theme } from './theme';

export type Source = 'steam' | 'epic' | 'gog' | 'xbox' | 'custom';
export type Sort = 'lastPlayed' | 'name' | 'playtime' | 'recentlyAdded';

export interface Startup {
  /** Set when settings and games can't be read or saved. */
  databaseError: string | null;
  scanOnStart: boolean;
  closeOnPlay: boolean;
  downloads: boolean;
  countPlaytime: boolean;
  animations: boolean;
  showMemory: boolean;
}

export type Flag =
  | 'scanOnStart'
  | 'closeOnPlay'
  | 'downloads'
  | 'countPlaytime'
  | 'animations'
  | 'showMemory'
  | 'setupDone';

export interface GameRow {
  id: number;
  source: Source;
  title: string;
  lastPlayedAt: number | null;
  playtimeMinutes: number | null;
  /** Present when the game has a cover; changes when the picture does. */
  cover: string | null;
  wide: string | null;
  favorite: boolean;
}

export type CoverChoice = 'auto' | 'plain' | 'picture';

export interface GameDetails {
  description: string;
  developers: string[];
  genres: string[];
  released: string | null;
  trailers: { name: string; thumbnail: string; stream: string }[];
  photos: { thumbnail: string; full: string }[];
}

export interface Review {
  recommended: boolean;
  text: string;
  hours: number;
}

export interface GamePageData {
  game: GameRow & {
    hero: string | null;
    logo: string | null;
    installDir: string | null;
    sizeBytes: number | null;
    addedAt: number;
    achievementsDone: number | null;
    achievementsTotal: number | null;
    coverChoice: CoverChoice;
    args: string | null;
    target: string;
    directStart: boolean;
  };
  details: GameDetails | null;
  reviews: { summary: string; positive: number; total: number; items: Review[] } | null;
  state: 'ready' | 'loading' | 'offline' | 'unavailable' | 'nothing' | 'off';
  store: SourceState | null;
}

export interface PlayHistory {
  /** Seconds played between each pair of moments asked for. */
  weeks: number[];
  last: { endedAt: number; seconds: number } | null;
}

export interface TopGame extends GameRow {
  /** Uninstalled games keep their hours, but have no page. */
  installed: boolean;
}

export interface Analytics {
  totalMinutes: number;
  gamesPlayed: number;
  /** Seconds played per day asked for. */
  days: number[];
  longest: { title: string; seconds: number; endedAt: number } | null;
  achievementsDone: number;
  achievementsTotal: number;
  achievementGames: number;
  top: TopGame[];
  sources: { source: Source; minutes: number }[];
  installed: number;
  favorites: number;
  sizeBytes: number;
}

export interface Screenshot {
  key: string;
  takenAt: number;
}

export interface DirectStart {
  on: boolean;
  needsStore: 'protection' | 'antiCheat' | 'noProgram' | null;
  mayOpenStore: boolean;
  program: string | null;
}

export interface GameEdit {
  title: string;
  cover: CoverChoice;
  picture: string | null;
  args: string | null;
}

export interface SettingsOverview {
  stores: { source: Source; games: number; state: SourceState | null }[];
  scannedAt: number | null;
  folders: { path: string; games: number; freeBytes: number | null; missing: boolean }[];
  artworkBytes: number;
  hasSteamgriddbKey: boolean;
  hidden: { id: number; source: Source; title: string; notAGame: boolean }[];
  startWithWindows: boolean;
  /** Playtime is only counted while the helper runs. */
  helperRunning: boolean;
}

export interface Query {
  source: Source | null;
  favorites: boolean;
  search: string;
  sort: Sort;
}

export interface ScanProgress {
  done: number;
  total: number;
  current: Source | null;
  previous: Source | null;
}

export type SourceState = 'found' | 'notInstalled' | 'launcherMissing';

/** The store's games can't start. GOG's never need Galaxy. */
export const storeIsGone = (source: Source, state: SourceState | null) =>
  source !== 'gog' && (state === 'launcherMissing' || state === 'notInstalled');

export interface Overview {
  total: number;
  favorites: number;
  counts: { source: Source; count: number }[];
  recent: GameRow[];
  /** What the last scan found per store. Empty until a scan finishes. */
  sources: { source: Source; state: SourceState }[];
  scanning: ScanProgress | null;
}

export interface GameFile {
  name: string;
  file: string;
  target: string;
  args: string | null;
  workingDir: string | null;
}

export interface FileProblem {
  title: string;
  detail: string;
}

export interface NewGame {
  title: string;
  target: string;
  args: string | null;
  workingDir: string | null;
  cover: CoverChoice;
  picture: string | null;
}

export interface LaunchStatus {
  id: number;
  status: 'started' | 'notStarted';
}

export const loadStartup = () => invoke<Startup>('startup');
export const saveTheme = (theme: Theme) => invoke<void>('set_theme', { theme });
export const saveFlag = (flag: Flag, on: boolean) => invoke<void>('set_flag', { flag, on });

/** Bytes used by Atelier's window, its WebView2 processes and the helper. */
export const memoryInUse = () => invoke<number | null>('memory_in_use');
export const analytics = (edges: number[]) => invoke<Analytics>('analytics', { edges });

export const libraryOverview = () => invoke<Overview>('library_overview');
export const libraryCount = (query: Query) => invoke<number>('library_count', { query });
export const libraryPage = (query: Query, offset: number, limit: number) =>
  invoke<GameRow[]>('library_page', { query, offset, limit });
export const refreshLibrary = () => invoke<void>('refresh_library');

/** Windows' own file picker. `null` if the user cancels. */
export const pickFile = (kind: 'game' | 'picture') => invoke<string | null>('pick_file', { kind });
export const inspectGameFile = (path: string) => invoke<GameFile>('inspect_game_file', { path });
export const addGame = (game: NewGame) => invoke<number>('add_game', { game });
export const removeGame = (id: number) => invoke<void>('remove_game', { id });
/** Lets the user point to Steam's folder. False if they cancel. */
export const findSteam = () => invoke<boolean>('find_steam');

/** Everything known about a game. A `details-changed` event follows when more
 * was downloaded. `null` if it isn't installed anymore. */
export const openPage = (id: number) => invoke<GamePageData | null>('open_page', { id });
export const retryDetails = (id: number) => invoke<void>('retry_details', { id });
export const setFavorite = (id: number, on: boolean) => invoke<void>('set_favorite', { id, on });
export const setHidden = (id: number, on: boolean) => invoke<void>('set_hidden', { id, on });
export const editGame = (id: number, edit: GameEdit) => invoke<void>('edit_game', { id, edit });
export const openFolder = (id: number) => invoke<void>('open_folder', { id });
export const playHistory = (id: number, edges: number[]) =>
  invoke<PlayHistory>('play_history', { id, edges });
/** The user's own, the newest first. */
export const screenshots = (id: number) => invoke<Screenshot[]>('screenshots', { id });
export const openScreenshotsFolder = (id: number) =>
  invoke<void>('open_screenshots_folder', { id });
/** `null` for games that never need a store. */
export const directStart = (id: number) => invoke<DirectStart | null>('direct_start', { id });
export const setDirectStart = (id: number, on: boolean) =>
  invoke<void>('set_direct_start', { id, on });

export const settingsOverview = () => invoke<SettingsOverview>('settings_overview');
/** False if the user cancels. */
export const addLibraryFolder = () => invoke<boolean>('add_library_folder');
export const removeLibraryFolder = (path: string) =>
  invoke<void>('remove_library_folder', { path });
/** Programs in the library folders that aren't in the library yet. */
export const foundOnPc = () => invoke<{ name: string; file: string }[]>('found_on_pc');
export const setStartWithWindows = (on: boolean) =>
  invoke<void>('set_start_with_windows', { on });
export const clearArtwork = () => invoke<void>('clear_artwork');
/** Checks the key first. An empty one removes it. */
export const saveSteamGridDbKey = (key: string) => invoke<void>('set_steamgriddb_key', { key });

export const play = (id: number) => invoke<void>('play', { id });
export const stopWaiting = () => invoke<void>('stop_waiting');

/** In real pixels, rounded so small changes in window size reuse a file. */
const pixels = (cssWidth: number) => Math.ceil((cssWidth * window.devicePixelRatio) / 32) * 32;

/** Artwork at the size it's shown, resized and cached by the Rust side. */
export function artworkUrl(
  id: number,
  kind: 'cover' | 'wide' | 'hero' | 'logo',
  key: string,
  cssWidth: number,
): string {
  return `http://cover.localhost/${id}/${kind}/${pixels(cssWidth)}?v=${key}`;
}

/** A photo or a trailer's still, downloaded the first time it's shown. */
export function onlineArtUrl(
  id: number,
  kind: 'photo' | 'full' | 'trailer',
  index: number,
  cssWidth: number,
): string {
  return `http://cover.localhost/${id}/${kind}/${index}/${pixels(cssWidth)}`;
}

export function screenshotUrl(id: number, key: string, cssWidth: number, full = false): string {
  return `http://cover.localhost/${id}/${full ? 'shotfull' : 'shot'}/${key}/${pixels(cssWidth)}`;
}

/** The picture last chosen in a dialog, for its preview. */
export function previewUrl(cssWidth: number, version: number): string {
  return `http://cover.localhost/preview/cover/${pixels(cssWidth)}?v=${version}`;
}

export type BackendEvent =
  | 'library-changed'
  | 'scan-progress'
  | 'launch-status'
  | 'details-changed';

/** Calls `handler` each time the Rust side sends `event`. */
export function useBackendEvent<T>(event: BackendEvent, handler: (payload: T) => void) {
  const latest = useRef(handler);
  latest.current = handler;

  useEffect(() => {
    // The component gallery runs in a normal browser.
    if (!isTauri()) return;
    let stop: (() => void) | undefined;
    let cancelled = false;
    listen<T>(event, (message) => latest.current(message.payload)).then((unlisten) => {
      if (cancelled) unlisten();
      else stop = unlisten;
    }, () => undefined);
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [event]);
}
