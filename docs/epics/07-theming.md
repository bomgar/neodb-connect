# Epic 07 — Theming

**Status:** planned

## Goal
The whole app (tree, tabs, tables, dialogs) looks consistent with the active Neovim
colorscheme, and users can override any theme token.

## Why
A themable client was an explicit requirement; deriving from Neovim avoids maintaining
two themes.

## Scope
In:
- Theme token set for the app UI
- Mapping from Neovim highlight groups / default colors to tokens
- Live update on `:colorscheme` change
- User theme override file (partial overrides)
- Light/dark handling and sensible fallbacks

Out:
- Theme marketplace / bundled theme gallery → backlog

## Validation
- Switching colorscheme in Neovim restyles the whole app immediately.
- Overriding a single token in the theme file takes effect without breaking the rest.

## Open questions
- Override format: section in `~/.config/neodb-connect/config.toml` or a separate
  theme file next to it?
- Should overrides also be settable from Lua (e.g. `require("neodb").setup{ theme = … }`)?

## Decisions
_none yet_
