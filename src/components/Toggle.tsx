import { Icon } from '../icons/Icon';
import './Toggle.css';

interface ToggleProps {
  /** Says what it turns on, for screen readers. */
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}

export function Toggle({ label, checked, onChange, disabled }: ToggleProps) {
  return (
    <button
      type="button"
      className="toggle"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
    >
      <span className="toggle-knob">
        <Icon name="check" size={12} />
      </span>
    </button>
  );
}
