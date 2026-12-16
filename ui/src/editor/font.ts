import type { FontSettings } from "../backend";
import type { FontSpec } from "./renderer";

/** CSS pixels per typographic point (96 dpi / 72). */
const PX_PER_PT = 4 / 3;

/** Named families tried when `guifont` is not set. */
const DEFAULT_FAMILIES = ["JetBrains Mono", "DejaVu Sans Mono", "Menlo"];

/** CSS generic families, always last (must not be quoted). */
const GENERIC_FAMILIES = "ui-monospace, monospace";

const DEFAULT_SIZE_PX = 14;

/**
 * The CSS font-family list: the text font(s) first (`guifont` families, else our
 * defaults), then icon fallbacks, then generic families. Icon fonts never come
 * first, so they cannot replace the text font.
 */
export function familyList(guifont: string[], iconFallbacks: string[]): string {
  const text =
    guifont.length > 0
      ? [...guifont, ...iconFallbacks, ...DEFAULT_FAMILIES]
      : [...DEFAULT_FAMILIES, ...iconFallbacks];
  const unique = [...new Set(text.map((f) => f.replaceAll('"', "")))];
  return `${unique.map((f) => `"${f}"`).join(", ")}, ${GENERIC_FAMILIES}`;
}

export const DEFAULT_FONT: FontSpec = {
  family: familyList([], []),
  size: DEFAULT_SIZE_PX,
  linespace: 0,
};

/** Turns Neovim's `guifont` / `linespace` settings and icon fallbacks into a canvas font. */
export function fontSpecFrom(
  settings: FontSettings | null,
  iconFallbacks: string[] = [],
): FontSpec {
  const size =
    settings?.size == null ? DEFAULT_SIZE_PX : Math.round(settings.size * PX_PER_PT * 100) / 100;
  return {
    family: familyList(settings?.families ?? [], iconFallbacks),
    size,
    linespace: settings?.linespace ?? 0,
  };
}
