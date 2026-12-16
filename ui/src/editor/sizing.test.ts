import { describe, expect, it } from "vitest";
import { gridSizeFor } from "./sizing";

const m = { width: 8, height: 18, font: "", textY: 0 };

describe("gridSizeFor", () => {
  it("fits whole cells", () => {
    expect(gridSizeFor(805, 370, m)).toEqual({ cols: 100, rows: 20 });
  });

  it("returns null when not even one cell fits or metrics are unusable", () => {
    expect(gridSizeFor(7, 100, m)).toBeNull();
    expect(gridSizeFor(100, 0, m)).toBeNull();
    expect(gridSizeFor(100, 100, { ...m, width: 0 })).toBeNull();
  });

  it("caps absurd sizes", () => {
    expect(gridSizeFor(1e9, 1e9, m)).toEqual({ cols: 1000, rows: 1000 });
  });
});
