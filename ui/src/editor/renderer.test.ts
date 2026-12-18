import { describe, expect, it } from "vitest";
import type { GridCursor, GridFrame, HlAttrs } from "../backend";
import { type DrawCall, fakeContext, texts } from "../test/fakeCanvas";
import { textFrame } from "../test/frames";
import type { CursorStyle } from "./blink";
import { rectCorners } from "./cursorAnimation";
import { DEFAULT_FONT } from "./font";
import { GridBuffer } from "./gridBuffer";
import {
  backgroundColor,
  fontFor,
  gridPixelSize,
  measureCell,
  quadBounds,
  render,
  renderCursor,
  renderCursorOverlay,
  resolveColors,
  rgbToCss,
} from "./renderer";

const theme = { foreground: "themefg", background: "themebg" };
const defaults = { foreground: 0xffffff, background: 0x000000, special: null };

function setup(frame: GridFrame) {
  const ctx = fakeContext();
  const metrics = measureCell(ctx, DEFAULT_FONT);
  const buffer = new GridBuffer();
  const damage = buffer.apply(frame);
  render(ctx, buffer, damage, metrics, theme);
  return { ctx, metrics, buffer };
}

function rects(calls: DrawCall[]) {
  return calls.filter((c) => c.op === "fillRect");
}

describe("colors", () => {
  it("formats RGB as CSS hex", () => {
    expect(rgbToCss(0x00ff00)).toBe("#00ff00");
    expect(rgbToCss(0x0a)).toBe("#00000a");
  });

  it("uses theme colors until Neovim sends defaults", () => {
    const none = { foreground: null, background: null, special: null };
    expect(resolveColors({}, none, theme)).toEqual({ fg: "themefg", bg: "themebg", sp: "themefg" });
  });

  it("fills gaps with defaults, swaps on reverse, and picks special", () => {
    expect(resolveColors({ foreground: 0x111111 }, defaults, theme)).toEqual({
      fg: "#111111",
      bg: "#000000",
      sp: "#111111",
    });
    expect(resolveColors({ background: 0x222222, reverse: true }, defaults, theme)).toEqual({
      fg: "#222222",
      bg: "#ffffff",
      sp: "#222222",
    });
    expect(resolveColors({ special: 0xff0000 }, defaults, theme).sp).toBe("#ff0000");
    // The default special color does not color plain decorations.
    expect(resolveColors({}, { ...defaults, special: 0xff0000 }, theme).sp).toBe("#ffffff");
  });

  it("builds fonts with style prefixes", () => {
    const m = { width: 8, height: 18, font: "14px mono", textY: 0 };
    expect(fontFor({}, m)).toBe("14px mono");
    expect(fontFor({ bold: true, italic: true }, m)).toBe("italic bold 14px mono");
  });
});

