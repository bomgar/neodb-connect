import type { DefaultColors, HlAttrs, Rgb, Underline } from "../backend";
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

/** A CSS font family list, a size in CSS pixels and extra line spacing. */
export type FontSpec = { family: string; size: number; linespace: number };

/** Cell size in CSS pixels, the CSS font, and the text offset within a cell. */
export type CellMetrics = { width: number; height: number; font: string; textY: number };

/** App theme colors used until Neovim reports its default colors. */
export type ThemeColors = { foreground: string; background: string };

export const DEFAULT_FONT: FontSpec = {
  family: 'ui-monospace, "JetBrains Mono", "DejaVu Sans Mono", Menlo, monospace',
  size: 14,
  linespace: 0,
};

/** Measures one cell of the given monospace font. */
export function measureCell(ctx: DrawContext, font: FontSpec): CellMetrics {
  const css = `${font.size}px ${font.family}`;
  ctx.font = css;
  const width = ctx.measureText("M").width;
  const linespace = Math.max(0, Math.round(font.linespace));
  return {
    width,
    height: Math.ceil(font.size * 1.3) + linespace,
    font: css,
    textY: Math.floor(linespace / 2),
  };
}

/** Pixel size of the whole grid. */
export function gridPixelSize(buffer: GridBuffer, metrics: CellMetrics) {
  return {
    width: Math.ceil(buffer.width * metrics.width),
    height: buffer.height * metrics.height,
  };
}

export function rgbToCss(rgb: Rgb): string {
  return `#${(rgb & 0xffffff).toString(16).padStart(6, "0")}`;
}

/** Concrete colors of a highlight: defaults fill gaps, `reverse` swaps fg/bg. */
export function resolveColors(
  attrs: HlAttrs,
  defaults: DefaultColors,
  theme: ThemeColors,
): { fg: string; bg: string; sp: string } {
  const defaultFg = defaults.foreground === null ? theme.foreground : rgbToCss(defaults.foreground);
  const defaultBg = defaults.background === null ? theme.background : rgbToCss(defaults.background);
  let fg = attrs.foreground === undefined ? defaultFg : rgbToCss(attrs.foreground);
  let bg = attrs.background === undefined ? defaultBg : rgbToCss(attrs.background);
  if (attrs.reverse) {
    [fg, bg] = [bg, fg];
  }
  // Like Neovim's TUI: only an explicit `special` colors decorations. (The default
  // special color is red and would turn every plain underline red.)
  const sp = attrs.special !== undefined ? rgbToCss(attrs.special) : fg;
  return { fg, bg, sp };
}

/** Canvas font for a highlight. */
export function fontFor(attrs: HlAttrs, m: CellMetrics): string {
  return `${attrs.italic ? "italic " : ""}${attrs.bold ? "bold " : ""}${m.font}`;
}

function isPlainAscii(cells: string[]): boolean {
  return cells.every((c) => c.length === 1 && c.charCodeAt(0) < 0x7f);
}

/** Draws an underline of the given style below `width` pixels starting at x. */
function drawUnderline(
  ctx: DrawContext,
  style: Underline,
  x: number,
  y: number,
  width: number,
  m: CellMetrics,
) {
  const base = y + m.height - 2;
  switch (style) {
    case "line":
      ctx.fillRect(x, base, width, 1);
      return;
    case "double":
      ctx.fillRect(x, base - 2, width, 1);
      ctx.fillRect(x, base, width, 1);
      return;
    case "dotted":
      for (let dx = 0; dx < width; dx += 2) {
        ctx.fillRect(x + dx, base, 1, 1);
      }
      return;
    case "dashed":
      for (let dx = 0; dx < width; dx += 5) {
        ctx.fillRect(x + dx, base, Math.min(3, width - dx), 1);
      }
      return;
    case "curl":
      for (let dx = 0; dx < width; dx += 1) {
        // Two-pixel-high zigzag with a period of four pixels.
        const offset = [0, -1, -2, -1][dx % 4] ?? 0;
        ctx.fillRect(x + dx, base + offset, 1, 1);
      }
      return;
  }
}

