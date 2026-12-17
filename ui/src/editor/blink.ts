import type { CursorBlink, GridCursor } from "../backend";

/** How the cursor is drawn right now. */
export type CursorStyle = "solid" | "hidden" | "hollow";

function sameTiming(a: CursorBlink | null, b: CursorBlink | null): boolean {
  return (
    a === b || (a !== null && b !== null && a.wait === b.wait && a.on === b.on && a.off === b.off)
  );
}

function blinks(timing: CursorBlink | null): timing is CursorBlink {
  return timing !== null && timing.wait > 0 && timing.on > 0 && timing.off > 0;
}

/**
 * The cursor blink cycle of Neovim's `guicursor`: shown for `wait` ms, then hidden
 * for `off` and shown for `on` ms, repeating. `restart` begins a new cycle (cursor
 * shown). A timer only runs while the current mode blinks and blinking is enabled
 * (focused, visible window, no reduced motion); otherwise the cursor stays shown.
 * `onChange` is called whenever the visibility changes.
 */
export class CursorBlinker {
  private timing: CursorBlink | null = null;
  private enabled = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private shown = true;

  constructor(private readonly onChange: (visible: boolean) => void) {}

  /** Whether the cursor is currently in its shown phase. */
  get visible(): boolean {
    return this.shown;
  }

  /** Whether a blink timer is pending. */
  get running(): boolean {
    return this.timer !== null;
  }

  /** Sets the current mode's timing and whether blinking is allowed; restarts on change. */
  configure(timing: CursorBlink | null, enabled: boolean) {
    if (sameTiming(timing, this.timing) && enabled === this.enabled) {
      return;
    }
    this.timing = timing;
    this.enabled = enabled;
    this.restart();
  }

  /** Shows the cursor and starts a new cycle (after a cursor move, mode change or key). */
  restart() {
    this.clear();
    this.setShown(true);
    if (this.enabled && blinks(this.timing)) {
      this.schedule(this.timing.wait, false);
    }
  }

  /** Stops blinking for good (component unmount). */
  dispose() {
    this.clear();
    this.enabled = false;
  }

  private schedule(delay: number, show: boolean) {
    this.timer = setTimeout(() => {
      this.timer = null;
      this.setShown(show);
      const timing = this.timing;
      if (blinks(timing)) {
        this.schedule(show ? timing.on : timing.off, !show);
      }
    }, delay);
  }

  private setShown(shown: boolean) {
    if (shown !== this.shown) {
      this.shown = shown;
      this.onChange(shown);
    }
  }

  private clear() {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
  }
}

/**
 * Whether a new cursor state restarts the blink cycle: it moved or the mode's
 * cursor changed (frames that only redraw text, e.g. a status line, do not).
 */
export function restartsBlink(previous: GridCursor, next: GridCursor): boolean {
  return (
    previous.row !== next.row ||
    previous.col !== next.col ||
    previous.shape !== next.shape ||
    previous.cellPercentage !== next.cellPercentage ||
    previous.attrId !== next.attrId ||
    !sameTiming(previous.blink, next.blink)
  );
}

/** The cursor style for the editor's focus and the blink phase. */
export function cursorStyle(focused: boolean, blinkVisible: boolean): CursorStyle {
  if (!focused) {
    return "hollow";
  }
  return blinkVisible ? "solid" : "hidden";
}
