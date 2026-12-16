import { describe, expect, it } from "vitest";
import { fontSpecFrom } from "./font";
import { DEFAULT_FONT } from "./renderer";

describe("fontSpecFrom", () => {
  it("uses the default font without settings", () => {
    expect(fontSpecFrom(null)).toBe(DEFAULT_FONT);
  });

  it("quotes families, adds a monospace fallback and converts points to pixels", () => {
    expect(
      fontSpecFrom({ families: ["JetBrains Mono", 'Bad"Name'], size: 12, linespace: 2 }),
    ).toEqual({
      family: '"JetBrains Mono", "BadName", monospace',
      size: 16,
      linespace: 2,
    });
  });

  it("keeps default family or size when not given", () => {
    expect(fontSpecFrom({ families: [], size: 10.5, linespace: 0 })).toEqual({
      family: DEFAULT_FONT.family,
      size: 14,
      linespace: 0,
    });
    expect(fontSpecFrom({ families: ["Mono"], size: null, linespace: 1 }).size).toBe(
      DEFAULT_FONT.size,
    );
  });
});
