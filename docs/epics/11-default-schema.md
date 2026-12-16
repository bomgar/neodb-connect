# Epic 11 — Default schema

**Status:** planned

## Goal
A connection (and possibly a single SQL file) can have a default schema, so queries
can name tables without the schema: `select * from orders` instead of
`select * from shop.orders`.

## Why
Many databases keep their tables in one non-`public` schema; qualifying every name
is tedious and makes SQL files less portable between environments.

## Scope
In:
- Default schema per connection, stored in `connection.toml` and editable in the
  connection dialog
- Applied consistently everywhere SQL meets the database: running queries, live
  checks (Epic 05) and completion/hover (Epic 06, unqualified names resolve there
  first)
- Visible where it matters (e.g. editor header next to the connection, tree)
- Quick way to change it (e.g. tree context menu on a schema: "Use as default")

Out:
- Changing other session settings (role, time zone, …) → backlog

## Validation
- With default schema `shop`, `select * from orders` runs, is not flagged by the
  live check, and completes/hovers columns of `shop.orders`.
- Changing the default schema takes effect without restarting the app.

## Open questions
- PostgreSQL: set it as `search_path` (default schema first, then `public`?) or
  only as the first entry? Does a `SET search_path` in the user's own SQL win until
  reconnect?
- SQLite has no schemas in that sense (attached databases only): skip, or map to
  the attached database name?
- Per SQL file override (e.g. a comment/directive or a buffer setting) as well, or
  per connection only for now? (Related backlog item: per-buffer connection
  override.)
- Should a change apply to already open sessions immediately (re-set on all
  connections) or on next connect?

## Decisions
_none yet_
