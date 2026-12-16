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
- Export the result to a file: CSV and TSV first, built so further formats can be
  added (formats behind one interface)
- Row selection: one or several rows (click, shift/ctrl-click, keyboard)
- Copy (keyboard shortcut and button) puts the selected rows in the clipboard in the
  copy format chosen in the toolbar, e.g. TSV (pastes into spreadsheets), CSV, …
- The chosen copy format is remembered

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
- Export scope: only the rows loaded so far, or the whole result (fetch the
  remaining pages or run the statement again for the export)?
- Formats after CSV/TSV: JSON, Markdown table, SQL `INSERT`s, …? Header row on/off?
- How NULL is written per format (empty, `NULL`, `\N`)?
- Where the copy format is remembered: per app (config/state file) or per
  connection? Should it be settable in `config.toml`?
- Column selection / single-cell copy as well, or rows only for now?

## Decisions
_none yet_
