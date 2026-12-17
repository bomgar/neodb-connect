# Epic 05 — Diagnostics

**Status:** done

## Goal
SQL problems show up as LSP diagnostics in Neovim: problems found while typing and
database errors after execution, mapped to the correct position.

## Why
Uses Neovim's native diagnostic UI (signs, virtual text, `vim.diagnostic` jumps)
instead of a custom error view.

## Scope
In:
- **Live checks by the database:** shortly after typing stops (debounced, ~500 ms),
  each changed statement is *prepared* (not executed) on the connection's metadata
  session: PostgreSQL parses and analyses it, SQLite compiles it. Exact for the
  dialect, nothing runs
- Severity: syntax errors are **errors**; everything else the database reports
  while preparing (unknown table/column/function, ...) is a **warning**, since a
  statement may depend on earlier statements of the file that have not run yet
- Unchanged statements are not checked again (results cached by statement text)
- Opening a SQL file **connects automatically** in the background; a failed connect
  is reported once, not on every keystroke, and retried later
- Execution errors (from Epic 04) stay as diagnostics until the statement is edited
  or run again; they move with the statement when lines above change
- Errors that are not about the SQL (connection lost, database locked) produce no
  diagnostic

Out:
- Linting/style rules → backlog
- Local (offline) parsing → backlog, if ever needed

## Slices
1. **Check API** (`querymoon-db`) — `Session::check(sql)` on the metadata connection:
   syntax vs other problems, position, no side effects. Real-engine tests.
2. **Live diagnostics** (`querymoon-lsp`) — debounced checks per document, cache by
   statement text, merge with execution diagnostics, lifecycle. Protocol tests.
3. **App wiring** — checks through the connection manager (auto-connect, failure
   reported once, retry backoff); end-to-end test with real Neovim.
4. **Docs**

## Progress
- [x] Slice 1 — Check API
- [x] Slice 2 — Live diagnostics
- [x] Slice 3 — App wiring
- [x] Slice 4 — Docs

## Validation
Done (automated): `check` against real SQLite and PostgreSQL (syntax error vs
warning, position, nothing executed, failures that are not about the SQL give no
problem); language server (debounce, cache by statement text, version guard, run
failures move with and drop on editing their statement, re-check after runs,
unreachable database reported once); app (auto-connect, backoff); end to end with
real Neovim + SQLite: an unknown column becomes a warning without running.
Done (by hand, Linux, real window, PostgreSQL): errors and warnings while typing,
including the user's `virtual_lines = { current_line = true }` setup. (It stayed
empty at first because FixCursorHold.nvim puts `CursorHold` in `eventignore`, which
blocks Neovim's initial render; that plugin is obsolete since Neovim 0.8.)
Pending: macOS.

- Typo in a keyword is underlined (error) before running.
- A misspelled table name is underlined (warning) before running.
- Postgres error with a position points to the right token after execution.
- `]d` / `[d` and the user's diagnostic config work as usual.

## Decisions
- **The database checks the SQL** (user's choice): exact per dialect, no parser of
  our own with false positives; needs a connection.
- **Unknown objects are warnings, syntax errors errors** (user's choice).
- **Debounced while typing** (user's choice).
- **Auto-connect on opening a SQL file** (user's choice).
- **Execution errors live until their statement changes or runs again**, then the
  live check takes over.
- **Checks run on the metadata connection:** they never wait for a running query.
  Objects that only exist in the execution session (temp tables, `SET search_path`)
  show as warnings.
- **Failed connects are retried after 30 s** at the earliest, reported once until
  a check succeeds again.

