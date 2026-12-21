import { useId } from 'react';
import './Tabs.css';

export interface TabOption<Value extends string> {
  value: Value;
  label: string;
  count?: number;
}

interface TabsProps<Value extends string> {
  /** Names the group for screen readers, for example "Store". */
  label: string;
  options: readonly TabOption<Value>[];
  value: Value;
  onChange: (value: Value) => void;
}

/** Picks one of a few options. Built on radio buttons, so the arrow keys work. */
export function Tabs<Value extends string>({ label, options, value, onChange }: TabsProps<Value>) {
  const name = useId();
  return (
    <div className="tabs" role="radiogroup" aria-label={label}>
      {options.map((option) => (
        <label key={option.value} className="tab">
          <input
            type="radio"
            className="visually-hidden"
            name={name}
            checked={option.value === value}
            onChange={() => onChange(option.value)}
          />
          {option.label}
          {option.count !== undefined && <span className="tab-count">{option.count}</span>}
        </label>
      ))}
    </div>
  );
}
