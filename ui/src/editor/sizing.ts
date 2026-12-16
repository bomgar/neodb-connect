import type { CellMetrics } from "./renderer";

/** Upper bound for either grid dimension, against absurd pane sizes. */
const MAX_CELLS = 1000;

/** How many whole cells fit into a pane of the given pixel size (null if none). */
export function gridSizeFor(
  pixelWidth: number,
  pixelHeight: number,
  m: CellMetrics,
): { cols: number; rows: number } | null {
  if (m.width <= 0 || m.height <= 0) {
    return null;
  }
  const cols = Math.min(MAX_CELLS, Math.floor(pixelWidth / m.width));
  const rows = Math.min(MAX_CELLS, Math.floor(pixelHeight / m.height));
  return cols >= 1 && rows >= 1 ? { cols, rows } : null;
}
