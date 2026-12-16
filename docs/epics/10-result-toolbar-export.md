# Epic 10 — Result toolbar, export & copy formats

**Status:** validating (ready for review)

## Goal
A small button bar above the result set: run controls (Cancel), export of the
result to a file in a chosen format, and a configurable copy format for selected
rows.

## Why
Getting data out of the result panel (into a spreadsheet, a ticket, a script) is one
of the most frequent things done in a DB client. The bar also gives the scattered
result actions (Cancel, loading state) one obvious home.

## Scope
In:
- Toolbar above the result grid; the Cancel button moves there (it stays visible
  while a query runs)
- Export to a file: **CSV, TSV, JSON**, formats behind one interface so more can be
  added later. Export **runs the statement again** and **streams** the rows straight
  into the file (never rendered in the result view), so results of any size work;
  progress and Cancel in the toolbar
- Header row on/off, configurable (toolbar, default from `config.toml`)
- Selection: rows (one or several: click the row number, shift/ctrl-click), columns
  (ctrl-click a header, shift extends; a plain header click sorts, epic 08), single
  cell (click)
- Copy (keyboard shortcut and button): selected rows or columns go to the clipboard
  in the copy format chosen in the toolbar; **a single cell copies just its value**,
  without any format
- Copy format: remembered for the whole app; the default comes from `config.toml`
  and is **TSV**

Out:
- Sorting (done in 08), filtering (not wanted), query history → 12
- Inline editing → backlog

## Validation
Done (automated): writers (quoting rules per format, exact numbers and key order in
JSON Lines, unique keys, streaming in chunks); export against real SQLite (25 001
rows in pages with progress, JSON/TSV without header, failures and cancel leave no
file); settings (defaults, remembered, broken state file); selection model; toolbar
(copy cell/rows/columns, format and header, export progress/cancel/result, Cancel
query).
Pending by hand: clipboard and save dialog in the real window; pasting into a
spreadsheet; macOS.

- Select rows, copy, paste into a spreadsheet: columns and rows land correctly with
  TSV; switching the copy format to CSV changes what is pasted.
- Export a large result (more rows than loaded) to CSV and TSV; the files open
  correctly in a spreadsheet, including values with separators, quotes, newlines and
  NULLs.
- Cancel works from the toolbar.

## Slices
1. **Formats** — CSV, TSV, JSON Lines writers in Rust (one implementation for copy
   and export), header option, NULL handling.
2. **Export** — re-run on its own connection, stream pages into the file, progress
   and cancel; save dialog.
3. **Settings** — `[results]` defaults in `config.toml`, app-wide state file for the
   chosen copy format and header option.
4. **Toolbar & selection UI** — toolbar (Cancel, Export, copy format, header,
   Copy), row/column/cell selection, copy to the clipboard.
5. **Docs**

## Progress
- [x] Slice 1 — Formats
- [x] Slice 2 — Export
- [x] Slice 3 — Settings
- [x] Slice 4 — Toolbar & selection UI
- [x] Slice 5 — Docs

## Decisions
- **Export re-runs the statement and streams to the file** (user's choice): no
  size limit, nothing rendered.
- **Formats: CSV, TSV, JSON** first (user's choice); others later.
- **Header row configurable** (user's choice).
- **Copy format per app, default from `config.toml`, TSV by default** (user's
  choice).
- **Rows and columns copy in the copy format; a single cell copies its raw value**
  (user's choice).
- **JSON = JSON Lines** (user's choice): one compact object per row and line, keyed
  by column name (repeated names get a suffix); numbers, booleans and JSON columns
  as JSON values, other values as strings, NULL as `null`. No header.
- **NULL:** empty field in CSV/TSV, `null` in JSON, `NULL` for a single copied cell.
- **Export on its own connection**, so the visible result keeps paging.
- **Remembered settings in `$XDG_STATE_HOME/neodb-connect/state.toml`**; the app
  never writes `config.toml`.
- **Column selection with Ctrl-click on a header** (plain click sorts since epic 08).
- **Copy and save dialog run in the backend** (Tauri clipboard and dialog plugins):
  the frontend never names a file to write, and needs no plugin permissions.
- **Exports write to `<file>.partial`** and rename when complete: a failed or
  cancelled export leaves nothing behind.
- **TSV quoting** only for tabs, line breaks or a leading quote (as spreadsheets
  read TSV); CSV quotes per RFC 4180 and ends lines with CRLF.
- **The toolbar's Cancel replaces the one in the panel header.**

