/**
 * Typed access to the Rust backend's Tauri commands. All frontend→backend calls go
 * through this module so they are easy to find and to mock.
 */
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type WorkingDirSource = "default" | "config" | "env";

/** Mirrors `workspace::WorkspaceInfo` in the app crate. */
export type WorkspaceInfo = {
  /** Display form, home abbreviated as `~`. */
  workingDir: string;
  workingDirPath: string;
  workingDirSource: WorkingDirSource;
  configFile: string;
  problems: string[];
};

export type LogLevel = "error" | "warn" | "info" | "debug";

export function getWorkspaceInfo(): Promise<WorkspaceInfo> {
  return invoke<WorkspaceInfo>("workspace_info");
}

export function logToBackend(level: LogLevel, message: string): Promise<void> {
  return invoke<void>("log_frontend", { level, message });
}

/** Mirrors `editor::EditorStatus` in the app crate. */
export type EditorStatus =
  | { state: "starting" }
  | {
      state: "ready";
      version: string;
      nvimPath: string;
      cwd: string;
      /** `vim.g.neodb` as read back from Neovim; null if it did not answer. */
      neodbFlag: boolean | null;
    }
  | { state: "failed"; message: string }
  /** Neovim ended after it was running; `crashed` is false for a normal `:qa`. */
  | { state: "exited"; message: string; crashed: boolean };

export const EDITOR_STATUS_EVENT = "editor-status";

export function getEditorStatus(): Promise<EditorStatus> {
  return invoke<EditorStatus>("editor_status");
}

export function onEditorStatus(handler: (status: EditorStatus) => void): Promise<UnlistenFn> {
  return listen<EditorStatus>(EDITOR_STATUS_EVENT, (event) => handler(event.payload));
}

/** Consecutive cells of one row with the same highlight. Mirrors `grid::Run`. */
export type GridRun = {
  col: number;
  hl: number;
  /** One entry per cell; the right half of a double-width char is "". */
  cells: string[];
};

/** Full content of one row. Mirrors `grid::RowUpdate`. */
export type GridRow = { row: number; runs: GridRun[] };

/** An RGB color as 0xRRGGBB. */
export type Rgb = number;

/** Mirrors `style::DefaultColors`. */
export type DefaultColors = {
  foreground: Rgb | null;
  background: Rgb | null;
  special: Rgb | null;
};

export type Underline = "line" | "curl" | "double" | "dotted" | "dashed";

/** Mirrors `style::HlAttrs` (absent fields are unset / false). */
export type HlAttrs = {
  foreground?: Rgb;
  background?: Rgb;
  special?: Rgb;
  reverse?: boolean;
  bold?: boolean;
  italic?: boolean;
  strikethrough?: boolean;
  underline?: Underline;
};

export type CursorShape = "block" | "horizontal" | "vertical";

/** Mirrors `grid::Cursor`. */
export type GridCursor = {
  row: number;
  col: number;
  shape: CursorShape;
  /** Size of horizontal/vertical cursors in percent of the cell. */
  cellPercentage: number;
  /** Highlight id for the cursor; 0 inverts the cell. */
  attrId: number;
  visible: boolean;
};

/** One update of the editor grid. Mirrors `grid::Frame`. */
export type GridFrame = {
  width: number;
  height: number;
  /** Resized or snapshot: rows not included are blank. */
  reset: boolean;
  rows: GridRow[];
  cursor: GridCursor;
  /** Present when the default colors changed. */
  defaultColors: DefaultColors | null;
  /** Added or changed highlight definitions. */
  highlights: { id: number; attrs: HlAttrs }[];
  /** Present when `guifont` / `linespace` changed. */
  font: FontSettings | null;
};

/** Mirrors `style::FontSettings`. */
export type FontSettings = {
  /** Families in preference order; empty means the app default. */
  families: string[];
  /** Size in points, if set in `guifont`. */
  size: number | null;
  /** Extra pixels between lines. */
  linespace: number;
};

/** A mouse event for `nvim_input_mouse`. Mirrors `editor::MouseInput`. */
export type MouseInput = {
  button: "left" | "right" | "middle" | "wheel";
  action: "press" | "drag" | "release" | "up" | "down" | "left" | "right";
  /** Modifier letters, e.g. "CS" for Ctrl+Shift. */
  modifier: string;
  row: number;
  col: number;
};

/** Attaches the grid renderer: receives a snapshot first, then every frame. */
export function attachEditor(onFrame: (frame: GridFrame) => void): Promise<void> {
  const channel = new Channel<GridFrame>();
  channel.onmessage = onFrame;
  return invoke<void>("editor_attach", { onFrame: channel });
}

/** Sends keys in Neovim notation (e.g. `<C-w>`). */
export function sendEditorInput(keys: string): Promise<void> {
  return invoke<void>("editor_input", { keys });
}

/** Asks Neovim to resize its grid (in cells). */
export function resizeEditor(width: number, height: number): Promise<void> {
  return invoke<void>("editor_resize", { width, height });
}

/** Sends a mouse event to Neovim. */
export function sendEditorMouse(event: MouseInput): Promise<void> {
  return invoke<void>("editor_mouse", { event });
}

/** Installed fonts with Nerd Font icons, to append to the editor's font list. */
export function getFontFallbacks(): Promise<string[]> {
  return invoke<string[]>("editor_font_fallbacks");
}

/** Restarts the embedded Neovim. */
export function restartEditor(): Promise<void> {
  return invoke<void>("editor_restart");
}
