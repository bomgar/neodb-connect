# Epic 06 — Schema-aware SQL intelligence

**Status:** planned

## Goal
Completion, hover and navigation informed by the live schema of the bound connection.

## Why
The main productivity gain over a plain editor, delivered through standard LSP so it
works with the user's completion plugin.

## Scope
In:
- Completion: keywords, schemas, tables, columns (alias-aware), functions
- Hover: table/column info (type, nullability, comments)
- Go to definition / "reveal in tree" for tables
- Schema metadata cache with refresh
- Formatting (if a suitable approach exists) — candidate, may be deferred

Out:
- AI-assisted features → backlog

## Validation
- `SELECT u.| FROM users u` completes columns of `users` in the user's completion UI.
- Hover over a column shows its type.
- Jump from a table name reveals it in the tree.

## Open questions
- Depth of SQL analysis needed (CTEs, subqueries, joins) for good-enough completion?

## Decisions
_none yet_
