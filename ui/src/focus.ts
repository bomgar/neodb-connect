import { useEffect, useRef } from "react";

const FOCUSABLE = [
  "input:not(:disabled)",
  "select:not(:disabled)",
  "textarea:not(:disabled)",
  "button:not(:disabled)",
  "a[href]",
  '[tabindex]:not([tabindex="-1"])',
].join(", ");

/** The controls in `root` that Tab reaches, in document order. */
export function focusableIn(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE));
}

/**
 * Keeps Tab / Shift+Tab inside `root`: wraps around at either end and pulls
 * focus back in when it is outside. Returns whether the key was handled.
 */
export function trapTab(event: KeyboardEvent, root: HTMLElement): boolean {
  if (event.key !== "Tab") {
    return false;
  }
  const controls = focusableIn(root);
  const first = controls[0];
  const last = controls[controls.length - 1];
  if (!first || !last) {
    event.preventDefault(); // Nothing to reach inside: stay put.
    return true;
  }
  const active = document.activeElement;
  let target: HTMLElement | undefined;
  if (!(active instanceof Node) || !root.contains(active)) {
    target = event.shiftKey ? last : first;
  } else if (event.shiftKey && active === first) {
    target = last;
  } else if (!event.shiftKey && active === last) {
    target = first;
  }
  if (target) {
    event.preventDefault();
    target.focus();
  }
  return true;
}

/**
 * Remembers the focused element when the component mounts and gives focus back
 * to it on unmount, if it is still in the document and focus was lost (went
 * away with the component) rather than moved somewhere on purpose.
 */
export function useRestoreFocus() {
  // Kept across StrictMode's simulated remount (focus has moved inside by then).
  const previous = useRef<Element | null | undefined>(undefined);
  useEffect(() => {
    if (previous.current === undefined) {
      previous.current = document.activeElement;
    }
    return () => {
      const target = previous.current;
      const lost = document.activeElement === null || document.activeElement === document.body;
      if (lost && target instanceof HTMLElement && target.isConnected) {
        target.focus();
      }
    };
  }, []);
}
