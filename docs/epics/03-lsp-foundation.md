# Epic 03 — Language server foundation

**Status:** planned

## Goal
An in-process SQL language server that the embedded Neovim attaches to automatically
for SQL buffers, and a clear model of which connection a buffer talks to.

## Why
All SQL features (execution, diagnostics, completion) build on this channel.

## Scope
In:
- Language server running inside the app process, reachable by Neovim's built-in
  LSP client over a local channel
- App-owned Lua runtime directory, bundled with the app and prepended to
  `runtimepath` (moved here from Epic 01)
- App-injected Lua plugin that starts/attaches the client for SQL buffers (user can
  still customize keymaps via their config)
- Document synchronisation
- Buffer ↔ connection binding, derived from the file's location: a file in
  `<connection>/sql/` belongs to that connection; shown in the UI
- Creating / opening SQL files for a connection from the tree (new file lands in its
  `sql/` directory)
- Handling SQL files outside any connection directory (ask, or assign/move)
- Shared in-process state between LSP, DB layer and UI

Out:
- Actual execution (04), diagnostics (05), completion (06)

## Validation
- Create a SQL file from a tree node → file appears in that connection's `sql/`
  directory, opens in Neovim, `:checkhealth vim.lsp` shows our server attached.
- Opening that file via plain `:e` also binds it to the right connection.
- Works with the user's existing LSP setup without conflicts (e.g. they also have
  another SQL LSP configured).

## Open questions
- Is a temporary override needed (run a file against another connection without
  moving it)?
- Which SQL dialect/parsing approach underpins the server (needed in 05/06)?
- Policy if the user already runs another SQL LSP on these buffers.

## Decisions
- Binding follows the directory layout: `<connection>/sql/*.sql` → that connection.
