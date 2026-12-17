# 0009. Separate metadata and execution connections

- Status: Accepted
- Date: 2026-12-16

## Context

Browsing the tree, live checks and completion must not wait behind a running query
or a partly read result.

## Decision

- Each connection session has a **metadata** connection (tree, live checks,
  catalog) and an **execution** connection (runs). The execution connection is
  opened before a run starts.
- `SET`, temp tables and transactions stay on the execution connection.
- **Exports** re-run on a separate session, so the visible result keeps paging.

## Consequences

- Objects that exist only on the execution connection (temp tables, a manual
  `SET search_path`) appear as warnings in live checks.
- Two (or three) server connections per database connection.
