# Epic 03 — Language server foundation

**Status:** done

## Goal
An in-process SQL language server that the embedded Neovim attaches to automatically
for SQL buffers, a clear model of which connection a buffer talks to, and the
tree ↔ editor workflow: open SQL files from the tree, see the active file in the
tree, create new SQL files.

## Why
All SQL features (execution, diagnostics, completion) build on this channel.

## Scope
In:
- Language server running inside the app process, reachable by Neovim's built-in
  LSP client over a private local socket
- App-owned Lua runtime (embedded in the app), prepended to `runtimepath`
- App-injected Lua plugin that starts/attaches the client for SQL buffers (user can
  still customize keymaps via their config); `:checkhealth querymoon`
- Document synchronisation (the server keeps the open documents)
- Buffer ↔ connection binding, derived from the file's location: a file in
  `connections/<id>/sql/` belongs to that connection; shown in the UI and in Neovim
  (`b:querymoon_connection`)
- **Opening from the tree: double-click** on a SQL file opens it in Neovim and moves
  keyboard focus to the editor. The backend only accepts paths inside the working
  directory and passes the path to Neovim as an argument (never spliced into a
  command string). Default open command `:drop`; users can override it via
  `require("querymoon").setup({ open = "tab drop" })` or a Lua function
- **Active buffer → app:** the plugin notifies the app when the current buffer
  changes (however it was opened); the tree highlights the file and its connection
- "New SQL file…" on a connection creates the file in its `sql/` directory and
  opens it
- Shared in-process state between LSP, DB layer and UI

Out:
- Actual execution (04), diagnostics (05), completion (06)
- Assigning / moving SQL files that live outside a connection directory → backlog
  (they get the language server, but no connection)
- A temporary per-buffer connection override → backlog

## Slices
1. **Language server** — `querymoon-lsp` crate: `tower-lsp-server` service with document
   store and binding resolution, custom request `querymoon/bufferInfo`, served over a
   Unix socket.
2. **Neovim plugin & runtime** — embedded Lua runtime written to a private runtime
   directory, passed to Neovim; plugin attaches the client to SQL buffers, sets
   `b:querymoon_connection`, offers `open()`, health check.
3. **Editor ↔ app** — active-buffer notifications to the app, `editor_open_file`
   with path validation, `connection_new_sql_file`.
4. **Tree UI** — double-click opens, active file/connection highlighted, "New SQL
   file…" dialog, editor pane header shows the bound connection.
5. **CI & docs** — README (plugin options), validation notes.

## Progress
- [x] Slice 1 — Language server
- [x] Slice 2 — Neovim plugin & runtime
- [x] Slice 3 — Editor ↔ app
- [x] Slice 4 — Tree UI
- [x] Slice 5 — CI & docs

## Validation
Done (automated, real Neovim + real language server socket): opening a file under
`connections/<id>/sql/` attaches the `querymoon` client (server receives `didOpen`),
`b:querymoon_connection` is set, the app receives the active buffer with its
connection; plugin `open()` incl. user override, `runtimepath` reset survival,
`:checkhealth querymoon`; LSP protocol tests (sync, `querymoon/bufferInfo`, socket);
path validation for opening; new SQL files; tree opening/highlighting/new-file UI.
Done (by hand, Linux, log only): app starts the language server on
`$XDG_RUNTIME_DIR/querymoon-<pid>/lsp.sock` without plugin warnings; stale
runtime directories are removed at the next start.
Done (by hand, Linux, real window with the user's own Neovim config): double-click
open, tree highlighting following the active buffer, "New SQL file…", connection in
the editor header, `:checkhealth`. macOS is covered by CI (build + tests) only.

- Create a SQL file from a tree node → file appears in that connection's `sql/`
  directory, opens in Neovim, `:checkhealth vim.lsp` shows our server attached.
- Opening that file via plain `:e` also binds it to the right connection.
- Works with the user's existing LSP setup without conflicts (e.g. they also have
  another SQL LSP configured).

## Decisions
- Binding follows the directory layout: `<connection>/sql/*.sql` → that connection.
- **Transport:** the server listens on a Unix socket in a private per-process
  runtime directory (`$XDG_RUNTIME_DIR/querymoon-<pid>/`, else the system temp
  dir; mode 0700). Neovim connects with `vim.lsp.rpc.connect(<socket path>)`.
  Paths reach Neovim via environment variables (`QUERYMOON_LSP_SOCKET`,
  `QUERYMOON_RUNTIME`), never spliced into commands.
- **LSP crate:** `tower-lsp-server` (maintained async fork of `tower-lsp`).
- **Lua runtime:** embedded in the binary (`include_str!`) and written to the
  runtime directory at startup — no resource-path differences between dev and
  release. `--cmd` prepends it to `runtimepath` (so user config can
  `require("querymoon")`); after startup the app calls `require("querymoon")._attach(...)`
  over RPC, which also works when a plugin manager reset `runtimepath`.
- **Active buffer:** the plugin uses `rpcnotify` on the UI channel (works for
  every buffer, not only LSP-attached ones).
- **Which buffers attach:** every buffer with filetype `sql`. Files outside a
  connection directory are attached without a connection.
- **Other SQL language servers** may attach to the same buffers; nothing is
  disabled (users decide in their config, e.g. `if vim.g.querymoon then … end`).
- **Dialect/parsing** for diagnostics and completion is decided in Epics 05/06.
