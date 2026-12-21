import { BarChart } from '../../components/BarChart';
import { month, playtime, weekOf } from '../../lib/format';

interface WeeksChartProps {
  /** Seconds played per week, the current one last. */
  weeks: number[];
  /** When each week began. */
  starts: number[];
  /** For a page of its own, instead of a side column. */
  tall?: boolean;
}

export function WeeksChart({ weeks, starts, tall }: WeeksChartProps) {
  const total = weeks.reduce((sum, week) => sum + week, 0);
  return (
    <BarChart
      title="Last 12 weeks"
      note={playtime(Math.round(total / 60)) ?? 'Not played'}
      label="Time played per week"
      current={weeks.length - 1}
      bars={weeks.map((seconds, week) => ({
        seconds,
        name: week === weeks.length - 1 ? 'This week' : `Week of ${weekOf(starts[week] ?? 0)}`,
      }))}
      ticks={monthLabels(starts)}
      tall={tall}
    />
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
