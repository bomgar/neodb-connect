# 0014. Tolerant SQL analysis of our own, behind a trait

- Status: Accepted
- Date: 2026-12-16

## Context

Completion and hover need to understand incomplete SQL while typing (aliases, CTEs,
subqueries). Full parsers fail on incomplete input or differ per dialect.

## Decision

- A **tolerant, token-based analysis** (`analysis/tolerant.rs`) finds the
  completion context at the cursor and the reference under the cursor: FROM/JOIN
  tables and aliases, CTEs, subqueries and derived tables, INSERT/UPDATE/DELETE
  targets, quoting, only the statement at the cursor.
- 2026-12-17: also the table of `CREATE [UNIQUE] INDEX … ON [ONLY] t` (in scope for
  the whole statement) and of `REFERENCES t (…)` (in scope only in its column list);
  a table name is expected after either (#73).
- 2026-12-18: after `TABLE` (`ALTER TABLE [IF EXISTS] [ONLY] t`, `CREATE TABLE [IF
  NOT EXISTS] t`, ...) the name never has an alias, so an action keyword (`ADD`,
  `DROP`, ...) is not read as one; columns of `t` are expected after `ALTER COLUMN`,
  `DROP COLUMN [IF EXISTS]` and `RENAME COLUMN` (#76).
- It sits behind the **`SqlAnalysis` trait**, so a real parser can replace it.

## Consequences

- Analysis gaps show up as missing completions, never as wrong diagnostics
  (diagnostics come from the database, ADR 0013).
