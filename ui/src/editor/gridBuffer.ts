import type { GridFrame, GridRun } from "../backend";

/** Which rows must be redrawn after applying a frame. */
export type Damage = { all: true } | { all: false; rows: Set<number> };

/** The frontend's copy of the editor grid. */
export class GridBuffer {
  width = 0;
  height = 0;
  rows: GridRun[][] = [];
  cursor = { row: 0, col: 0 };

  /** Applies a frame and reports what needs redrawing (incl. old/new cursor rows). */
  apply(frame: GridFrame): Damage {
    const previousCursorRow = this.cursor.row;
    this.cursor = frame.cursor;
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
    return { all: false, rows };
  }

  private setRow(row: number, runs: GridRun[]) {
    if (row >= 0 && row < this.height) {
      this.rows[row] = runs;
    }
  }

  /** Text of a cell (" " when unknown). */
  cellText(row: number, col: number): string {
    for (const run of this.rows[row] ?? []) {
      if (col >= run.col && col < run.col + run.cells.length) {
        return run.cells[col - run.col] ?? " ";
      }
    }
    return " ";
  }
}
