import { useEffect, useRef, type ReactNode } from 'react';
import './Dialog.css';

interface DialogProps {
  /** The id of the dialog's heading. */
  labelledBy: string;
  onClose: () => void;
  /** For photos and videos. */
  wide?: boolean;
  children: ReactNode;
}

/** A modal dialog over the page. The browser's own <dialog> keeps focus inside
 * it, closes it with Esc and hides the page from screen readers. Mount it to
 * open it. Focus starts on the element marked `data-autofocus`. */
export function Dialog({ labelledBy, onClose, wide = false, children }: DialogProps) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    if (dialog && !dialog.open) dialog.showModal();
    dialog?.querySelector<HTMLElement>('[data-autofocus]')?.focus();
    return () => dialog?.close();
  }, []);

  return (
    <dialog
      ref={ref}
      className={wide ? 'dialog dialog-wide' : 'dialog'}
      aria-labelledby={labelledBy}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      {children}
    </dialog>
  );
}
