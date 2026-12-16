import type { FontSettings } from "../backend";
import { DEFAULT_FONT, type FontSpec } from "./renderer";

/** CSS pixels per typographic point (96 dpi / 72). */
const PX_PER_PT = 4 / 3;

/** Turns Neovim's `guifont` / `linespace` settings into a canvas font. */
export function fontSpecFrom(settings: FontSettings | null): FontSpec {
  if (!settings) {
    return DEFAULT_FONT;
  }
  const family =
    settings.families.length > 0
      ? `${settings.families.map((f) => `"${f.replaceAll('"', "")}"`).join(", ")}, monospace`
      : DEFAULT_FONT.family;
  const size =
    settings.size === null ? DEFAULT_FONT.size : Math.round(settings.size * PX_PER_PT * 100) / 100;
  return { family, size, linespace: settings.linespace };
}
