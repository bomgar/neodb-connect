import { describe, expect, it } from "vitest";
import { fakeContext, texts } from "../test/fakeCanvas";
import { textFrame } from "../test/frames";
import { GridBuffer } from "./gridBuffer";
import { DEFAULT_FONT, gridPixelSize, measureCell, render } from "./renderer";

const colors = { foreground: "fg", background: "bg", cursor: "cur" };

function setup(lines: string[], cursor = { row: 0, col: 0 }) {
  const ctx = fakeContext();
  const metrics = measureCell(ctx, DEFAULT_FONT);
  const buffer = new GridBuffer();
  const damage = buffer.apply(textFrame(lines, { cursor }));
  return { ctx, metrics, buffer, damage };
}

describe("renderer", () => {
  it("measures a cell from the font", () => {
    const ctx = fakeContext();
    const m = measureCell(ctx, { family: "mono", size: 10 });
    expect(m).toEqual({ width: 8, height: 13, font: "10px mono" });
    expect(ctx.font).toBe("10px mono");
  });

  it("computes the grid's pixel size", () => {
    const { metrics, buffer } = setup(["abc", "def"]);
    expect(gridPixelSize(buffer, metrics)).toEqual({ width: 24, height: 2 * metrics.height });
  });

  it("draws every row on full damage, ASCII runs in one call, then the cursor", () => {
    const { ctx, metrics, buffer, damage } = setup(["ab", "cd"], { row: 1, col: 1 });
    render(ctx, buffer, damage, metrics, colors);
    expect(texts(ctx.calls)).toEqual(["ab", "cd", "d"]);
    const cursorRect = ctx.calls.filter((c) => c.op === "fillRect").at(-1);
    expect(cursorRect).toMatchObject({ x: 8, y: metrics.height, style: "cur" });
    const cursorText = ctx.calls.at(-1);
    expect(cursorText).toMatchObject({ op: "fillText", text: "d", style: "bg" });
  });

  it("draws non-ASCII cells one by one and skips blanks and wide-char halves", () => {
    const ctx = fakeContext();
    const metrics = measureCell(ctx, DEFAULT_FONT);
    const buffer = new GridBuffer();
    const damage = buffer.apply({
      width: 4,
      height: 1,
      reset: true,
      cursor: { row: 0, col: 3 },
      rows: [{ row: 0, runs: [{ col: 0, hl: 0, cells: ["日", "", " ", "x"] }] }],
    });
    render(ctx, buffer, damage, metrics, colors);
    const glyphs = ctx.calls.filter((c) => c.op === "fillText" && c.style === "fg");
    expect(glyphs.map((c) => (c.op === "fillText" ? [c.text, c.x] : []))).toEqual([
      ["日", 0],
      ["x", 24],
    ]);
  });

  it("redraws only damaged rows and skips rows outside the grid", () => {
    const { ctx, metrics, buffer } = setup(["aa", "bb"]);
    render(ctx, buffer, { all: false, rows: new Set([1, 7]) }, metrics, colors);
    expect(texts(ctx.calls)).toEqual(["bb", "a"]);
  });

  it("skips a cursor outside the grid", () => {
    const { ctx, metrics, buffer, damage } = setup(["a"], { row: 4, col: 0 });
    render(ctx, buffer, damage, metrics, colors);
    expect(texts(ctx.calls)).toEqual(["a"]);
  });
});
