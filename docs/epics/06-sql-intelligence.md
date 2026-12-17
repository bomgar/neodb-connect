# Epic 06 — Schema-aware SQL intelligence

**Status:** done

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
1. **Catalog** (`querymoon-db`) — `Session::catalog()`: schemas, tables/views with
   columns (type, nullability, key, default, comment), functions, search path, for
   PostgreSQL and SQLite. Real-engine tests.
2. **Analysis** (`querymoon-lsp`) — `SqlAnalysis` trait + tolerant implementation:
   completion context at the cursor (what to complete, tables/aliases in scope) and
   the reference under the cursor. Unit tests on incomplete SQL.
3. **LSP features** — completion, hover, definition (asks the app to reveal).
   Protocol tests.
4. **App** — catalog cache per connection (load on first need, refresh after DDL
   and on demand), reveal events; tree "Refresh" and reveal in the UI.
5. **Docs**

## Progress
- [x] Slice 1 — Catalog
- [x] Slice 2 — Analysis
- [x] Slice 3 — LSP features
- [x] Slice 4 — App & tree
- [x] Slice 5 — Docs

## Validation
Done (automated): catalog from real SQLite and PostgreSQL (columns with types,
keys, defaults, comments; views; functions without internal ones; search path);
tolerant analysis on incomplete SQL (aliases, FROM lists, joins, subquery scopes,
CTEs incl. `*`, derived tables, INSERT targets, quoting, only the statement at the
cursor); completion/hover/definition resolution; protocol tests; app (catalog
cache, reload after DDL and on refresh, reveal with kind); end to end in real
Neovim: completion after `q.` and hover on a table; tree reveal and refresh.
Done (by hand, Linux, real window, blink.cmp): completion with aliases and CTEs,
hover, reveal in tree. (blink.cmp showed only buffer words at first because the
user's config limited SQL buffers to `snippets` and `buffer` sources.)
Pending: macOS.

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
- **Definition returns the name's own position** (so the cursor stays) and asks the
  app to reveal the table; a table has no file to jump to.
- **Completion leaves filtering to the client:** all candidates for the context
  are returned, with sort order (columns before keywords in expressions, keywords
  first at a statement start) and quoting where a name needs it.
- **Unqualified names resolve via the search path, then any schema** with that
  name.

