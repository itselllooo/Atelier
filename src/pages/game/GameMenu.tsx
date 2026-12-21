import { useState } from 'react';
import { Menu, MenuItem } from '../../components/Menu';
import { Toggle } from '../../components/Toggle';
import {
  directStart,
  openFolder,
  removeGame,
  setDirectStart,
  setHidden,
  type DirectStart,
  type GamePageData,
} from '../../lib/backend';
import { sourceNames } from '../../lib/format';

interface GameMenuProps {
  game: GamePageData['game'];
  onEdit: () => void;
  /** The game left the library. */
  onGone: () => void;
  onError: (reason: unknown) => void;
}

export function GameMenu({ game, onEdit, onGone, onError }: GameMenuProps) {
  const [direct, setDirect] = useState<DirectStart | null>(null);
  const store = sourceNames[game.source];

  return (
    <Menu label="More" onOpen={() => directStart(game.id).then(setDirect, () => setDirect(null))}>
      {(close) => (
        <>
          {direct && (
            <div className="menu-switch">
              <div className="menu-switch-text">
                <p className="menu-switch-title">Start without {store}</p>
                <p className="menu-switch-note">{directNote(direct, store)}</p>
              </div>
              <Toggle
                label={`Start without ${store}`}
                checked={direct.on}
                disabled={direct.needsStore !== null}
                onChange={(on) => {
                  setDirect({ ...direct, on });
                  setDirectStart(game.id, on).catch(onError);
                }}
              />
            </div>
          )}
          <MenuItem
            icon="pencil"
            onClick={() => {
              close();
              onEdit();
            }}
          >
            Edit name and cover
          </MenuItem>
          <MenuItem
            icon="folder"
            onClick={() => {
              close();
              openFolder(game.id).catch(onError);
            }}
          >
            Open folder
          </MenuItem>
          <MenuItem icon="minus" onClick={() => setHidden(game.id, true).then(onGone, onError)}>
            Hide from library
          </MenuItem>
          {game.source === 'custom' && (
            <MenuItem icon="trash" onClick={() => removeGame(game.id).then(onGone, onError)}>
              Remove from library
            </MenuItem>
          )}
        </>
      )}
    </Menu>
  );
}

function directNote(direct: DirectStart, store: string): string {
  switch (direct.needsStore) {
    case 'protection':
      return `This game needs ${store}: its copy protection is built in.`;
    case 'antiCheat':
      return `This game needs ${store} for its anti-cheat.`;
    case 'noProgram':
      return 'Atelier can’t tell which program is the game.';
    default:
      return direct.mayOpenStore
        ? `Uses less memory, but no achievements or cloud saves. The game may still open ${store} itself.`
        : 'Uses less memory, but no achievements or cloud saves.';
  }
}
