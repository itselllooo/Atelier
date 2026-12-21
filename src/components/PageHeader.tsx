import type { ReactNode } from 'react';
import './PageHeader.css';

interface PageHeaderProps {
  title: string;
  /** Next to the title, like "14 games". */
  note?: string;
  /** Search, sort and buttons, on the right. */
  children?: ReactNode;
}

export function PageHeader({ title, note, children }: PageHeaderProps) {
  return (
    <header className="page-header">
      <div className="page-header-title">
        <h1 id="page-title" className="page-title">
          {title}
        </h1>
        {note && <p className="page-note">{note}</p>}
      </div>
      {children && <div className="page-header-actions">{children}</div>}
    </header>
  );
}
