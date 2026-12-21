import { useCallback, useEffect, useState } from 'react';
import { BarChart } from '../components/BarChart';
import { Message } from '../components/Message';
import { PageHeader } from '../components/PageHeader';
import { StatTile } from '../components/StatTile';
import {
  analytics,
  artworkUrl,
  useBackendEvent,
  type Analytics,
  type TopGame,
} from '../lib/backend';
import { bytes, count, day, dayEdges, durationShort, playtime, sourceNames } from '../lib/format';
import { WeeksChart } from './game/WeeksChart';
import './AnalyticsPage.css';

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const WEEKDAY_NAMES = [
  'Mondays',
  'Tuesdays',
  'Wednesdays',
  'Thursdays',
  'Fridays',
  'Saturdays',
  'Sundays',
];

const sum = (values: number[]) => values.reduce((total, value) => total + value, 0);
const inHours = (seconds: number) => playtime(Math.round(seconds / 60));

/** Everything about how the user plays, over all their games. */
export function AnalyticsPage({ onOpen }: { onOpen: (id: number) => void }) {
  const [data, setData] = useState<Analytics & { edges: number[] }>();
  const [error, setError] = useState<string>();

  const load = useCallback(() => {
    const edges = dayEdges();
    analytics(edges).then(
      (numbers) => setData({ ...numbers, edges }),
      (reason: unknown) => setError(String(reason)),
    );
  }, []);
  useEffect(load, [load]);
  useBackendEvent('library-changed', load);

  if (error) {
    return (
      <>
        <PageHeader title="Analytics" />
        <Message title="Your numbers can’t be read">{error}</Message>
      </>
    );
  }
  if (!data) return <PageHeader title="Analytics" />;
  if (data.totalMinutes === 0) {
    return (
      <>
        <PageHeader title="Analytics" />
        <Message title="Nothing to count yet">
          Play something, and your hours show up here.
        </Message>
      </>
    );
  }

  // 84 days, from a Monday: twelve weeks of seven.
  const weeks = Array.from({ length: 12 }, (_, week) =>
    sum(data.days.slice(week * 7, week * 7 + 7)),
  );
  const starts = weeks.map((_, week) => data.edges[week * 7] ?? 0);
  const weekdays = WEEKDAYS.map((_, weekday) =>
    sum(data.days.filter((_seconds, index) => index % 7 === weekday)),
  );
  const seen = sum(weeks) > 0;
  const busiest = weekdays.indexOf(Math.max(...weekdays));

  return (
    <>
      <PageHeader title="Analytics" />
      <div className="analytics">
        <div className="analytics-tiles">
          <StatTile
            label="All time"
            value={playtime(data.totalMinutes) ?? ''}
            note={`In ${count(data.gamesPlayed, 'game', 'games')}`}
          />
          <StatTile
            label="This week"
            value={inHours(weeks[11] ?? 0) ?? 'Not yet'}
            note={
              inHours(weeks[10] ?? 0) ? `${inHours(weeks[10] ?? 0)} last week` : 'Since Monday'
            }
          />
          <StatTile
            label="Longest session"
            value={data.longest ? durationShort(data.longest.seconds) : 'Not yet'}
            note={
              data.longest
                ? `${data.longest.title}, ${day(data.longest.endedAt)}`
                : 'Atelier counts from now on'
            }
          />
          <StatTile
            label="Achievements"
            value={
              data.achievementsTotal > 0
                ? `${data.achievementsDone} of ${data.achievementsTotal}`
                : 'None'
            }
            note={
              data.achievementsTotal > 0
                ? `In ${count(data.achievementGames, 'game', 'games')} on Steam`
                : 'Steam games have them'
            }
          />
        </div>

        <div className="analytics-columns">
          {seen ? (
            <>
              <WeeksChart weeks={weeks} starts={starts} tall />
              <BarChart
                title="Days you play"
                note="Last 12 weeks"
                label="Time played per day of the week"
                current={busiest}
                bars={weekdays.map((seconds, index) => ({
                  seconds,
                  name: WEEKDAY_NAMES[index] ?? '',
                }))}
                ticks={WEEKDAYS.map((name, column) => ({ name, column }))}
                tall
              />
            </>
          ) : (
            <section className="analytics-card analytics-later" aria-label="Last 12 weeks">
              <h2 className="analytics-heading">When you play</h2>
              <p>
                Stores only know totals. Atelier notes when you play from now on, and shows your
                weeks and days here.
              </p>
            </section>
          )}

          <section className="analytics-card" aria-labelledby="top-heading">
            <h2 id="top-heading" className="analytics-heading">
              Most played
            </h2>
            <ol className="top-games">
              {data.top.map((game) => (
                <li key={game.id}>
                  <TopRow game={game} most={data.top[0]?.playtimeMinutes ?? 1} onOpen={onOpen} />
                </li>
              ))}
            </ol>
          </section>

          <div className="analytics-side">
            <section className="analytics-card" aria-labelledby="where-heading">
              <h2 id="where-heading" className="analytics-heading">
                Where you play
              </h2>
              <ul className="where">
                {data.sources.map(({ source, minutes }) => (
                  <li key={source} className="where-row">
                    <span>{sourceNames[source]}</span>
                    <Meter share={minutes / (data.sources[0]?.minutes ?? 1)} />
                    <span className="where-hours">{playtime(minutes)}</span>
                  </li>
                ))}
              </ul>
            </section>
            <section className="analytics-card" aria-labelledby="library-heading">
              <h2 id="library-heading" className="analytics-heading">
                Your library
              </h2>
              <dl className="library-facts">
                <div>
                  <dt>Installed</dt>
                  <dd>{count(data.installed, 'game', 'games')}</dd>
                </div>
                <div>
                  <dt>Favorites</dt>
                  <dd>{data.favorites}</dd>
                </div>
                {data.sizeBytes > 0 && (
                  <div>
                    <dt>Size on disk</dt>
                    <dd>{bytes(data.sizeBytes)}</dd>
                  </div>
                )}
              </dl>
            </section>
          </div>
        </div>
      </div>
    </>
  );
}

/** A bar for comparing. The number next to it says the same. */
function Meter({ share }: { share: number }) {
  return (
    <span className="meter" aria-hidden="true">
      <span className="meter-fill" style={{ transform: `scaleX(${share})` }} />
    </span>
  );
}

function TopRow({
  game,
  most,
  onOpen,
}: {
  game: TopGame;
  most: number;
  onOpen: (id: number) => void;
}) {
  const [failed, setFailed] = useState(false);
  const content = (
    <>
      <span className="top-cover" aria-hidden="true">
        {game.cover && !failed && (
          <img
            src={artworkUrl(game.id, 'cover', game.cover, 40)}
            alt=""
            onError={() => setFailed(true)}
          />
        )}
      </span>
      <span className="top-text">
        <span className="top-line">
          <span className="top-title">{game.title}</span>
          <span className="top-hours">{playtime(game.playtimeMinutes)}</span>
        </span>
        <Meter share={(game.playtimeMinutes ?? 0) / most} />
      </span>
    </>
  );
  return game.installed ? (
    <button type="button" className="top-game" onClick={() => onOpen(game.id)}>
      {content}
    </button>
  ) : (
    <div className="top-game">{content}</div>
  );
}
