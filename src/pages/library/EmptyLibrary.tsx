import { Button } from '../../components/Button';
import { ListGroup, ListRow } from '../../components/ListRow';
import { Icon } from '../../icons/Icon';
import type { Overview } from '../../lib/backend';
import { sourceNames } from '../../lib/format';

interface EmptyLibraryProps {
  sources: Overview['sources'];
  onAddGame: () => void;
  onScan: () => void;
  onFindSteam: () => void;
}

export function EmptyLibrary({ sources, onAddGame, onScan, onFindSteam }: EmptyLibraryProps) {
  return (
    <div className="empty-library">
      <div className="empty-library-message">
        <h2 className="message-title">No installed games yet</h2>
        <p className="message-text">
          Atelier looked through your stores and found nothing installed. Install a game from a
          store below, or add any .exe yourself.
        </p>
      </div>
      <div className="empty-library-actions">
        <Button kind="primary" size="large" icon="plus" onClick={onAddGame}>
          Add a game
        </Button>
        <Button size="large" icon="refresh" onClick={onScan}>
          Scan again
        </Button>
      </div>
      {sources.length > 0 && (
        <div className="empty-library-stores">
          <ListGroup>
            {sources.map(({ source, state }) => {
              const found = state === 'found';
              return (
                <ListRow
                  key={source}
                  title={sourceNames[source]}
                  description={found ? 'Connected, no games installed' : 'Not found on this PC'}
                  trailing={
                    found ? (
                      <span className="empty-library-found" title="Connected">
                        <Icon name="check" size={20} />
                      </span>
                    ) : source === 'steam' ? (
                      <Button onClick={onFindSteam}>Find</Button>
                    ) : undefined
                  }
                />
              );
            })}
          </ListGroup>
        </div>
      )}
    </div>
  );
}
