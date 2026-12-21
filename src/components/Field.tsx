import { useId, type ComponentProps } from 'react';
import { Icon, type IconName } from '../icons/Icon';
import './Field.css';

interface FieldProps extends Omit<ComponentProps<'input'>, 'className' | 'id'> {
  label: string;
  /** Keeps the label for screen readers only, for example in a search box. */
  hideLabel?: boolean;
  icon?: IconName;
  /** What's wrong and how to fix it. */
  error?: string;
}

export function Field({ label, hideLabel, icon, error, ...rest }: FieldProps) {
  const id = useId();
  const errorId = `${id}-error`;
  return (
    <div className="field">
      <label htmlFor={id} className={hideLabel ? 'visually-hidden' : 'field-label'}>
        {label}
      </label>
      <div className="field-box">
        {icon && <Icon name={icon} size={16} />}
        <input
          id={id}
          className="field-input"
          aria-invalid={error ? true : undefined}
          aria-describedby={error ? errorId : undefined}
          {...rest}
        />
      </div>
      {error && (
        <p id={errorId} className="field-error">
          <Icon name="circle-x" size={16} />
          {error}
        </p>
      )}
    </div>
  );
}
