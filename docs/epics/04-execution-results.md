# Epic 04 — Query execution & result tables

**Status:** done

## Goal
Execute SQL from the editor through the LSP (command / code action) and show results
as real, virtualized tables in the result panel.

## Why
This is the core loop of a DB client; it completes milestone M2.

## Scope
In:
- Execute **statement under cursor**, **visual selection**, or **whole buffer** as
  LSP actions (`workspace/executeCommand`, also offered as code actions)
- Statement splitting appropriate for the dialect (quotes, comments, PostgreSQL
  dollar quoting, SQLite trigger bodies)
- Default **buffer-local keymaps** in SQL buffers, plus `:QuerymoonRun…` commands and
  `<Plug>` mappings. Keymaps are configured in the app's `config.toml`
  (`[keymaps]`), which the app hands to the plugin; an empty string disables one
- Results delivered to the result panel (not into the buffer); **results belong to
  a buffer** — switching buffers in Neovim switches the panel to that buffer's last
  results
- Virtualized table that handles large result sets; rows are **paged**: the first
  page arrives immediately, further pages are fetched on scroll. Page size is
  configurable (`[results] page_size`, default 500, capped at 10 000)
- Non-query results (rows affected, timing)
- Multiple result sets (running several statements) → tabs
- Cancellation of running queries from a keymap and from the UI; progress shown in
  Neovim (LSP `$/progress`) and in the panel
- Basic type-aware cell rendering (NULL, numbers, booleans, dates, JSON, binary)
- **Errors** are shown in the panel *and* published as an LSP diagnostic on the
  failed statement (at the database's position when it reports one). Running the
  buffer again clears them. Epic 05 refines diagnostics (checks without running)
- **Autocommit:** every statement commits on its own; explicit `BEGIN`/`COMMIT` in
  SQL works because each connection keeps one session

Out:
- Sorting/filtering/export/editing in the grid (08)
- Transaction management UI → backlog
- Syntax checks without running (05)

## Slices
1. **Execution core** (`querymoon-db`) — statement splitter, `Session::execute` returning
   columns + first page or rows affected, typed cell values, paging of the open
   result, cancellation handle. Real-engine tests.
2. **Language server commands** (`querymoon-lsp`) — `querymoon.run` (statement / selection /
   buffer) and `querymoon.cancel` commands, code actions, `$/progress`, diagnostics on
   failure; execution behind a trait the app implements. Protocol tests.
3. **App wiring** — results per buffer, events to the UI, `result_fetch` (next page)
   and `query_cancel` commands, config `[keymaps]` / `[results]`.
4. **Neovim plugin** — commands, `<Plug>` mappings, default keymaps from config.
5. **Result panel UI** — tabs per result set, virtualized grid, type-aware cells,
   status line (rows, time), load-on-scroll, cancel button, error view, follows the
   active buffer.
6. **CI & docs** — README (keymaps, config), validation notes.

## Progress
- [x] Slice 1 — Execution core
- [x] Slice 2 — Language server commands
- [x] Slice 3 — App wiring
- [x] Slice 4 — Neovim plugin
- [x] Slice 5 — Result panel UI
- [x] Slice 6 — CI & docs

## Validation
Done (automated): splitter (quotes, comments, dollar quoting, trigger/`BEGIN ATOMIC`
bodies); execution against real SQLite and PostgreSQL (typed columns, text cells,
paging, closing a 100M-row result quickly, error positions, cancellation, explicit
transactions); language server protocol (run modes, UTF-8/16 positions, progress,
diagnostics, cancel, code actions); app executor (events, one run per connection,
paging by result id, cancel); end to end with real Neovim + language server +
SQLite: default keymaps (statement, next line, visual selection), `:QuerymoonRunFile`,
failure diagnostic at the token; result panel (tabs, virtualization, load more,
errors, follows the active buffer).
Done (by hand, Linux, real window): running statements, selections and files,
paging through a 200k-row table, cancelling, errors as diagnostics, results per
buffer. Added after review: resizable columns (incl. row numbers), row detail view
with indented JSON, a prominent Cancel query button with elapsed time.
Pending: macOS (CI's macOS runner was unavailable for the last commits).

- `SELECT` on a large table appears instantly with the first rows and scrolls smoothly.
- Running a long query and cancelling it works from Neovim keymap and UI.
- Default keymaps exist and the user can remap them in `config.toml`.
- A failing statement shows the error in the panel and as a diagnostic.

## Decisions
- **Trigger:** LSP `workspace/executeCommand` (`querymoon.run` with `{uri, mode, range}`),
  also offered as code actions; the plugin maps keys to these. Keeps "everything SQL
  goes through LSP".
- **Keymap configuration in `config.toml`** (user's choice): one place for app
  settings; the plugin gets them when it attaches.
- **Paging** (user's choice): first page on run, more on scroll, page size limited.
- **Errors:** panel + diagnostic already now (user's choice).
- **Autocommit** (user's choice).
- **Separate execution connection:** each session opens a second connection for
  executing (lazily). Metadata (tree, later completion) never waits behind a running
  query or an open result, and an open result survives browsing.
- **PostgreSQL values as text:** statements run over the simple query protocol, so
  values arrive formatted by the server (as in `psql`); types for rendering come
  from preparing the statement first. Paging uses the client's backpressure: an open
  result keeps its query running until read to the end, cancelled, or replaced by
  the next statement (which cancels it).
- **SQLite worker thread:** the execution connection lives on its own thread that
  keeps the open statement between page requests.
- **Cells are text or NULL**, numbers included (no precision loss in JS); cells are
  cut at 10 000 characters, binary is shown as hex.
- **Default keymaps:** `<C-CR>` (statement / selection), `<C-S-CR>` (file),
  `<C-F2>` (cancel). `<C-c>` was avoided (Neovim's interrupt key); our GUI tells
  `<C-S-…>` and `<C-CR>` apart, unlike most terminals.
- **Selection of the shown statement:** the panel follows the running statement,
  jumps to a failure, and shows the last result set when a run completes.
- **Idle results close after a minute** (user's request; `[results]
  idle_close_secs`, 0 = never): a partly read result holds its query open, in
  PostgreSQL with a snapshot and read locks, so it should not linger.
- **Cancel is repeated until the run stops**, and the execution connection is
  opened before a run starts: a cancel landing before the connection existed, or
  between two statements, used to be lost (found by a flaky CI test).
- **One open result per connection:** running another statement on the same
  connection closes the previous result (its rows stay visible; no more pages).

