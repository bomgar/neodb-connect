# Epic 07 — Theming

**Status:** done (to revisit)

## Goal
The whole app (tree, tabs, tables, dialogs) looks consistent with the active Neovim
colorscheme, and users can override any theme token.

## Why
A themable client was an explicit requirement; deriving from Neovim avoids maintaining
two themes.

## Scope
In:
- Theme token set for the app UI (background, surface, text, muted text, border,
  accent, selection, error, warning, menu, menu selection)
- **Derived from Neovim highlight groups:** the querymoon plugin reads `Normal`,
  `NormalFloat`, `Comment`, `WinSeparator`, `Title`, `Visual`, `CursorLine`,
  `Pmenu`, `PmenuSel`, `DiagnosticError`, `DiagnosticWarn` and `'background'`, and
  sends them on start and on every `:colorscheme`; missing colors fall back to
  values mixed from the editor's foreground/background
- Live update on `:colorscheme` change
- **Overrides in `config.toml` `[theme]`** (partial, e.g. `accent = "#c4a7e7"`),
  read at startup; invalid values are reported like other config problems
- Light/dark: the app follows `'background'`; before Neovim reports, the OS
  preference (current behaviour)

Out:
- Fonts: panels keep the system UI font (user's choice)
- Theme marketplace / bundled theme gallery → backlog

## Slices
1. **Theme mapping** (app crate) — highlight groups → tokens with fallbacks, merge
   with `[theme]` overrides; config parsing and validation. Unit tests.
2. **Plugin & events** — plugin sends highlight groups on attach and `ColorScheme`;
   `PluginEvent::Theme`; app emits theme events. Real-Neovim test.
3. **Frontend** — apply tokens as CSS variables (live), styles use the new tokens.
4. **Docs**

## Progress
- [x] Slice 1 — Theme mapping
- [x] Slice 2 — Plugin & events
- [x] Slice 3 — Frontend
- [x] Slice 4 — Docs

## Validation
Done (automated): mapping with fallbacks and overrides; `[theme]` validation;
real Neovim: theme event on attach, on `:colorscheme` and on `'background'`;
frontend applies tokens live, drops stale ones, follows the color scheme.
Done (by hand, Linux, real window): Rosé Pine light and dark; the whole app follows.
To revisit later (user): overall look, e.g. faint borders with subtle
`WinSeparator` colors. Pending: macOS.

- Switching colorscheme in Neovim restyles the whole app immediately.
- Overriding a single token in `[theme]` takes effect without breaking the rest.

## Decisions
- **Highlight groups, read by the plugin** (user's choice), sent as an event
  (live on `:colorscheme`).
- **Overrides in `config.toml` `[theme]`** (user's choice); one place for app
  settings, like `[keymaps]`.
- **No font changes** (user's choice): monospace stays in the editor (and the
  result grid as today).
- **Token mapping:** text/surface from `Normal`; app background from
  `NormalFloat` (or a slight mix towards the text color); muted from `Comment`;
  borders from `WinSeparator`; accent from `Title`; selection from `Visual`
  (`CursorLine`); menus from `Pmenu`/`PmenuSel`; error/warning from diagnostics.
- **Invalid `[theme]` entries** make the config invalid as a whole (defaults +
  problem banner), like other config errors.

