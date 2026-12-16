import { useEffect } from "react";
import { getTheme, onTheme, type Theme } from "../backend";

export type ThemeSource = {
  get: () => Promise<Theme>;
  subscribe: (handler: (theme: Theme) => void) => Promise<() => void>;
};

const backendSource: ThemeSource = { get: getTheme, subscribe: onTheme };

/** CSS custom property of a theme token (`menu_selection` → `--color-menu-selection`). */
export function cssVar(token: string): string {
  return `--color-${token.replaceAll("_", "-")}`;
}

/** Sets the theme's tokens on `root`, removing tokens it no longer has. */
export function applyTheme(theme: Theme, root: HTMLElement, previous: string[] = []): string[] {
  const names = Object.keys(theme.tokens);
  for (const token of previous) {
    if (!names.includes(token)) {
      root.style.removeProperty(cssVar(token));
    }
  }
  for (const [token, color] of Object.entries(theme.tokens)) {
    root.style.setProperty(cssVar(token), color);
  }
  if (theme.scheme) {
    root.style.setProperty("color-scheme", theme.scheme);
  } else {
    root.style.removeProperty("color-scheme");
  }
  return names;
}

/** Keeps the document's theme in sync with Neovim's colorscheme. */
export function useTheme(
  source: ThemeSource = backendSource,
  root: HTMLElement = document.documentElement,
) {
  useEffect(() => {
    let active = true;
    let applied: string[] = [];
    let sawEvent = false;
    let unsubscribe: (() => void) | undefined;
    const apply = (theme: Theme) => {
      applied = applyTheme(theme, root, applied);
    };
    source
      .subscribe((theme) => {
        sawEvent = true;
        if (active) {
          apply(theme);
        }
      })
      .then((unlisten) => {
        if (!active) {
          unlisten();
          return;
        }
        unsubscribe = unlisten;
        return source.get().then((theme) => {
          if (active && !sawEvent) {
            apply(theme);
          }
        });
      })
      .catch(() => {});
    return () => {
      active = false;
      unsubscribe?.();
    };
  }, [source, root]);
}
