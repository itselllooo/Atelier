import { useId, useState } from 'react';
import { CoverChoices, CoverPreview, type Cover } from '../../add-game/CoverChoices';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Field } from '../../components/Field';
import { IconButton } from '../../components/IconButton';
import { artworkUrl, editGame, type GamePageData } from '../../lib/backend';
import '../../add-game/AddGameDialog.css';

interface EditGameDialogProps {
  game: GamePageData['game'];
  onClose: () => void;
  onSaved: () => void;
}

export function EditGameDialog({ game, onClose, onSaved }: EditGameDialogProps) {
  const headingId = useId();
  const [name, setName] = useState(game.title);
  const [args, setArgs] = useState(game.args ?? '');
  const [cover, setCover] = useState<Cover>({
    choice: game.coverChoice,
    picture: null,
    version: 0,
  });
  const [error, setError] = useState<string>();
  // Start options only make sense for a program.
  const hasOptions = game.source === 'custom' && !game.target.includes('://');
  const title = name.trim();

  const save = () => {
    if (!title) {
      setError('Give the game a name.');
      return;
    }
    editGame(game.id, {
      title,
      cover: cover.choice,
      picture: cover.choice === 'picture' ? cover.picture : null,
      args: hasOptions && args.trim() ? args.trim() : null,
    }).then(onSaved, (reason: unknown) => setError(String(reason)));
  };

  return (
    <Dialog labelledBy={headingId} onClose={onClose}>
      <form
        className="add-game"
        onSubmit={(event) => {
          event.preventDefault();
          save();
        }}
      >
        <div className="add-game-heading">
          <h2 id={headingId} className="add-game-title">
            Edit name and cover
          </h2>
          <IconButton icon="x" label="Close" onClick={onClose} />
        </div>
        <div className="add-game-columns">
          <CoverPreview
            title={title}
            store={game.source}
            cover={cover}
            // The saved cover only fits the choice it was made with.
            current={
              game.cover && cover.choice === game.coverChoice
                ? artworkUrl(game.id, 'cover', game.cover, 200)
                : undefined
            }
            note={
              cover.choice === 'auto' && game.coverChoice !== 'auto'
                ? 'Looks for a cover after saving'
                : 'Live preview'
            }
          />
          <div className="add-game-fields">
            <Field
              label="Name"
              value={name}
              onChange={(event) => {
                setName(event.target.value);
                setError(undefined);
              }}
              error={error}
              data-autofocus
            />
            <CoverChoices
              value={cover}
              onChange={setCover}
              hasPicture={game.coverChoice === 'picture'}
            />
            {hasOptions && (
              <Field
                label="Start options"
                placeholder="Optional, for example -windowed"
                value={args}
                onChange={(event) => setArgs(event.target.value)}
              />
            )}
          </div>
        </div>
        <div className="add-game-footer">
          <span className="add-game-footer-space" />
          <Button onClick={onClose}>Cancel</Button>
          <Button kind="primary" type="submit">
            Save
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
