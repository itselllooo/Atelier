import { useState, type ReactNode } from 'react';
import { CoverFallback } from '../components/CoverFallback';
import { StoreBadge, type StoreId } from '../components/StoreBadge';
import { Icon, type IconName } from '../icons/Icon';
import { pickFile, previewUrl, type CoverChoice } from '../lib/backend';

export interface Cover {
  choice: CoverChoice;
  /** A newly chosen file, not one saved before. */
  picture: string | null;
  /** Goes up with each new file, so the preview reloads. */
  version: number;
}

interface CoverChoicesProps {
  value: Cover;
  onChange: (cover: Cover) => void;
  /** The user has a picture from before. */
  hasPicture?: boolean;
}

/** Automatic, the plain cover, or the user's own picture. */
export function CoverChoices({ value, onChange, hasPicture = false }: CoverChoicesProps) {
  const choosePicture = () => {
    pickFile('picture').then(
      (path) => {
        if (path) onChange({ choice: 'picture', picture: path, version: value.version + 1 });
      },
      () => undefined,
    );
  };
  const pick = (choice: CoverChoice) => onChange({ ...value, choice });
  return (
    <fieldset className="add-game-choices">
      <legend className="field-label">Cover art</legend>
      <Choice icon="search" selected={value.choice === 'auto'} onClick={() => pick('auto')}>
        Find it for me
      </Choice>
      <Choice icon="file" selected={value.choice === 'plain'} onClick={() => pick('plain')}>
        Title on plain cover
      </Choice>
      <Choice
        icon="image"
        selected={value.choice === 'picture'}
        // Pressing it again chooses a different picture.
        onClick={() =>
          value.choice !== 'picture' && (hasPicture || value.picture)
            ? pick('picture')
            : choosePicture()
        }
      >
        {value.choice === 'picture' ? 'Change picture' : 'Choose a picture'}
      </Choice>
    </fieldset>
  );
}

function Choice({
  icon,
  selected,
  onClick,
  children,
}: {
  icon: IconName;
  selected: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button type="button" className="choice" aria-pressed={selected} onClick={onClick}>
      <Icon name={selected ? 'check' : icon} size={16} />
      {children}
    </button>
  );
}

interface CoverPreviewProps {
  title: string;
  store: StoreId;
  cover: Cover;
  /** The cover the game has now, if it has one that fits the choice. */
  current?: string;
  note: string;
}

/** The real card, updated while the user types. */
export function CoverPreview({ title, store, cover, current, note }: CoverPreviewProps) {
  const [failed, setFailed] = useState<string>();
  const image =
    cover.choice === 'plain'
      ? undefined
      : cover.choice === 'picture' && cover.picture
        ? previewUrl(200, cover.version)
        : current;
  return (
    <div className="add-game-preview" aria-hidden="true">
      <div className="add-game-cover">
        {image && image !== failed ? (
          <img src={image} alt="" onError={() => setFailed(image)} />
        ) : (
          <CoverFallback title={title || 'Untitled'} />
        )}
        <span className="add-game-badge">
          <StoreBadge store={store} variant="logo" />
        </span>
      </div>
      <p className="add-game-preview-title">{title || 'Untitled'}</p>
      <p className="add-game-preview-note">{note}</p>
    </div>
  );
}
