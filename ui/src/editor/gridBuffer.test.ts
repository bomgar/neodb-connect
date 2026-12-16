import { describe, expect, it } from "vitest";
import { textFrame } from "../test/frames";
import { GridBuffer } from "./gridBuffer";

describe("GridBuffer", () => {
  it("takes size and rows from a reset frame and damages everything", () => {
    const buffer = new GridBuffer();
    const damage = buffer.apply(textFrame(["ab", "cd"]));
    expect(damage).toEqual({ all: true });
    expect([buffer.width, buffer.height]).toEqual([2, 2]);
    expect(buffer.cellText(1, 1)).toBe("d");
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
    buffer.apply(textFrame(["aa", "bb", "cc", "dd"], { cursor: { row: 0, col: 0 } }));
    const update = textFrame(["aa", "bb", "XX", "dd"], {
      reset: false,
      cursor: { row: 3, col: 1 },
    });
    update.rows = update.rows.filter((r) => r.row === 2);
    const damage = buffer.apply(update);
    expect(damage).toEqual({ all: false, rows: new Set([0, 3, 2]) });
    expect(buffer.cellText(2, 0)).toBe("X");
    expect(buffer.cursor).toEqual({ row: 3, col: 1 });
  });

  it("ignores rows outside the grid and answers blank for unknown cells", () => {
    const buffer = new GridBuffer();
    const frame = textFrame(["ab"]);
    frame.rows.push({ row: 5, runs: [{ col: 0, hl: 0, cells: ["z"] }] });
    buffer.apply(frame);
    expect(buffer.rows).toHaveLength(1);
    expect(buffer.cellText(0, 9)).toBe(" ");
    expect(buffer.cellText(7, 0)).toBe(" ");
  });

  it("finds cells across multiple runs", () => {
    const buffer = new GridBuffer();
    buffer.apply({
      width: 4,
      height: 1,
      reset: true,
      cursor: { row: 0, col: 0 },
      rows: [
        {
          row: 0,
          runs: [
            { col: 0, hl: 0, cells: ["a", "b"] },
            { col: 2, hl: 3, cells: ["c", "d"] },
          ],
        },
      ],
    });
    expect(buffer.cellText(0, 3)).toBe("d");
  });
});
