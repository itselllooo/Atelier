interface MessageProps {
  title: string;
  children: string;
}

/** A centered message for a page that has nothing to show. */
export function Message({ title, children }: MessageProps) {
  return (
    <div className="message">
      <h2 className="message-title">{title}</h2>
      <p className="message-text">{children}</p>
    </div>
  );
}
