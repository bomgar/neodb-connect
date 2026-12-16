import type { GridCursor, GridFrame } from "../backend";
import { INITIAL_CURSOR } from "../editor/gridBuffer";

/** A frame whose rows are plain text (one run per row, highlight 0). */
export function textFrame(
  lines: string[],
  opts: {
    width?: number;
    reset?: boolean;
    cursor?: Partial<GridCursor>;
    hl?: number;
  } & Partial<Pick<GridFrame, "defaultColors" | "highlights" | "font">> = {},
): GridFrame {
  const width = opts.width ?? Math.max(1, ...lines.map((l) => l.length));
  return {
    width,
    height: lines.length,
    reset: opts.reset ?? true,
    cursor: { ...INITIAL_CURSOR, ...opts.cursor },
    defaultColors: opts.defaultColors ?? null,
    highlights: opts.highlights ?? [],
    font: opts.font ?? null,
    rows: lines.map((line, row) => ({
      row,
      runs: [{ col: 0, hl: opts.hl ?? 0, cells: [...line.padEnd(width)] }],
    })),
  };
}
