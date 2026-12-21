import { useEffect, useState } from 'react';
import { memoryInUse } from '../lib/backend';

const REFRESH_MS = 10_000;

/** Atelier's own memory use. It only measures while the window is visible. */
export function MemoryReadout() {
  const [megabytes, setMegabytes] = useState<number>();

  useEffect(() => {
    let timer: number | undefined;

    const measure = () => {
      memoryInUse().then(
        (bytes) => setMegabytes(bytes === null ? undefined : Math.round(bytes / 1024 ** 2)),
        // Not worth interrupting anyone: the number just isn't shown.
        () => setMegabytes(undefined),
      );
    };
    const follow = () => {
      window.clearInterval(timer);
      if (document.hidden) return;
      measure();
      timer = window.setInterval(measure, REFRESH_MS);
    };

    follow();
    document.addEventListener('visibilitychange', follow);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', follow);
    };
  }, []);

  // Keeps its place while empty, so nothing jumps.
  return (
    <div className="memory" title="Memory Atelier is using right now">
      <p className="memory-amount">{megabytes === undefined ? '–' : `${megabytes} MB`}</p>
      <p>in use</p>
    </div>
  );
}
