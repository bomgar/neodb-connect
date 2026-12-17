# 0011. Paged results with backpressure; cells as text

- Status: Accepted
- Date: 2026-12-16

## Context

Results can have millions of rows; the UI must show the first rows at once without
loading everything.

## Decision

- The first page (`[results] page_size`, default 500, max 10 000) arrives at once;
  more pages are fetched on scroll.
- **PostgreSQL:** the simple query protocol, so values arrive formatted by the
  server (as in `psql`); types for rendering come from preparing the statement.
  Paging uses client backpressure: an open result keeps its query running until
  read, cancelled or replaced.
- **SQLite:** the execution connection lives on a worker thread that keeps the open
  statement between page requests.
- **Cells are text or NULL**, numbers included (no precision loss in JS); cut at
  10 000 characters; binary as hex.
- **One open result per connection:** running another statement closes the
  previous result (its rows stay visible).
- **Idle results close after a minute** (`[results] idle_close_secs`, 0 = never):
  a partly read PostgreSQL result holds a snapshot and locks.

## Consequences

- Sorting and export re-run the statement instead of working on loaded rows
  (ADR 0018, 0019).
