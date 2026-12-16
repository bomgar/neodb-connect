import { describe, expect, it } from "vitest";
import { DEFAULT_FONT, familyList, fontSpecFrom } from "./font";

describe("familyList", () => {
  it("puts guifont first, then icon fallbacks, then defaults and generics", () => {
    expect(familyList(["JetBrains Mono"], ["FiraCode Nerd Font Mono"])).toBe(
      '"JetBrains Mono", "FiraCode Nerd Font Mono", "DejaVu Sans Mono", "Menlo", ui-monospace, monospace',
    );
  });

  it("keeps default text fonts ahead of icon fallbacks without guifont", () => {
    expect(familyList([], ["Symbols Nerd Font Mono"])).toBe(
      '"JetBrains Mono", "DejaVu Sans Mono", "Menlo", "Symbols Nerd Font Mono", ui-monospace, monospace',
    );
  });

  it("strips quotes and removes duplicates", () => {
    expect(familyList(['Bad"Name', "Menlo"], [])).toBe(
      '"BadName", "Menlo", "JetBrains Mono", "DejaVu Sans Mono", ui-monospace, monospace',
    );
  });
});

describe("fontSpecFrom", () => {
  it("uses default family and size without settings", () => {
    expect(fontSpecFrom(null)).toEqual(DEFAULT_FONT);
  });

  it("converts points to pixels and keeps linespace", () => {
    expect(fontSpecFrom({ families: ["Mono"], size: 12, linespace: 2 }, ["Icons"])).toEqual({
      family:
        '"Mono", "Icons", "JetBrains Mono", "DejaVu Sans Mono", "Menlo", ui-monospace, monospace',
      size: 16,
      linespace: 2,
    });
  });

  it("keeps the default size when guifont has none", () => {
    expect(fontSpecFrom({ families: [], size: null, linespace: 1 }).size).toBe(DEFAULT_FONT.size);
  });

  it("adds icon fallbacks even without settings", () => {
    expect(fontSpecFrom(null, ["Icons"]).family).toContain('"Icons"');
  });
});
