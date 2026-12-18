import type { DefaultColors, HlAttrs, Rgb, Underline } from "../backend";
import type { CursorStyle } from "./blink";
import { type Quad, type Rect, rectCorners } from "./cursorAnimation";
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
  save(): void;
  restore(): void;
  beginPath(): void;
  rect(x: number, y: number, w: number, h: number): void;
  clip(): void;
};

/** What the cursor overlay needs besides the grid drawing calls. */
export type OverlayContext = DrawContext & {
  clearRect(x: number, y: number, w: number, h: number): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  closePath(): void;
  fill(): void;
};

/** A CSS font family list, a size in CSS pixels and extra line spacing. */
export type FontSpec = { family: string; size: number; linespace: number };

/** Cell size in CSS pixels, the CSS font, and the text offset within a cell. */
export type CellMetrics = { width: number; height: number; font: string; textY: number };

/** App theme colors used until Neovim reports its default colors. */
export type ThemeColors = { foreground: string; background: string };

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

function cursorInGrid(buffer: GridBuffer): boolean {
  const cursor = buffer.cursor;
  return cursor.row < buffer.height && cursor.col < buffer.width;
}

/** The cursor's fill and text colors: attr_id 0 inverts the cell under it. */
export function cursorColors(
  buffer: GridBuffer,
  theme: ThemeColors,
): { fill: string; text: string } {
  const cursor = buffer.cursor;
  const cell = buffer.cell(cursor.row, cursor.col);
  if (cursor.attrId === 0) {
    const c = resolveColors(buffer.attrs(cell.hl), buffer.defaultColors, theme);
    return { fill: c.fg, text: c.bg };
  }
  const c = resolveColors(buffer.attrs(cursor.attrId), buffer.defaultColors, theme);
  return { fill: c.bg, text: c.fg };
}

/** The rectangle the cursor fills in its mode's shape (a whole cell when hollow). */
export function cursorRect(buffer: GridBuffer, m: CellMetrics, hollow = false): Rect {
  const cursor = buffer.cursor;
  const x = cursor.col * m.width;
  const y = cursor.row * m.height;
  const fraction = Math.min(100, Math.max(1, cursor.cellPercentage)) / 100;
  if (hollow) {
    return { x, y, width: m.width, height: m.height };
  }
  switch (cursor.shape) {
    case "vertical":
      return { x, y, width: Math.max(1, Math.round(m.width * fraction)), height: m.height };
    case "horizontal": {
      const h = Math.max(1, Math.round(m.height * fraction));
      return { x, y: y + m.height - h, width: m.width, height: h };
    }
    case "block":
      return { x, y, width: m.width, height: m.height };
  }
}

/** Whether the cursor is drawn at all in this style. */
function cursorShown(buffer: GridBuffer, style: CursorStyle): boolean {
  return style !== "hidden" && buffer.cursor.visible && cursorInGrid(buffer);
}

function strokeRect(ctx: DrawContext, r: Rect) {
  ctx.fillRect(r.x, r.y, r.width, 1);
  ctx.fillRect(r.x, r.y + r.height - 1, r.width, 1);
  ctx.fillRect(r.x, r.y, 1, r.height);
  ctx.fillRect(r.x + r.width - 1, r.y, 1, r.height);
}

/** The character under a block cursor, in the cursor's text color. */
function drawCursorText(ctx: DrawContext, buffer: GridBuffer, m: CellMetrics, color: string) {
  const cursor = buffer.cursor;
  const cell = buffer.cell(cursor.row, cursor.col);
  ctx.font = fontFor(buffer.attrs(cell.hl), m);
  ctx.fillStyle = color;
  ctx.fillText(cell.text, cursor.col * m.width, cursor.row * m.height + m.textY);
}

function drawCursor(
  ctx: DrawContext,
  buffer: GridBuffer,
  m: CellMetrics,
  theme: ThemeColors,
  style: CursorStyle,
) {
  if (!cursorShown(buffer, style)) {
    return;
  }
  const colors = cursorColors(buffer, theme);
  const rect = cursorRect(buffer, m, style === "hollow");
  ctx.fillStyle = colors.fill;
  if (style === "hollow") {
    // Unfocused: an outline of the cell in the cursor color, whatever the mode's shape.
    strokeRect(ctx, rect);
    return;
  }
  ctx.fillRect(rect.x, rect.y, rect.width, rect.height);
  if (buffer.cursor.shape === "block") {
    drawCursorText(ctx, buffer, m, colors.text);
  }
}

