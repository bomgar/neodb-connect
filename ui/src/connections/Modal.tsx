import { type ReactNode, useEffect, useId, useRef } from "react";
import { focusableIn, trapTab, useRestoreFocus } from "../focus";

/** Open modals, innermost last: only the topmost one handles keys. */
const openModals: object[] = [];

/**
 * A centered modal dialog; Escape or the backdrop closes it. Like a native
 * dialog, its first control gets focus (once its content is shown, e.g. after
 * loading), Tab stays inside, and focus returns to where it was on close.
 * Modals may stack (e.g. a question while a dialog is open): keys go to the
 * topmost.
 */
export function Modal({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);
  const focused = useRef(false);
  useRestoreFocus();
  useEffect(
    () => () => {
      focused.current = false;
    },
    [],
  );
  // After every render until a control got focus: the content may arrive later.
  useEffect(() => {
    if (!focused.current && dialogRef.current) {
      const first = focusableIn(dialogRef.current)[0];
      if (first) {
        first.focus();
        focused.current = true;
      }
    }
  });
  // Registered once, so a re-rendered modal keeps its place in the stack.
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    const self = {};
    openModals.push(self);
    const onKey = (event: KeyboardEvent) => {
      if (openModals[openModals.length - 1] !== self) {
        return;
      }
      if (event.key === "Escape") {
        close.current();
      } else if (dialogRef.current) {
        trapTab(event, dialogRef.current);
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      openModals.splice(openModals.indexOf(self), 1);
    };
  }, []);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: backdrop click is a mouse shortcut; Escape closes too
    // biome-ignore lint/a11y/useKeyWithClickEvents: Escape is handled on the document
    <div
      className="modal-backdrop"
      data-testid="modal-backdrop"
      onClick={(event) => event.target === event.currentTarget && onClose()}
    >
      <div
        ref={dialogRef}
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
      >
        <h2 id={titleId} className="modal-title">
          {title}
        </h2>
        {children}
      </div>
    </div>
  );
}
