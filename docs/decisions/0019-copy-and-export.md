# 0019. Copy and export: one writer, streamed export by re-running

- Status: Accepted
- Date: 2026-12-16

## Context

Getting data out of the result panel is one of the most frequent actions; results
can be larger than what is loaded.

## Decision

- **Formats: TSV (default), CSV, JSON Lines**, behind one Rust writer used for copy
  and export. CSV per RFC 4180 with CRLF; TSV quotes only for tabs, line breaks or
  a leading quote (as spreadsheets read it); JSON Lines = one compact object per
  row keyed by column name (repeated names get a suffix), numbers/booleans/JSON as
  JSON values, NULL as `null`, no header.
- NULL: empty field in CSV/TSV, `null` in JSON, `NULL` for a single copied cell.
- **Rows and columns copy in the chosen format; a single cell copies its raw
  value.** Header row optional.
- Copy format and header are remembered app-wide (`state.toml`), defaults from
  `config.toml` `[results]`.
- **Export re-runs the statement on its own session and streams pages** into
  `<file>.partial`, renamed when complete (failures and cancel leave nothing).
  Progress and Cancel in the toolbar.
- **Clipboard and save dialog run in the backend** (Tauri plugins): the frontend
  never names a file to write and needs no plugin permissions.

## Consequences

- Exporting runs the query a second time.
