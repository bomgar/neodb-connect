# 0018. Sorting re-runs the statement with ORDER BY

- Status: Accepted
- Date: 2026-12-16

## Context

Results are paged (ADR 0011), so sorting loaded rows would be wrong for the whole
result.

## Decision

- Clicking a header cycles ascending → descending → unsorted. The statement runs
  again as `select * from (<sql>) as querymoon_sorted order by <n> asc|desc`
  (column position, so names need no quoting); paging works as before.
- Sorted re-runs come from the result panel, not the language server: they replace
  only that statement's result and keep its tab, and share the
  one-run-per-connection rule and Cancel.
- A failed sort keeps the rows and says why.

## Consequences

- Statements with side effects should not be sorted (they would run again); only
  results with rows offer sorting.

2026-12-17 (#45, #40): sorting refers to a backend-held statement (run id and
index; the webview sends no SQL) and is only offered for read-only statements
(ADR 0025). The backend remembers the current sort; export uses it.
