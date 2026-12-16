import { describe, expect, it } from "vitest";
import { NUMBER_COLUMN, TEXT_COLUMN } from "../test/resultsSource";
import {
  cellClass,
  columnWidths,
  detailText,
  display,
  MAX_RESIZE_WIDTH,
  MIN_RESIZE_WIDTH,
  ROW_HEIGHT,
  resizedWidth,
  rowNumberWidth,
  scrollToRow,
  shouldFetchMore,
  visibleRange,
} from "./grid";

describe("grid helpers", () => {
  it("computes the visible rows with overscan", () => {
    expect(visibleRange(0, 10 * ROW_HEIGHT, 1000)).toEqual({ start: 0, end: 21 });
    expect(visibleRange(100 * ROW_HEIGHT, 10 * ROW_HEIGHT, 1000)).toEqual({ start: 90, end: 121 });
    expect(visibleRange(0, 400, 5)).toEqual({ start: 0, end: 5 });
    expect(visibleRange(-50, -1, 0)).toEqual({ start: 0, end: 0 });
    // Scrolled past the end (rows were replaced by a shorter result).
    expect(visibleRange(10_000 * ROW_HEIGHT, 100, 10)).toEqual({ start: 10, end: 10 });
  });

  it("fetches more near the loaded end", () => {
    expect(shouldFetchMore(460, 500)).toBe(true);
    expect(shouldFetchMore(100, 500)).toBe(false);
  });

  it("sizes columns from header and content within limits", () => {
    const widths = columnWidths(
      [NUMBER_COLUMN, TEXT_COLUMN, { ...TEXT_COLUMN, name: "long" }],
      [["1", "Ada Lovelace", "x".repeat(500)]],
    );
    expect(widths[0]).toBe(48);
    expect(widths[1]).toBe(Math.round(12 * 7.5 + 16));
    expect(widths[2]).toBe(360);
    expect(columnWidths([{ ...TEXT_COLUMN, name: "c" }], [[null]])[0]).toBe(48);
    expect(rowNumberWidth(0)).toBe(rowNumberWidth(9));
    expect(rowNumberWidth(200_000)).toBe(6 * 9 + 24);
    expect(rowNumberWidth(1000)).toBeGreaterThan(rowNumberWidth(9));
  });

  it("displays cells on one line and classifies them", () => {
    expect(display(null)).toBe("NULL");
    expect(display("a\nb\r\nc")).toBe("a↵b↵c");
    expect(display("plain")).toBe("plain");
    expect(cellClass(null, NUMBER_COLUMN)).toBe("cell cell--null");
    expect(cellClass("1", NUMBER_COLUMN)).toBe("cell cell--number");
    expect(cellClass("x", undefined)).toBe("cell cell--text");
  });

  it("clamps resized widths", () => {
    expect(resizedWidth(100, 50)).toBe(150);
    expect(resizedWidth(100, -500)).toBe(MIN_RESIZE_WIDTH);
    expect(resizedWidth(100, 1e6)).toBe(MAX_RESIZE_WIDTH);
  });

  it("scrolls just enough to show a row below the header", () => {
    const h = 10 * ROW_HEIGHT;
    expect(scrollToRow(3, 0, h)).toBe(0);
    expect(scrollToRow(20, 0, h)).toBe(12 * ROW_HEIGHT);
    expect(scrollToRow(2, 5 * ROW_HEIGHT, h)).toBe(2 * ROW_HEIGHT);
  });

  it("formats values for the detail view", () => {
    const json = { ...TEXT_COLUMN, kind: "json" as const };
    expect(detailText('{"a":[1,2]}', json)).toBe('{\n  "a": [\n    1,\n    2\n  ]\n}');
    expect(detailText('{"cut', json)).toBe('{"cut');
    expect(detailText(null, json)).toBe("NULL");
    expect(detailText('{"a":1}', TEXT_COLUMN)).toBe('{"a":1}');
  });
});
