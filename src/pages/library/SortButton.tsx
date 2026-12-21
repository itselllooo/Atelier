import { Icon } from '../../icons/Icon';
import type { Sort } from '../../lib/backend';
import './SortButton.css';

const labels: Record<Sort, string> = {
  lastPlayed: 'Last played',
  name: 'Name',
  playtime: 'Playtime',
  recentlyAdded: 'Recently added',
};

interface SortButtonProps {
  value: Sort;
  onChange: (sort: Sort) => void;
}

/** Looks like a button; underneath is the browser's own menu, which works with
 * the keyboard and screen readers as is. */
export function SortButton({ value, onChange }: SortButtonProps) {
  return (
    <label className="sort-button" title="Sort by">
      <Icon name="arrow-up-down" size={16} />
      <span aria-hidden="true">{labels[value]}</span>
      <select
        aria-label="Sort by"
        value={value}
        onChange={(event) => {
          const picked = (Object.keys(labels) as Sort[]).find((sort) => sort === event.target.value);
          if (picked) onChange(picked);
        }}
      >
        {(Object.keys(labels) as Sort[]).map((sort) => (
          <option key={sort} value={sort}>
            {labels[sort]}
          </option>
        ))}
      </select>
    </label>
  );
}
