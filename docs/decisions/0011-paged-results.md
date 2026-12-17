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

2026-12-17 (#39): cutting cells is an option of execution; the grid gets clipped
values, export full ones (ADR 0019).

2026-12-17 (#42): **data-modifying statements are never left open.** A partly read
`INSERT/UPDATE/DELETE/MERGE ... RETURNING` (also a PostgreSQL data-modifying CTE)
kept its autocommit transaction and locks until the result closed. Such statements
now run to completion before returning: up to 10 000 rows (`MAX_MODIFYING_ROWS`)
are kept in one page, further rows are read and dropped, and their count
(`rowsDropped`) is shown in the panel's status line. SQLite detects them exactly
(`sqlite3_stmt_readonly`); PostgreSQL from the statement's words (first word, or
`WITH` containing `INSERT`/`UPDATE`/`DELETE`/`MERGE` outside `FOR UPDATE`), since
the command tag only arrives after the rows. A false positive only means a
read-only result is read to completion (up to the cap kept).
