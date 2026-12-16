import { describe, expect, it } from "vitest";
import { textFrame } from "../test/frames";
import { GridBuffer } from "./gridBuffer";

describe("GridBuffer", () => {
  it("takes size and rows from a reset frame and damages everything", () => {
    const buffer = new GridBuffer();
    const damage = buffer.apply(textFrame(["ab", "cd"]));
    expect(damage).toEqual({ all: true });
    expect([buffer.width, buffer.height]).toEqual([2, 2]);
    expect(buffer.cell(1, 1)).toEqual({ text: "d", hl: 0 });
  });

  it("treats a size change as reset even without the flag", () => {
    const buffer = new GridBuffer();
    buffer.apply(textFrame(["ab"]));
    const damage = buffer.apply(textFrame(["abc", "def"], { reset: false }));
    expect(damage.all).toBe(true);
    expect(buffer.height).toBe(2);
  });

  it("damages changed rows plus old and new cursor rows", () => {
    const buffer = new GridBuffer();
    buffer.apply(textFrame(["aa", "bb", "cc", "dd"]));
    const update = textFrame(["aa", "bb", "XX", "dd"], {
      reset: false,
      cursor: { row: 3, col: 1 },
    });
    update.rows = update.rows.filter((r) => r.row === 2);
    const damage = buffer.apply(update);
    expect(damage).toEqual({ all: false, rows: new Set([0, 3, 2]) });
    expect(buffer.cell(2, 0).text).toBe("X");
    expect(buffer.cursor).toMatchObject({ row: 3, col: 1 });
  });

  it("stores highlights and default colors and redraws everything when they change", () => {
    const buffer = new GridBuffer();
    buffer.apply(textFrame(["ab"]));
    const restyle = textFrame(["ab"], {
      reset: false,
      highlights: [{ id: 3, attrs: { bold: true } }],
    });
    restyle.rows = [];
    expect(buffer.apply(restyle)).toEqual({ all: true });
    expect(buffer.attrs(3)).toEqual({ bold: true });
    expect(buffer.attrs(99)).toEqual({});

    const recolor = textFrame(["ab"], {
      reset: false,
      defaultColors: { foreground: 1, background: 2, special: null },
    });
    recolor.rows = [];
    expect(buffer.apply(recolor)).toEqual({ all: true });
    expect(buffer.defaultColors.background).toBe(2);
  });

  it("ignores rows outside the grid and answers blank for unknown cells", () => {
    const buffer = new GridBuffer();
    const frame = textFrame(["ab"]);
    frame.rows.push({ row: 5, runs: [{ col: 0, hl: 0, cells: ["z"] }] });
    buffer.apply(frame);
    expect(buffer.rows).toHaveLength(1);
    expect(buffer.cell(0, 9)).toEqual({ text: " ", hl: 0 });
    expect(buffer.cell(7, 0)).toEqual({ text: " ", hl: 0 });
  });

  it("finds cells and their highlight across multiple runs", () => {
    const buffer = new GridBuffer();
    const frame = textFrame(["abcd"]);
    frame.rows = [
      {
        row: 0,
        runs: [
          { col: 0, hl: 0, cells: ["a", "b"] },
          { col: 2, hl: 3, cells: ["c", "d"] },
        ],
      },
    ];
    buffer.apply(frame);
    expect(buffer.cell(0, 3)).toEqual({ text: "d", hl: 3 });
  });
});
