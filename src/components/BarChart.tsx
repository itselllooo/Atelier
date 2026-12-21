import { useId, useState } from 'react';
import { hoursShort, playtime } from '../lib/format';
import './BarChart.css';

export interface Bar {
  seconds: number;
  /** "Week of 5 Oct", "Mondays". */
  name: string;
}

interface BarChartProps {
  title: string;
  /** Next to the title, until a bar is read out. */
  note: string;
  /** For screen readers: what the bars are. */
  label: string;
  bars: Bar[];
  /** The bar in blue: this week, the busiest day. */
  current: number;
  /** Names under the bars. Each one starts at its bar and may run on. */
  ticks: { name: string; column: number }[];
  /** For a page of its own, instead of a side column. */
  tall?: boolean;
}

const inWords = (seconds: number) => playtime(Math.round(seconds / 60)) ?? 'not played';

/** Time played, one bar each, with a number on the blue bar and on the longest.
 * The mouse or the arrow keys read out any other. */
export function BarChart({ title, note, label, bars, current, ticks, tall }: BarChartProps) {
  const [reading, setReading] = useState<number>();
  const id = useId();
  const most = Math.max(...bars.map((bar) => bar.seconds));
  const longest = bars.findLastIndex((bar) => bar.seconds === most);
  // Two numbers side by side could touch, and the blue bar matters more.
  const numbered = (index: number) =>
    index === current || (index === longest && Math.abs(index - current) > 1);
  const read = reading === undefined ? undefined : bars[reading];
  const columns = { gridTemplateColumns: `repeat(${bars.length}, minmax(0, 1fr))` };

  return (
    <section className={tall ? 'bar-chart bar-chart-tall' : 'bar-chart'} aria-labelledby={id}>
      <div className="bar-chart-header">
        <h2 id={id} className="bar-chart-title">
          {title}
        </h2>
        <p className="bar-chart-note" role="status">
          {read ? `${read.name}: ${inWords(read.seconds)}` : note}
        </p>
      </div>
      <ol
        className="bar-chart-bars"
        style={columns}
        aria-label={label}
        tabIndex={0}
        onMouseLeave={() => setReading(undefined)}
        onBlur={() => setReading(undefined)}
        onKeyDown={(event) => {
          const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
          if (step === undefined) return;
          event.preventDefault();
          setReading((at) =>
            at === undefined ? current : Math.min(bars.length - 1, Math.max(0, at + step)),
          );
        }}
      >
        {bars.map(({ seconds, name }, index) => (
          <li
            key={index}
            className={[
              'bar',
              index === current && 'bar-current',
              index === reading && 'bar-reading',
            ]
              .filter(Boolean)
              .join(' ')}
            onMouseEnter={() => setReading(index)}
          >
            {seconds > 0 && numbered(index) && (
              <span className="bar-value" aria-hidden="true">
                {hoursShort(seconds)}
              </span>
            )}
            <span
              className={seconds > 0 ? 'bar-fill' : 'bar-fill bar-empty'}
              style={{
                height: seconds > 0 ? `${(100 * seconds) / most}%` : undefined,
                animationDelay: `${index * 15}ms`,
              }}
            />
            <span className="visually-hidden">
              {name}: {inWords(seconds)}
            </span>
          </li>
        ))}
      </ol>
      <div className="bar-chart-ticks" style={columns} aria-hidden="true">
        {ticks.map(({ name, column }) => {
          // The last names end at the edge instead of running over it.
          const end = bars.length > 7 && column > bars.length - 3;
          return (
            <span
              key={column}
              className={end ? 'bar-chart-tick bar-chart-tick-end' : 'bar-chart-tick'}
              style={{
                gridColumnStart: end ? bars.length - 2 : column + 1,
                gridColumnEnd: `span ${end ? 3 : Math.min(3, bars.length - column)}`,
              }}
            >
              {name}
            </span>
          );
        })}
      </div>
    </section>
  );
}
