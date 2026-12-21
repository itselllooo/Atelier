import './StatTile.css';

interface StatTileProps {
  label: string;
  value: string;
  note: string;
}

export function StatTile({ label, value, note }: StatTileProps) {
  return (
    <div className="stat-tile">
      <p className="stat-tile-label">{label}</p>
      <p className="stat-tile-value">{value}</p>
      <p className="stat-tile-note">{note}</p>
    </div>
  );
}
