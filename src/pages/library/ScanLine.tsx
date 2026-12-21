import type { ScanProgress } from '../../lib/backend';
import { sourceNames } from '../../lib/format';

/** "Steam is done. Checking Epic Games…", with a bar. */
export function ScanLine({ progress }: { progress: ScanProgress | null }) {
  if (!progress) return null;
  const current = progress.current === 'custom' ? 'your games' : progress.current && sourceNames[progress.current];
  const text = [
    progress.previous && `${sourceNames[progress.previous]} is done.`,
    current && `Checking ${current}…`,
  ]
    .filter(Boolean)
    .join(' ');
  return (
    <div className="scan-line">
      <p className="scan-line-text" role="status">
        {text}
      </p>
      <div
        className="scan-line-track"
        role="progressbar"
        aria-label="Looking for games"
        aria-valuemin={0}
        aria-valuemax={progress.total}
        aria-valuenow={progress.done}
      >
        <div
          className="scan-line-fill"
          style={{ transform: `scaleX(${Math.max(progress.done, 0.4) / progress.total})` }}
        />
      </div>
      <p className="scan-line-count">
        {progress.done} of {progress.total} sources
      </p>
    </div>
  );
}
