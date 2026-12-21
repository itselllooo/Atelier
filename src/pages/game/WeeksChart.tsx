import { useState } from 'react';
import { hoursShort, month, playtime, weekOf } from '../../lib/format';
import './WeeksChart.css';

interface WeeksChartProps {
  /** Seconds played per week, the current one last. */
  weeks: number[];
  /** When each week began, and when the last one ends. */
  edges: number[];
}

const minutes = (seconds: number) => Math.round(seconds / 60);
const inWords = (seconds: number) => playtime(minutes(seconds)) ?? 'not played';

/** One bar per week, with a number on the longest week and on this one. The
 * mouse or the arrow keys read out any other. */
export function WeeksChart({ weeks, edges }: WeeksChartProps) {
  const [reading, setReading] = useState<number>();
  const now = weeks.length - 1;
  const most = Math.max(...weeks);
  const longest = weeks.lastIndexOf(most);
  // Two numbers side by side could touch, and this week's matters more.
  const numbered = (week: number) => week === now || (week === longest && week !== now - 1);
  const total = weeks.reduce((sum, week) => sum + week, 0);
  const label = (week: number) =>
    week === now ? 'This week' : `Week of ${weekOf(edges[week] ?? 0)}`;

  return (
    <section className="weeks" aria-labelledby="weeks-heading">
      <div className="weeks-header">
        <h2 id="weeks-heading" className="weeks-heading">
          Last 12 weeks
        </h2>
        <p className="weeks-total" role="status">
          {reading === undefined
            ? inWords(total)
            : `${label(reading)}: ${inWords(weeks[reading] ?? 0)}`}
        </p>
      </div>
      <ol
        className="weeks-bars"
        aria-label="Time played per week"
        tabIndex={0}
        onMouseLeave={() => setReading(undefined)}
        onBlur={() => setReading(undefined)}
        onKeyDown={(event) => {
          const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
          if (step === undefined) return;
          event.preventDefault();
          setReading((week) => Math.min(now, Math.max(0, week === undefined ? now : week + step)));
        }}
      >
        {weeks.map((seconds, week) => (
          <li
            key={edges[week]}
            className={[
              'week',
              week === now && 'week-now',
              week === reading && 'week-reading',
            ]
              .filter(Boolean)
              .join(' ')}
            onMouseEnter={() => setReading(week)}
          >
            {seconds > 0 && numbered(week) && (
              <span className="week-value" aria-hidden="true">
                {hoursShort(seconds)}
              </span>
            )}
            <span
              className="week-bar"
              style={{
                height: seconds > 0 ? `${(100 * seconds) / most}%` : undefined,
                animationDelay: `${week * 15}ms`,
              }}
            />
            <span className="visually-hidden">
              {label(week)}: {inWords(seconds)}
            </span>
          </li>
        ))}
      </ol>
      <div className="weeks-months" aria-hidden="true">
        {monthLabels(edges.slice(0, -1)).map(({ name, column }) => (
          <span
            key={column}
            className={column > 9 ? 'weeks-month weeks-month-end' : 'weeks-month'}
            style={{ gridColumnStart: column > 9 ? 10 : column + 1 }}
          >
            {name}
          </span>
        ))}
      </div>
    </section>
  );
}

/** Each month's name where its first week begins. A month with only a week or
 * two at the left edge has no room for its name. */
function monthLabels(starts: number[]): { name: string; column: number }[] {
  const labels: { name: string; column: number }[] = [];
  starts.forEach((start, column) => {
    const name = month(start);
    if (labels.at(-1)?.name !== name) labels.push({ name, column });
  });
  const [first, second] = labels;
  return first && second && second.column < 3 ? labels.slice(1) : labels;
}