function drawCells(ctx: DrawContext, cells: string[], col: number, y: number, m: CellMetrics) {
  if (isPlainAscii(cells)) {
    // Monospace ASCII: one call per run keeps glyphs on the cell grid.
    ctx.fillText(cells.join(""), col * m.width, y + m.textY);
    return;
  }
  cells.forEach((cell, i) => {
    if (cell !== "" && cell !== " ") {
      ctx.fillText(cell, (col + i) * m.width, y + m.textY);
    }
  });
}

function drawRow(
  ctx: DrawContext,
  buffer: GridBuffer,
  row: number,
  m: CellMetrics,
  theme: ThemeColors,
) {
  const y = row * m.height;
  const base = resolveColors({}, buffer.defaultColors, theme);
  ctx.fillStyle = base.bg;
  ctx.fillRect(0, y, buffer.width * m.width, m.height);
  for (const run of buffer.rows[row] ?? []) {
    const attrs = buffer.attrs(run.hl);
    const colors = resolveColors(attrs, buffer.defaultColors, theme);
    const x = run.col * m.width;
    const width = run.cells.length * m.width;
    if (colors.bg !== base.bg) {
      ctx.fillStyle = colors.bg;
      ctx.fillRect(x, y, width, m.height);
    }
    ctx.font = fontFor(attrs, m);
    ctx.fillStyle = colors.fg;
    drawCells(ctx, run.cells, run.col, y, m);
    if (attrs.strikethrough) {
      ctx.fillRect(x, y + Math.floor(m.height / 2), width, 1);
    }
    if (attrs.underline) {
      ctx.fillStyle = colors.sp;
      drawUnderline(ctx, attrs.underline, x, y, width, m);
    }
  }
}

function drawCursor(ctx: DrawContext, buffer: GridBuffer, m: CellMetrics, theme: ThemeColors) {
  const cursor = buffer.cursor;
  if (!cursor.visible || cursor.row >= buffer.height || cursor.col >= buffer.width) {
    return;
  }
  const cell = buffer.cell(cursor.row, cursor.col);
  const cellAttrs = buffer.attrs(cell.hl);
  const cellColors = resolveColors(cellAttrs, buffer.defaultColors, theme);
  // attr_id 0: invert the cell. Otherwise use the cursor highlight's colors.
  const colors =
    cursor.attrId === 0
      ? { fill: cellColors.fg, text: cellColors.bg }
      : (() => {
          const c = resolveColors(buffer.attrs(cursor.attrId), buffer.defaultColors, theme);
          return { fill: c.bg, text: c.fg };
        })();
  const x = cursor.col * m.width;
  const y = cursor.row * m.height;
  const fraction = Math.min(100, Math.max(1, cursor.cellPercentage)) / 100;
  ctx.fillStyle = colors.fill;
  switch (cursor.shape) {
    case "vertical":
      ctx.fillRect(x, y, Math.max(1, Math.round(m.width * fraction)), m.height);
      return;
    case "horizontal": {
      const h = Math.max(1, Math.round(m.height * fraction));
      ctx.fillRect(x, y + m.height - h, m.width, h);
      return;
    }
    case "block":
      ctx.fillRect(x, y, m.width, m.height);
      ctx.font = fontFor(cellAttrs, m);
      ctx.fillStyle = colors.text;
      ctx.fillText(cell.text, x, y + m.textY);
      return;
  }
}

/** The color behind the grid (Neovim's default background, else the theme's). */
export function backgroundColor(buffer: GridBuffer, theme: ThemeColors): string {
  return resolveColors({}, buffer.defaultColors, theme).bg;
}

/** Redraws the damaged rows and the cursor. */
export function render(
  ctx: DrawContext,
  buffer: GridBuffer,
  damage: Damage,
  m: CellMetrics,
  theme: ThemeColors,
  pixelRatio = 1,
) {
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  ctx.textBaseline = "top";
  const rows = damage.all ? Array.from({ length: buffer.height }, (_, i) => i) : [...damage.rows];
  for (const row of rows) {
    if (row >= 0 && row < buffer.height) {
      drawRow(ctx, buffer, row, m, theme);
    }
  }
  drawCursor(ctx, buffer, m, theme);
}
