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
}

export interface GameRow {
  id: number;
  source: Source;
  title: string;
  lastPlayedAt: number | null;
  playtimeMinutes: number | null;
  /** Present when the game has a cover; changes when the picture does. */
  cover: string | null;
  wide: string | null;
}

export interface Query {
  source: Source | null;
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

export interface Overview {
  total: number;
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
  cover: string | null;
}

export interface LaunchStatus {
  id: number;
  status: 'started' | 'notStarted';
}

export const loadStartup = () => invoke<Startup>('startup');
export const saveTheme = (theme: Theme) => invoke<void>('set_theme', { theme });
export const saveFlag = (flag: 'scanOnStart' | 'closeOnPlay', on: boolean) =>
  invoke<void>('set_flag', { flag, on });

/** Bytes used by Atelier's window, its WebView2 processes and the helper. */
export const memoryInUse = () => invoke<number | null>('memory_in_use');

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

export const play = (id: number) => invoke<void>('play', { id });
export const stopWaiting = () => invoke<void>('stop_waiting');

/** Artwork at the size it's shown, resized and cached by the Rust side. */
export function artworkUrl(
  id: number,
  kind: 'cover' | 'wide',
  key: string,
  cssWidth: number,
): string {
  // Rounded so small changes in window size reuse the same file.
  const width = Math.ceil((cssWidth * window.devicePixelRatio) / 32) * 32;
  return `http://cover.localhost/${id}/${kind}/${width}?v=${key}`;
}

/** The picture last chosen in the Add a game dialog, for its preview. */
export function previewUrl(cssWidth: number, version: number): string {
  const width = Math.ceil((cssWidth * window.devicePixelRatio) / 32) * 32;
  return `http://cover.localhost/preview/cover/${width}?v=${version}`;
}

export type BackendEvent = 'library-changed' | 'scan-progress' | 'launch-status';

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
