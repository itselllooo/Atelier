// Numbers and dates in the words the design uses: "186 hours", "Played Friday".
import type { GameRow, Source } from './backend';

// The interface is in English, so dates are too, whatever Windows' language:
// "Played 15 December", never half in another language.
const LOCALE = 'en-GB';
const whole = new Intl.NumberFormat(LOCALE);
const weekday = new Intl.DateTimeFormat(LOCALE, { weekday: 'long' });
const dayMonth = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'long' });
const dayMonthYear = new Intl.DateTimeFormat(LOCALE, {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
});

export const sourceNames: Record<Source, string> = {
  steam: 'Steam',
  epic: 'Epic Games',
  gog: 'GOG',
  xbox: 'Xbox',
  custom: 'Added by you',
};

export function count(amount: number, one: string, many: string): string {
  return `${whole.format(amount)} ${amount === 1 ? one : many}`;
}

export function playtime(minutes: number | null): string | null {
  if (!minutes) return null;
  if (minutes < 60) return count(minutes, 'minute', 'minutes');
  return count(Math.round(minutes / 60), 'hour', 'hours');
}

/** "Played today", "Played Friday", "Played 15 December". */
export function played(unixSeconds: number, now = new Date()): string {
  const date = new Date(unixSeconds * 1000);
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const days = Math.floor((startOfToday.getTime() - date.getTime()) / 86_400_000) + 1;
  if (date >= startOfToday) return 'Played today';
  if (days <= 1) return 'Played yesterday';
  if (days < 7) return `Played ${weekday.format(date)}`;
  if (date.getFullYear() === now.getFullYear()) return `Played ${dayMonth.format(date)}`;
  return `Played ${dayMonthYear.format(date)}`;
}

/** The line under a card's title. */
export function cardMeta(game: GameRow): string {
  return (
    playtime(game.playtimeMinutes) ??
    (game.lastPlayedAt ? played(game.lastPlayedAt) : 'Not played yet')
  );
}
