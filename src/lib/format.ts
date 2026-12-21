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

const monthName = new Intl.DateTimeFormat(LOCALE, { month: 'long' });
const dayMonthShort = new Intl.DateTimeFormat(LOCALE, { day: 'numeric', month: 'short' });
const clock = new Intl.DateTimeFormat(LOCALE, { hour: '2-digit', minute: '2-digit' });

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

/** "1 hour 50 minutes", "40 minutes". */
export function duration(seconds: number): string {
  const total = Math.max(1, Math.round(seconds / 60));
  const hours = Math.floor(total / 60);
  const minutes = total % 60;
  return [
    hours > 0 && count(hours, 'hour', 'hours'),
    minutes > 0 && count(minutes, 'minute', 'minutes'),
  ]
    .filter(Boolean)
    .join(' ');
}

/** "8 h", "40 min", above a bar. */
export function hoursShort(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  return minutes < 60 ? `${minutes} min` : `${Math.round(minutes / 60)} h`;
}

/** "5 h 20 min", "40 min", for large type. */
export function durationShort(seconds: number): string {
  const total = Math.max(1, Math.round(seconds / 60));
  const hours = Math.floor(total / 60);
  const minutes = total % 60;
  return [hours > 0 && `${hours} h`, minutes > 0 && `${minutes} min`].filter(Boolean).join(' ');
}

/** The last 12 weeks by day: when each day began, from a Monday at midnight,
 * and when this Sunday ends. */
export function dayEdges(now = new Date()): number[] {
  const monday = now.getDate() - ((now.getDay() + 6) % 7);
  return Array.from({ length: 85 }, (_, day) =>
    Math.floor(
      new Date(now.getFullYear(), now.getMonth(), monday - 77 + day).getTime() / 1000,
    ),
  );
}

/** The same 12 weeks, only when each week began and when this one ends. */
export const weekEdges = (now = new Date()) => dayEdges(now).filter((_, day) => day % 7 === 0);

/** "October" */
export const month = (unixSeconds: number) => monthName.format(new Date(unixSeconds * 1000));

/** "5 Oct" */
export const weekOf = (unixSeconds: number) => dayMonthShort.format(new Date(unixSeconds * 1000));

/** "Today, 21:14", "Friday, 23:02", "12 December". */
export function taken(unixSeconds: number, now = new Date()): string {
  const name = day(unixSeconds, now);
  const recent = now.getTime() / 1000 - unixSeconds < 6 * 86_400;
  return recent ? `${name}, ${time(unixSeconds)}` : name;
}

/** "Played today", "Played Friday", "Played 15 December". */
export function played(unixSeconds: number): string {
  return `Played ${inSentence(day(unixSeconds))}`;
}

/** "today", "on Friday", "on 15 December". */
export function onDay(unixSeconds: number): string {
  const name = day(unixSeconds);
  return name === inSentence(name) ? `on ${name}` : inSentence(name);
}

const inSentence = (name: string) =>
  name === 'Today' || name === 'Yesterday' ? name.toLowerCase() : name;

/** "Today", "Yesterday", "Friday", "15 December". */
export function day(unixSeconds: number, now = new Date()): string {
  const date = new Date(unixSeconds * 1000);
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const days = Math.floor((startOfToday.getTime() - date.getTime()) / 86_400_000) + 1;
  if (date >= startOfToday) return 'Today';
  if (days <= 1) return 'Yesterday';
  if (days < 7) return weekday.format(date);
  if (date.getFullYear() === now.getFullYear()) return dayMonth.format(date);
  return dayMonthYear.format(date);
}

/** "21:14" */
export function time(unixSeconds: number): string {
  return clock.format(new Date(unixSeconds * 1000));
}

/** "just now", "5 minutes ago", "yesterday". */
export function ago(unixSeconds: number, now = Date.now()): string {
  const minutes = Math.floor((now / 1000 - unixSeconds) / 60);
  if (minutes < 1) return 'just now';
  if (minutes < 60) return `${count(minutes, 'minute', 'minutes')} ago`;
  if (minutes < 60 * 24) return `${count(Math.floor(minutes / 60), 'hour', 'hours')} ago`;
  return `${count(Math.floor(minutes / 60 / 24), 'day', 'days')} ago`;
}

/** "58.4 GB", counted like Windows does. */
export function bytes(amount: number): string {
  const units = ['MB', 'GB', 'TB'];
  let value = amount / 1024 ** 2;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value >= 100 || value === 0 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}

/** The line under a card's title. */
export function cardMeta(game: GameRow): string {
  return (
    playtime(game.playtimeMinutes) ??
    (game.lastPlayedAt ? played(game.lastPlayedAt) : 'Not played yet')
  );
}
