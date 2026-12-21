// Two short steps: choose a file (drop it, browse, or pick a shortcut), then
// check the name and cover. The card on the left is the real card.
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { isTauri } from '@tauri-apps/api/core';
import { useEffect, useId, useState } from 'react';
import { Button } from '../components/Button';
import { CoverFallback } from '../components/CoverFallback';
import { Dialog } from '../components/Dialog';
import { Field } from '../components/Field';
import { IconButton } from '../components/IconButton';
import { StoreBadge } from '../components/StoreBadge';
import { Icon, type IconName } from '../icons/Icon';
import {
  addGame,
  inspectGameFile,
  pickFile,
  previewUrl,
  type FileProblem,
  type GameFile,
} from '../lib/backend';
import './AddGameDialog.css';

interface AddGameDialogProps {
  onClose: () => void;
  onAdded: (id: number, title: string) => void;
  /** Starts at the second step with this file. */
  initialFile?: GameFile;
}

export function AddGameDialog({ onClose, onAdded, initialFile }: AddGameDialogProps) {
  const headingId = useId();
  const [file, setFile] = useState<GameFile | undefined>(initialFile);

  // Each step starts with focus on its main control.
  useEffect(() => {
    document.querySelector<HTMLElement>("dialog[open] [data-autofocus]")?.focus();
  }, [file]);

  return (
    <Dialog labelledBy={headingId} onClose={onClose}>
      {file ? (
        <Details
          headingId={headingId}
          file={file}
          onBack={() => setFile(undefined)}
          onClose={onClose}
          onAdded={onAdded}
        />
      ) : (
        <ChooseFile headingId={headingId} onChosen={setFile} onClose={onClose} />
      )}
    </Dialog>
  );
}

function Heading({ id, title, step, onClose }: { id: string; title: string; step: number; onClose: () => void }) {
  return (
    <div className="add-game-heading">
      <h2 id={id} className="add-game-title">
        {title}
      </h2>
      <p className="add-game-step">Step {step} of 2</p>
      <IconButton icon="x" label="Close" onClick={onClose} />
    </div>
  );
}

function ChooseFile({
  headingId,
  onChosen,
  onClose,
}: {
  headingId: string;
  onChosen: (file: GameFile) => void;
  onClose: () => void;
}) {
  const [problem, setProblem] = useState<FileProblem>();
  const [over, setOver] = useState(false);

  const inspect = (path: string) => {
    inspectGameFile(path).then(onChosen, (reason: FileProblem | string) =>
      setProblem(
        typeof reason === 'string' ? { title: 'This file can’t be added', detail: reason } : reason,
      ),
    );
  };

  const browse = () => {
    pickFile('game').then((path) => path && inspect(path), () => undefined);
  };

  // Files dropped on the window arrive as paths from Windows.
  useEffect(() => {
    if (!isTauri()) return;
    let stop: (() => void) | undefined;
    let cancelled = false;
    getCurrentWebview()
      .onDragDropEvent((event) => {
        const { type } = event.payload;
        if (type === 'enter' || type === 'over') setOver(true);
        else if (type === 'leave') setOver(false);
        else {
          setOver(false);
          const [first] = event.payload.paths;
          if (first) inspect(first);
        }
      })
      .then((unlisten) => {
        if (cancelled) unlisten();
        else stop = unlisten;
      }, () => undefined);
    return () => {
      cancelled = true;
      stop?.();
    };
    // Listens once: `inspect` only uses state setters and `onChosen`.
  }, []);

  return (
    <div className="add-game">
      <Heading id={headingId} title="Add a game" step={1} onClose={onClose} />
      <div className={`drop-area${over ? ' drop-area-over' : ''}${problem ? ' drop-area-problem' : ''}`}>
        {problem ? (
          <>
            <span className="drop-area-problem-icon">
              <Icon name="circle-x" size={28} />
            </span>
            <p className="drop-area-title" role="alert">
              {problem.title}
            </p>
            <p className="drop-area-text">{problem.detail}</p>
            <Button kind="primary" onClick={browse}>
              Choose another file
            </Button>
          </>
        ) : (
          <>
            <Icon name="file" size={28} />
            <p className="drop-area-title">Drop an .exe or a shortcut here</p>
            <p className="drop-area-text">You can also pick the file yourself.</p>
            <Button kind="primary" onClick={browse} data-autofocus>
              Browse files
            </Button>
          </>
        )}
      </div>
      <p className="add-game-note">Atelier only reads the file’s name. It never changes your games.</p>
    </div>
  );
}

