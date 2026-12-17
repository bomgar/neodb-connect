# Epic 08 — Result grid power features

**Status:** done

## Goal
The result panel becomes a productive tool: sort and navigate.

## Scope
In:
- **Sorting re-runs the statement on the database:** clicking a column header
  cycles ascending → descending → unsorted; the statement is run again as
  `select * from (<statement>) as querymoon_sorted order by <n> asc|desc` (by column
  position, so names never need quoting), paging works as before. Only for results
  with rows. The sorted column shows ▲/▼; other tabs of the run are untouched; a
  failed sort keeps the rows and says why
- **Vim-like keys inside the grid** (when it has focus): a cell cursor moved with
  `h` `j` `k` `l` / arrows, `0` `$` (first/last column), `gg` `G`, `Ctrl-d`
  `Ctrl-u` (half page), `Enter`/`o` opens the row detail; existing mouse handling
  stays
- **Column reorder** by dragging a header (display only; sorting still refers to
  the query's column)

Out:
- Filtering (user's choice: not wanted)
- Jumping into the grid from Neovim (user's choice: keys only inside the grid)
- Query history → epic 12
- Toolbar, row selection, copy formats and export → 10
- Inline data editing and committing changes → backlog (large topic)

## Slices
1. **Sorted re-run** (app) — `result_sort` command: wraps the statement, runs it as
   a one-statement run on the connection (busy check, cancel, paging), returns the
   result. Tests against real SQLite/PostgreSQL wrapping.
2. **Grid UI** — sort on header click with indicator, cell cursor and vim keys,
   header drag to reorder.
3. **Docs**

## Progress
- [x] Slice 1 — Sorted re-run
- [x] Slice 2 — Grid UI
- [x] Slice 3 — Docs

## Validation
Done (automated): wrapping (incl. CTEs, VALUES, trailing comments) on real SQLite
and PostgreSQL; single runs with paging, busy check and cancel; sort cycle,
indicator, failure keeps rows; vim keys and click cursor; header drag reorder;
grip clicks do not sort.
Done (by hand, Linux, real window): sorting on the 200k-row table, grid keys,
detail view; fixed after review: sort indicator kept visible in narrow columns,
panel headers of equal height. Pending: macOS.

- Sorting a 200k-row result by a column shows the first page of the whole result
  in that order, and scrolling continues in order.
- The grid can be used without the mouse once focused.
- Reordered columns stay reordered while sorting.

## Decisions
- **Sort = re-run with ORDER BY** (user's choice): correct for the whole result,
  not just the loaded rows.
- **No filter** (user's choice).
- **Vim keys only inside the grid** (user's choice).
- **Query history moves to its own epic** (user's choice).
- **Sorted re-runs are not language-server runs:** they come from the result panel
  (a grid action, not an editor interaction), replace only that statement's result
  and keep its tab; they share the one-run-per-connection rule and Cancel.

