import type { Damage, GridBuffer } from "./gridBuffer";

/** The subset of the 2D canvas API the renderer uses (easy to fake in tests). */
export type DrawContext = {
  font: string;
  fillStyle: string | CanvasGradient | CanvasPattern;
  textBaseline: CanvasTextBaseline;
  fillRect(x: number, y: number, w: number, h: number): void;
  fillText(text: string, x: number, y: number): void;
  measureText(text: string): { width: number };
  setTransform(a: number, b: number, c: number, d: number, e: number, f: number): void;
};

export type FontSpec = { family: string; size: number };

export type CellMetrics = { width: number; height: number; font: string };

export type Colors = { foreground: string; background: string; cursor: string };

export const DEFAULT_FONT: FontSpec = {
  family: 'ui-monospace, "JetBrains Mono", "DejaVu Sans Mono", Menlo, monospace',
  size: 14,
};

/** Measures one cell of the given monospace font. */
export function measureCell(ctx: DrawContext, font: FontSpec): CellMetrics {
  const css = `${font.size}px ${font.family}`;
  ctx.font = css;
  const width = ctx.measureText("M").width;
  return { width, height: Math.ceil(font.size * 1.3), font: css };
}

/** Pixel size of the whole grid. */
export function gridPixelSize(buffer: GridBuffer, metrics: CellMetrics) {
  return {
    width: Math.ceil(buffer.width * metrics.width),
    height: buffer.height * metrics.height,
  };
}

function isPlainAscii(cells: string[]): boolean {
  return cells.every((c) => c.length === 1 && c.charCodeAt(0) < 0x7f);
}

function drawRow(
  ctx: DrawContext,
  buffer: GridBuffer,
  row: number,
  m: CellMetrics,
  colors: Colors,
) {
  const y = row * m.height;
  ctx.fillStyle = colors.background;
  ctx.fillRect(0, y, buffer.width * m.width, m.height);
  ctx.fillStyle = colors.foreground;
  for (const run of buffer.rows[row] ?? []) {
    if (isPlainAscii(run.cells)) {
      // Monospace ASCII: one call per run keeps glyphs on the cell grid.
      ctx.fillText(run.cells.join(""), run.col * m.width, y);
      continue;
    }
    run.cells.forEach((cell, i) => {
      if (cell !== "" && cell !== " ") {
        ctx.fillText(cell, (run.col + i) * m.width, y);
      }
    });
  }
}

function drawCursor(ctx: DrawContext, buffer: GridBuffer, m: CellMetrics, colors: Colors) {
  const { row, col } = buffer.cursor;
  if (row >= buffer.height || col >= buffer.width) {
    return;
  }
  const x = col * m.width;
  const y = row * m.height;
  ctx.fillStyle = colors.cursor;
  ctx.fillRect(x, y, m.width, m.height);
  ctx.fillStyle = colors.background;
  ctx.fillText(buffer.cellText(row, col), x, y);
}

/** Redraws the damaged rows and the cursor. */
export function render(
  ctx: DrawContext,
  buffer: GridBuffer,
  damage: Damage,
  m: CellMetrics,
  colors: Colors,
  pixelRatio = 1,
) {
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  ctx.font = m.font;
  ctx.textBaseline = "top";
  const rows = damage.all ? Array.from({ length: buffer.height }, (_, i) => i) : [...damage.rows];
  for (const row of rows) {
    if (row >= 0 && row < buffer.height) {
      drawRow(ctx, buffer, row, m, colors);
    }
  }
  drawCursor(ctx, buffer, m, colors);
}
