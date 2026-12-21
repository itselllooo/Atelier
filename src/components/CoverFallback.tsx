import './CoverFallback.css';

/** The plain cover of a game without artwork: its name, with the line and dot. */
export function CoverFallback({ title }: { title: string }) {
  return (
    <span className="cover-fallback" aria-hidden="true">
      <span className="cover-fallback-title">{title}</span>
    </span>
  );
}
