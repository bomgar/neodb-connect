import type { GridFrame } from "../backend";

/** A frame whose rows are plain text (one run per row, highlight 0). */
export function textFrame(
  lines: string[],
  opts: { width?: number; reset?: boolean; cursor?: { row: number; col: number } } = {},
): GridFrame {
  const width = opts.width ?? Math.max(1, ...lines.map((l) => l.length));
  return {
    width,
    height: lines.length,
    reset: opts.reset ?? true,
    cursor: opts.cursor ?? { row: 0, col: 0 },
    rows: lines.map((line, row) => ({
      row,
      runs: [{ col: 0, hl: 0, cells: [...line.padEnd(width)] }],
    })),
  };
}
