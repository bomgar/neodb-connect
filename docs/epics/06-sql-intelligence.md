# Epic 06 — Schema-aware SQL intelligence

**Status:** in progress

## Goal
Completion, hover and navigation informed by the live schema of the bound connection.

## Why
The main productivity gain over a plain editor, delivered through standard LSP so it
works with the user's completion plugin.

## Scope
In:
- **Completion:** keywords, schemas, tables/views, columns (alias-aware), functions;
  `.` triggers completion of a qualifier's members
- **Hover:** tables (kind, columns, comment) and columns (type, nullability, key,
  default, comment)
- **Go to definition on a table reveals it in the connection tree** (no source
  file exists; the cursor stays)
- **Schema catalog**, loaded all at once per connection and cached; refreshed after
  statements that change the schema, and by a new **"Refresh" in the context menu
  of a connection** (also reloads the tree)
- **SQL analysis behind an interface:** a tolerant, token-based analysis of our own
  (works on incomplete SQL: FROM/JOIN tables and aliases, CTEs, subqueries,
  INSERT/UPDATE/DELETE targets) that can be swapped for a parser later

Out:
- Formatting → backlog
- AI-assisted features → backlog

## Slices
1. **Catalog** (`neodb-db`) — `Session::catalog()`: schemas, tables/views with
   columns (type, nullability, key, default, comment), functions, search path, for
   PostgreSQL and SQLite. Real-engine tests.
2. **Analysis** (`neodb-lsp`) — `SqlAnalysis` trait + tolerant implementation:
   completion context at the cursor (what to complete, tables/aliases in scope) and
   the reference under the cursor. Unit tests on incomplete SQL.
3. **LSP features** — completion, hover, definition (asks the app to reveal).
   Protocol tests.
4. **App** — catalog cache per connection (load on first need, refresh after DDL
   and on demand), reveal events; tree "Refresh" and reveal in the UI.
5. **Docs**

## Progress
- [ ] Slice 1 — Catalog
- [ ] Slice 2 — Analysis
- [ ] Slice 3 — LSP features
- [ ] Slice 4 — App & tree
- [ ] Slice 5 — Docs

## Validation
- `SELECT u.| FROM users u` completes columns of `users` in the user's completion UI.
- Hover over a column shows its type.
- Go to definition on a table name reveals it in the tree.
- After `ALTER TABLE ... ADD COLUMN`, the new column is completed; "Refresh" picks
  up changes made elsewhere.

## Decisions
- **Tolerant analysis of our own, replaceable** (user's choice): behind a trait, so
  a real parser can take over later.
- **Catalog loaded all at once and cached** (user's choice); refresh via the
  connection's context menu (user's choice) and automatically after DDL runs.
- **Definition reveals in the tree** (user's choice).
- **Formatting deferred** (user's choice).