describe("renderer", () => {
  it("measures a cell and the grid", () => {
    const ctx = fakeContext();
    const m = measureCell(ctx, { family: "mono", size: 10, linespace: 0 });
    expect(m).toEqual({ width: 8, height: 13, font: "10px mono", textY: 0 });
    expect(measureCell(ctx, { family: "mono", size: 10, linespace: 5 })).toMatchObject({
      height: 18,
      textY: 2,
    });
    const buffer = new GridBuffer();
    buffer.apply(textFrame(["abc", "def"]));
    expect(gridPixelSize(buffer, m)).toEqual({ width: 24, height: 26 });
  });

  it("draws rows with highlight colors and fonts", () => {
    const frame = textFrame(["ab"], {
      hl: 5,
      defaultColors: defaults,
      highlights: [{ id: 5, attrs: { foreground: 0x123456, background: 0x654321, bold: true } }],
      cursor: { visible: false },
    });
    const { ctx } = setup(frame);
    const runText = ctx.calls.find((c) => c.op === "fillText");
    expect(runText).toMatchObject({ text: "ab", style: "#123456" });
    expect(rects(ctx.calls).map((r) => r.style)).toEqual(["#000000", "#654321"]);
    expect(ctx.font).toContain("bold");
  });

  it("does not paint run backgrounds equal to the default", () => {
    const { ctx } = setup(
      textFrame(["ab"], { defaultColors: defaults, cursor: { visible: false } }),
    );
    expect(rects(ctx.calls)).toHaveLength(1);
  });

  it.each<[HlAttrs["underline"], number]>([
    ["line", 1],
    ["double", 2],
    ["dotted", 8],
    ["dashed", 4],
    ["curl", 16],
  ])("draws %s underlines in the special color", (underline, count) => {
    const { ctx } = setup(
      textFrame(["ab"], {
        hl: 1,
        defaultColors: defaults,
        highlights: [{ id: 1, attrs: { underline, special: 0xff0000 } }],
        cursor: { visible: false },
      }),
    );
    const marks = rects(ctx.calls).filter((r) => r.style === "#ff0000");
    expect(marks).toHaveLength(count);
  });

  it("draws strikethrough across the run", () => {
    const { ctx, metrics } = setup(
      textFrame(["ab"], {
        hl: 1,
        defaultColors: defaults,
        highlights: [{ id: 1, attrs: { strikethrough: true } }],
        cursor: { visible: false },
      }),
    );
    expect(rects(ctx.calls).at(-1)).toMatchObject({
      w: 16,
      h: 1,
      y: Math.floor(metrics.height / 2),
    });
  });

  it("draws non-ASCII cells one by one and skips blanks and wide-char halves", () => {
    const frame = textFrame(["    "], { cursor: { visible: false } });
    frame.rows = [{ row: 0, runs: [{ col: 0, hl: 0, cells: ["日", "", " ", "x"] }] }];
    const { ctx } = setup(frame);
    const glyphs = ctx.calls.flatMap((c) => (c.op === "fillText" ? [[c.text, c.x]] : []));
    expect(glyphs).toEqual([
      ["日", 0],
      ["x", 24],
    ]);
  });

  it("redraws only damaged rows and skips rows outside the grid", () => {
    const ctx = fakeContext();
    const metrics = measureCell(ctx, DEFAULT_FONT);
    const buffer = new GridBuffer();
    buffer.apply(textFrame(["aa", "bb"], { cursor: { visible: false } }));
    render(ctx, buffer, { all: false, rows: new Set([1, 7]) }, metrics, theme);
    expect(texts(ctx.calls)).toEqual(["bb"]);
  });

  describe("cursor", () => {
    function cursorCalls(cursor: Partial<GridCursor>, extra: Partial<GridFrame> = {}) {
      const frame = textFrame(["ab"], { defaultColors: defaults, cursor: { col: 1, ...cursor } });
      Object.assign(frame, extra);
      const { ctx, metrics, buffer } = setup(frame);
      const rowCalls = 2; // background rect + run text
      return { calls: ctx.calls.slice(rowCalls), metrics, buffer };
    }

    it("inverts the cell for a block cursor without highlight", () => {
      const { calls, metrics } = cursorCalls({ shape: "block" });
      expect(calls).toEqual([
        {
          op: "fillRect",
          x: metrics.width,
          y: 0,
          w: metrics.width,
          h: metrics.height,
          style: "#ffffff",
        },
        { op: "fillText", text: "b", x: metrics.width, y: 0, style: "#000000" },
      ]);
    });

    it("uses the cursor highlight's colors", () => {
      const { calls } = cursorCalls(
        { attrId: 9 },
        { highlights: [{ id: 9, attrs: { foreground: 0x111111, background: 0x222222 } }] },
      );
      expect(calls.map((c) => ("style" in c ? c.style : c.op))).toEqual(["#222222", "#111111"]);
    });

    it("draws a vertical bar sized by cell percentage", () => {
      const { calls, metrics } = cursorCalls({ shape: "vertical", cellPercentage: 25 });
      expect(calls).toEqual([
        { op: "fillRect", x: metrics.width, y: 0, w: 2, h: metrics.height, style: "#ffffff" },
      ]);
    });

    it("draws a horizontal bar at the bottom of the cell", () => {
      const { calls, metrics } = cursorCalls({ shape: "horizontal", cellPercentage: 20 });
      const h = Math.round(metrics.height * 0.2);
      expect(calls).toEqual([
        {
          op: "fillRect",
          x: metrics.width,
          y: metrics.height - h,
          w: metrics.width,
          h,
          style: "#ffffff",
        },
      ]);
    });

    it("is hidden while busy or outside the grid", () => {
      expect(cursorCalls({ visible: false }).calls).toEqual([]);
      expect(cursorCalls({ row: 5 }).calls).toEqual([]);
    });

    function styledCalls(style: CursorStyle, cursor: Partial<GridCursor> = {}) {
      const ctx = fakeContext();
      const metrics = measureCell(ctx, DEFAULT_FONT);
      const buffer = new GridBuffer();
      const damage = buffer.apply(
        textFrame(["ab"], { defaultColors: defaults, cursor: { col: 1, ...cursor } }),
      );
      render(ctx, buffer, damage, metrics, theme, 1, style);
      return { calls: ctx.calls.slice(2), metrics };
    }

    it("draws nothing in the hidden blink phase", () => {
      expect(styledCalls("hidden").calls).toEqual([]);
    });

    it("draws a hollow cell outline in the cursor color when unfocused", () => {
      const { calls, metrics } = styledCalls("hollow", { shape: "vertical", cellPercentage: 25 });
      const { width: w, height: h } = metrics;
      expect(calls).toEqual([
        { op: "fillRect", x: w, y: 0, w, h: 1, style: "#ffffff" },
        { op: "fillRect", x: w, y: h - 1, w, h: 1, style: "#ffffff" },
        { op: "fillRect", x: w, y: 0, w: 1, h, style: "#ffffff" },
        { op: "fillRect", x: 2 * w - 1, y: 0, w: 1, h, style: "#ffffff" },
      ]);
    });

    describe("renderCursorOverlay", () => {
      function overlay(
        style: CursorStyle,
        cursor: Partial<GridCursor> = {},
        drawn: Parameters<typeof renderCursorOverlay>[7] = null,
      ) {
        const ctx = fakeContext();
        const metrics = measureCell(ctx, DEFAULT_FONT);
        const buffer = new GridBuffer();
        buffer.apply(textFrame(["ab"], { defaultColors: defaults, cursor: { col: 1, ...cursor } }));
        const { width: w, height: h } = metrics;
        // Mid-smear: stretched from the first cell to the second.
        const quad = [
          { x: 2, y: 0 },
          { x: 2 * w, y: 0 },
          { x: 2 * w, y: h },
          { x: 2, y: h },
        ] as const;
        const result = renderCursorOverlay(
          ctx,
          buffer,
          metrics,
          theme,
          2,
          style,
          [...quad] as never,
          drawn,
        );
        return { calls: ctx.calls, metrics, result, quad };
      }

      it("fills the animated quad and clips a block cursor's character to it", () => {
        const { calls, metrics, result, quad } = overlay("solid");
        expect(calls).toEqual([
          { op: "fill", points: [...quad], style: "#ffffff" },
          { op: "clip", x: 0, y: 0, w: 0, h: 0 },
          { op: "fillText", text: "b", x: metrics.width, y: 0, style: "#000000" },
          { op: "restore" },
        ]);
        expect(result).toEqual(quadBounds([...quad] as never));
      });

      it("draws no character for bar cursors", () => {
        const { calls } = overlay("solid", { shape: "vertical", cellPercentage: 25 });
        expect(calls.map((c) => c.op)).toEqual(["fill", "restore"]);
      });

      it("clears only what it drew last", () => {
        const drawn = { x: 1, y: 2, width: 3, height: 4 };
        const { calls, result } = overlay("hidden", {}, drawn);
        expect(calls).toEqual([{ op: "clearRect", x: 1, y: 2, w: 3, h: 4 }]);
        expect(result).toBeNull();
      });

      it("draws the unfocused outline at the cell, not the quad", () => {
        const { calls, metrics, result } = overlay("hollow");
        const { width: w, height: h } = metrics;
        expect(calls).toHaveLength(4);
        expect(calls[0]).toEqual({ op: "fillRect", x: w, y: 0, w, h: 1, style: "#ffffff" });
        expect(result).toEqual(quadBounds(rectCorners({ x: w, y: 0, width: w, height: h })));
      });

      it("draws nothing without a quad or a visible cursor", () => {
        const ctx = fakeContext();
        const metrics = measureCell(ctx, DEFAULT_FONT);
        const buffer = new GridBuffer();
        buffer.apply(textFrame(["ab"], { cursor: { visible: false } }));
        const quad = rectCorners({ x: 0, y: 0, width: 8, height: 16 });
        expect(renderCursorOverlay(ctx, buffer, metrics, theme, 1, "solid", quad, null)).toBeNull();
        expect(renderCursorOverlay(ctx, buffer, metrics, theme, 1, "solid", null, null)).toBeNull();
        expect(ctx.calls).toEqual([]);
      });

      it("bounds a quad on whole pixels with room for antialiasing", () => {
        expect(
          quadBounds([
            { x: 1.5, y: 2.5 },
            { x: 9.2, y: 2.5 },
            { x: 9.2, y: 18 },
            { x: 1.5, y: 18 },
          ]),
        ).toEqual({ x: -1, y: 0, width: 13, height: 20 });
      });
    });

    describe("renderCursor", () => {
      function cellCalls(style: CursorStyle, cursor: Partial<GridCursor> = {}) {
        const ctx = fakeContext();
        const metrics = measureCell(ctx, DEFAULT_FONT);
        const buffer = new GridBuffer();
        buffer.apply(
          textFrame(["ab", "cd"], {
            defaultColors: defaults,
            cursor: { row: 1, col: 1, ...cursor },
          }),
        );
        renderCursor(ctx, buffer, metrics, theme, 2, style);
        return { calls: ctx.calls, metrics };
      }

      it("restores the cell under the cursor by redrawing its row clipped to the cell", () => {
        const { calls, metrics } = cellCalls("hidden");
        const { width: w, height: h } = metrics;
        expect(calls).toEqual([
          { op: "clip", x: w - 1, y: h, w: w + 2, h },
          { op: "fillRect", x: 0, y: h, w: 2 * w, h, style: "#000000" },
          { op: "fillText", text: "cd", x: 0, y: h, style: "#ffffff" },
          { op: "restore" },
        ]);
      });

      it("draws the cursor over the restored cell", () => {
        expect(texts(cellCalls("solid").calls)).toEqual(["cd", "d"]);
        expect(cellCalls("hollow").calls.slice(4)).toHaveLength(4);
      });

      it("does nothing when the cursor is outside the grid", () => {
        expect(cellCalls("solid", { row: 4 }).calls).toEqual([]);
      });
    });
  });

  it("reports the background behind the grid", () => {
    const buffer = new GridBuffer();
    expect(backgroundColor(buffer, theme)).toBe("themebg");
    buffer.apply(textFrame(["a"], { defaultColors: defaults }));
    expect(backgroundColor(buffer, theme)).toBe("#000000");
  });
});
