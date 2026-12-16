# Epic 01 — Embedded Neovim editor

**Status:** planned

## Goal
The center pane is a fully usable Neovim: the app spawns `nvim --embed`, attaches as
a UI and renders the grid itself. The user's config loads, and it can detect that it
runs inside this app.

## Why
The editor is the heart of the product, and the riskiest piece technically (rendering
speed and input fidelity in a webview).

## Scope
In:
- Spawn/supervise the Neovim process; locate the system `nvim` binary, check minimum
  version (**0.13**), clear error if missing/too old
- Attach as a UI using the linegrid protocol; render text, highlights, cursor, modes
- Keyboard input incl. modifiers, IME basics, mouse (click, scroll, select)
- Resize handling, font selection and size
- User's own config is loaded; app sets `vim.g.neodb = true` *before* the user config
  runs so users can branch on it (like `vim.g.vscode`)
- Neovim's cwd is the app's working directory
- Backend→frontend event stream (redraw batches) — first real use of Tauri events,
  establishes the pattern for later epics
- An app-owned Lua runtime path for our injected plugin (empty for now)
- Clean shutdown / crash handling (restart editor, don't lose app)

Out:
- Externalized UI elements (native popupmenu, cmdline, messages) → backlog
- Multigrid / Neovim-managed splits as separate app panes → backlog
- LSP wiring (Epic 03)

## Validation
- Open the app, edit a file with the user's normal config, plugins and keymaps work.
- `:echo g:neodb` shows the flag; a config snippet `if vim.g.neodb then ... end` works.
- Typing and scrolling feel responsive on Linux (WebKitGTK) and macOS.
- Killing nvim externally shows a recoverable state.

## Open questions
- Font rendering approach in the canvas (ligatures, fallback fonts, emoji)?

## Decisions
- Flag: `vim.g.neodb = true` (plain boolean is enough).
- Neovim is a system dependency; the app does not bundle it.
- SQL files live per connection in the working directory (see Epic 02 / 03); plain
  Neovim file handling otherwise.
