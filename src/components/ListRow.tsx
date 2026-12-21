import type { ReactNode } from 'react';
import './ListRow.css';

/** The rounded box around a set of rows. */
export function ListGroup({ children }: { children: ReactNode }) {
  return <div className="list-group">{children}</div>;
}

interface ListRowProps {
  title: string;
  description?: string;
  /** An icon or a store badge. */
  leading?: ReactNode;
  /** A toggle, a button or a select. */
  trailing?: ReactNode;
}

export function ListRow({ title, description, leading, trailing }: ListRowProps) {
  return (
    <div className="list-row">
      {leading && <div className="list-row-leading">{leading}</div>}
      <div className="list-row-text">
        <p>{title}</p>
        {description && <p className="list-row-description">{description}</p>}
      </div>
      {trailing}
    </div>
  );
}
