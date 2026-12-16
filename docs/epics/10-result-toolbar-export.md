# Epic 10 — Result toolbar, export & copy formats

**Status:** planned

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
- Selection: rows (one or several: click, shift/ctrl-click, keyboard), columns
  (header click), single cell
- Copy (keyboard shortcut and button): selected rows or columns go to the clipboard
  in the copy format chosen in the toolbar; **a single cell copies just its value**,
  without any format
- Copy format: remembered for the whole app; the default comes from `config.toml`
  and is **TSV**

Out:
- Sorting, filtering, query history → 08
- Inline editing → backlog

## Validation
- Select rows, copy, paste into a spreadsheet: columns and rows land correctly with
  TSV; switching the copy format to CSV changes what is pasted.
- Export a large result (more rows than loaded) to CSV and TSV; the files open
  correctly in a spreadsheet, including values with separators, quotes, newlines and
  NULLs.
- Cancel works from the toolbar.

## Open questions
- How NULL is written: proposal empty field in CSV/TSV, `null` in JSON, `NULL`
  for a single copied cell; configurable later if needed.
- JSON shape: proposal an array of objects keyed by column name (repeated names get
  a suffix), numbers/booleans/JSON columns as JSON values, the rest as strings.
- Export connection: proposal its own connection, so the visible result keeps
  paging while an export runs.
- Where "remembered for the whole app" lives: proposal a small state file under
  `$XDG_STATE_HOME/neodb-connect/` (config.toml stays hand-edited).

## Decisions
- **Export re-runs the statement and streams to the file** (user's choice): no
  size limit, nothing rendered.
- **Formats: CSV, TSV, JSON** first (user's choice); others later.
- **Header row configurable** (user's choice).
- **Copy format per app, default from `config.toml`, TSV by default** (user's
  choice).
- **Rows and columns copy in the copy format; a single cell copies its raw value**
  (user's choice).