/** The bounding box of a quad, grown by `pad` pixels (antialiased edges). */
export function quadBounds(quad: Quad, pad = 2): Rect {
  const xs = quad.map((p) => p.x);
  const ys = quad.map((p) => p.y);
  const x = Math.floor(Math.min(...xs)) - pad;
  const y = Math.floor(Math.min(...ys)) - pad;
  return {
    x,
    y,
    width: Math.ceil(Math.max(...xs)) + pad - x,
    height: Math.ceil(Math.max(...ys)) + pad - y,
  };
}

/**
 * Draws the cursor on its own (transparent) overlay canvas, as the quad an
 * animation is at (see `CursorAnimation`). Only `drawn` (what the previous call
 * returned) is cleared first; returns the area drawn now. The character under
 * a block cursor is clipped to the quad, so it shows wherever the cursor
 * already covers it.
 */
export function renderCursorOverlay(
  ctx: OverlayContext,
  buffer: GridBuffer,
  m: CellMetrics,
  theme: ThemeColors,
  pixelRatio: number,
  style: CursorStyle,
  quad: Quad | null,
  drawn: Rect | null,
): Rect | null {
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  if (drawn) {
    ctx.clearRect(drawn.x, drawn.y, drawn.width, drawn.height);
  }
  if (!quad || !cursorShown(buffer, style)) {
    return null;
  }
  ctx.textBaseline = "top";
  const colors = cursorColors(buffer, theme);
  ctx.fillStyle = colors.fill;
  if (style === "hollow") {
    const rect = cursorRect(buffer, m, true);
    strokeRect(ctx, rect);
    return quadBounds(rectCorners(rect));
  }
  ctx.save();
  ctx.beginPath();
  ctx.moveTo(quad[0].x, quad[0].y);
  for (const p of quad.slice(1)) {
    ctx.lineTo(p.x, p.y);
  }
  ctx.closePath();
  ctx.fill();
  if (buffer.cursor.shape === "block") {
    ctx.clip();
    drawCursorText(ctx, buffer, m, colors.text);
  }
  ctx.restore();
  return quadBounds(quad);
}

/** The color behind the grid (Neovim's default background, else the theme's). */
export function backgroundColor(buffer: GridBuffer, theme: ThemeColors): string {
  return resolveColors({}, buffer.defaultColors, theme).bg;
}

/** Redraws the damaged rows and the cursor in the given style. */
export function render(
  ctx: DrawContext,
  buffer: GridBuffer,
  damage: Damage,
  m: CellMetrics,
  theme: ThemeColors,
  pixelRatio = 1,
  cursorStyle: CursorStyle = "solid",
) {
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  ctx.textBaseline = "top";
  const rows = damage.all ? Array.from({ length: buffer.height }, (_, i) => i) : [...damage.rows];
  for (const row of rows) {
    if (row >= 0 && row < buffer.height) {
      drawRow(ctx, buffer, row, m, theme);
    }
  }
  drawCursor(ctx, buffer, m, theme, cursorStyle);
}

/**
 * Redraws only the cursor cell (blinking, focus changes): restores what is
 * underneath by redrawing its row clipped to the cell, then draws the cursor.
 */
export function renderCursor(
  ctx: DrawContext,
  buffer: GridBuffer,
  m: CellMetrics,
  theme: ThemeColors,
  pixelRatio: number,
  cursorStyle: CursorStyle,
) {
  if (!cursorInGrid(buffer)) {
    return;
  }
  ctx.setTransform(pixelRatio, 0, 0, pixelRatio, 0, 0);
  ctx.textBaseline = "top";
  const { row, col } = buffer.cursor;
  ctx.save();
  ctx.beginPath();
  // One extra pixel on each side covers antialiased cursor edges at fractional x.
  ctx.rect(col * m.width - 1, row * m.height, m.width + 2, m.height);
  ctx.clip();
  drawRow(ctx, buffer, row, m, theme);
  ctx.restore();
  drawCursor(ctx, buffer, m, theme, cursorStyle);
}
