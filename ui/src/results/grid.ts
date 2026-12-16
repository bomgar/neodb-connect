import type { Cell, ResultColumn } from "../backend";

export const ROW_HEIGHT = 22;
/** Rows rendered beyond the visible ones, above and below. */
export const OVERSCAN = 10;
/** Fetch more rows when the view gets this close to the loaded end. */
export const PREFETCH_ROWS = 50;

/** Rows `[start, end)` to render for a scroll position. */
export function visibleRange(
  scrollTop: number,
  viewportHeight: number,
  total: number,
  rowHeight = ROW_HEIGHT,
  overscan = OVERSCAN,
): { start: number; end: number } {
  const first = Math.floor(Math.max(0, scrollTop) / rowHeight);
  const count = Math.ceil(Math.max(0, viewportHeight) / rowHeight) + 1;
  const start = Math.max(0, first - overscan);
  const end = Math.min(total, first + count + overscan);
  return { start: Math.min(start, end), end };
}

/** Whether the rows up to `end` come close enough to `total` to fetch more. */
export function shouldFetchMore(end: number, total: number, prefetch = PREFETCH_ROWS): boolean {
  return total - end <= prefetch;
}

const CHAR_WIDTH = 7.5;
const PADDING = 16;
const MIN_WIDTH = 48;
const MAX_WIDTH = 360;
/** Rows sampled to size columns. */
const SAMPLE = 200;

/** Column widths in pixels, from the header and a sample of the rows. */
export function columnWidths(columns: ResultColumn[], rows: Cell[][]): number[] {
  return columns.map((column, i) => {
    let longest = column.name.length;
    for (const row of rows.slice(0, SAMPLE)) {
      longest = Math.max(longest, display(row[i] ?? null).length);
    }
    return Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, longest * CHAR_WIDTH + PADDING)));
  });
}

/** Width of the row-number column for `total` rows (generous: digits in the UI
 * font can be wider than in the grid's monospace font). */
export function rowNumberWidth(total: number): number {
  return Math.round(Math.max(3, String(Math.max(1, total)).length) * 9 + 24);
}

/** A cell's text in the grid: one line (line breaks shown as ↵). */
export function display(cell: Cell): string {
  if (cell === null) {
    return "NULL";
  }
  return cell.includes("\n") ? cell.replaceAll(/\r?\n/g, "↵") : cell;
}

/** CSS classes for a cell of a column. */
export function cellClass(cell: Cell, column: ResultColumn | undefined): string {
  if (cell === null) {
    return "cell cell--null";
  }
  return `cell cell--${column?.kind ?? "text"}`;
}

export const MIN_RESIZE_WIDTH = 32;
export const MAX_RESIZE_WIDTH = 2000;

/** A column's width after dragging its edge by `delta` pixels. */
export function resizedWidth(start: number, delta: number): number {
  return Math.round(Math.min(MAX_RESIZE_WIDTH, Math.max(MIN_RESIZE_WIDTH, start + delta)));
}

/**
 * The scroll position that brings row `index` into view (below the sticky header
 * of one row height), or `scrollTop` if it is visible already.
 */
export function scrollToRow(
  index: number,
  scrollTop: number,
  viewportHeight: number,
  rowHeight = ROW_HEIGHT,
): number {
  const top = index * rowHeight;
  const bottom = top + 2 * rowHeight; // The row plus the header above the rows.
  if (top < scrollTop) {
    return top;
  }
  if (bottom > scrollTop + viewportHeight) {
    return Math.max(0, bottom - viewportHeight);
  }
  return scrollTop;
}

/** A value for the row detail view: JSON indented, everything else as it is. */
export function detailText(cell: Cell, column: ResultColumn | undefined): string {
  if (cell === null) {
    return "NULL";
  }
  if (column?.kind === "json") {
    try {
      return JSON.stringify(JSON.parse(cell), null, 2);
    } catch {
      return cell; // Cut or otherwise not parseable: show it unchanged.
    }
  }
  return cell;
}