function Details({
  headingId,
  file,
  onBack,
  onClose,
  onAdded,
}: {
  headingId: string;
  file: GameFile;
  onBack: () => void;
  onClose: () => void;
  onAdded: (id: number, title: string) => void;
}) {
  const [name, setName] = useState(file.name);
  const [args, setArgs] = useState(file.args ?? '');
  const [picture, setPicture] = useState<string>();
  const [pictureVersion, setPictureVersion] = useState(0);
  const [error, setError] = useState<string>();
  const [saving, setSaving] = useState(false);
  const isProgram = !file.target.includes('://');
  const title = name.trim();

  const choosePicture = () => {
    pickFile('picture').then((path) => {
      if (!path) return;
      setPicture(path);
      setPictureVersion((n) => n + 1);
    }, () => undefined);
  };

  const add = () => {
    if (!title) {
      setError('Give the game a name.');
      return;
    }
    setSaving(true);
    addGame({
      title,
      target: file.target,
      args: isProgram && args.trim() ? args.trim() : null,
      workingDir: file.workingDir,
      cover: picture ?? null,
    }).then(
      (id) => onAdded(id, title),
      (reason: unknown) => {
        setSaving(false);
        setError(String(reason));
      },
    );
  };

  return (
    <form
      className="add-game"
      onSubmit={(event) => {
        event.preventDefault();
        add();
      }}
    >
      <Heading id={headingId} title="Name and cover" step={2} onClose={onClose} />
      <div className="add-game-columns">
        <div className="add-game-preview" aria-hidden="true">
          <div className="add-game-cover">
            {picture ? (
              <img src={previewUrl(200, pictureVersion)} alt="" />
            ) : (
              <CoverFallback title={title || 'Untitled'} />
            )}
            <span className="add-game-badge">
              <StoreBadge store="custom" variant="logo" />
            </span>
          </div>
          <p className="add-game-preview-title">{title || 'Untitled'}</p>
          <p className="add-game-preview-note">Live preview</p>
        </div>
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
          <div className="add-game-file">
            <Field label="File" value={file.file} readOnly />
            <Button onClick={onBack}>Change</Button>
          </div>
          <fieldset className="add-game-choices">
            <legend className="field-label">Cover art</legend>
            <Choice
              icon="check"
              label="Title on plain cover"
              selected={!picture}
              onClick={() => setPicture(undefined)}
            />
            <Choice
              icon="image"
              label={picture ? 'Your picture' : 'Choose a picture'}
              selected={Boolean(picture)}
              onClick={choosePicture}
            />
          </fieldset>
          {isProgram && (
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
        <Button kind="ghost" icon="arrow-left" onClick={onBack}>
          Back
        </Button>
        <span className="add-game-footer-space" />
        <Button onClick={onClose}>Cancel</Button>
        <Button kind="primary" type="submit" disabled={saving}>
          Add to library
        </Button>
      </div>
    </form>
  );
}

function Choice({
  icon,
  label,
  selected,
  onClick,
}: {
  icon: IconName;
  label: string;
  selected: boolean;
  onClick: () => void;
}) {
  return (
    <button type="button" className="choice" aria-pressed={selected} onClick={onClick}>
      <Icon name={selected ? 'check' : icon} size={16} />
      {label}
    </button>
  );
}
