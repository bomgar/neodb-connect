import type { DefaultColors, GridCursor, GridFrame, GridRun, HlAttrs } from "../backend";

/** Which rows must be redrawn after applying a frame. */
export type Damage = { all: true } | { all: false; rows: Set<number> };

export const INITIAL_CURSOR: GridCursor = {
  row: 0,
  col: 0,
  shape: "block",
  cellPercentage: 100,
  attrId: 0,
  visible: true,
  blink: null,
};

/** The frontend's copy of the editor grid, its highlights and colors. */
export class GridBuffer {
  width = 0;
  height = 0;
  rows: GridRun[][] = [];
  cursor: GridCursor = INITIAL_CURSOR;
  highlights = new Map<number, HlAttrs>();
  defaultColors: DefaultColors = { foreground: null, background: null, special: null };

  /** Applies a frame and reports what needs redrawing (incl. old/new cursor rows). */
  apply(frame: GridFrame): Damage {
    const previousCursorRow = this.cursor.row;
    this.cursor = frame.cursor;
    for (const { id, attrs } of frame.highlights) {
      this.highlights.set(id, attrs);
    }
    if (frame.defaultColors) {
      this.defaultColors = frame.defaultColors;
    }
    const restyled = frame.highlights.length > 0 || frame.defaultColors !== null;
    if (frame.reset || frame.width !== this.width || frame.height !== this.height) {
      this.width = frame.width;
      this.height = frame.height;
      this.rows = Array.from({ length: frame.height }, () => []);
      for (const row of frame.rows) {
        this.setRow(row.row, row.runs);
      }
      return { all: true };
    }
    const rows = new Set<number>([previousCursorRow, frame.cursor.row]);
    for (const row of frame.rows) {
      this.setRow(row.row, row.runs);
      rows.add(row.row);
    }
    return restyled ? { all: true } : { all: false, rows };
  }

  private setRow(row: number, runs: GridRun[]) {
    if (row >= 0 && row < this.height) {
      this.rows[row] = runs;
    }
  }

  /** Text and highlight of a cell (blank with highlight 0 when unknown). */
  cell(row: number, col: number): { text: string; hl: number } {
    for (const run of this.rows[row] ?? []) {
      if (col >= run.col && col < run.col + run.cells.length) {
        return { text: run.cells[col - run.col] ?? " ", hl: run.hl };
      }
    }
    return { text: " ", hl: 0 };
  }

  /** Attributes of a highlight id (empty for unknown ids and 0). */
  attrs(hl: number): HlAttrs {
    return this.highlights.get(hl) ?? {};
  }
}
