# Epic 11 — Default schema

**Status:** done

## Goal
A connection (and possibly a single SQL file) can have a default schema, so queries
can name tables without the schema: `select * from orders` instead of
`select * from shop.orders`.

## Why
Many databases keep their tables in one non-`public` schema; qualifying every name
is tedious and makes SQL files less portable between environments.

## Scope
In:
- **Default schema per connection (PostgreSQL)**, set in the tree: "Use as default
  schema" / "Clear default schema" in a schema's context menu. The default schema
  is shown **bold** with a muted "default" label
- **Persistent:** stored as `default_schema` in the connection's `connection.toml`
  (the connection dialog keeps it untouched)
- **Applied everywhere:** `search_path` is set to `<schema>, public` on connect, on
  the metadata connection (tree, live checks, completion, hover) and the execution
  connection (running); a change applies at once, without reconnecting
- **A user's own `SET search_path` wins** on the execution connection until the
  next reconnect (or until the default is changed again)

Out:
- SQLite (no schemas in that sense, only attached databases)
- Per-file override → backlog
- Other session settings (role, time zone, …) → backlog

## Validation
Done (automated): config parsing/writing (comments kept, dialog saves keep the
key); PostgreSQL: unqualified names run, check and complete in the default schema,
a user's SET wins until the default is set again, clearing returns to the server
default; manager (PostgreSQL only, saved, applied to the open session); tree menu,
bold, refresh, errors.
Done (by hand, Linux, real window): default schema from the tree, bold, unqualified queries. Pending: macOS.

- With default schema `shop`, `select * from orders` runs, is not flagged by the
  live check, and completes/hovers columns of `shop.orders`.
- Changing the default schema takes effect without restarting the app.

## Decisions
- **Chosen in the tree, per connection, shown bold** (user's choice).
- **Persistent in `connection.toml`** (user's choice: persistent; stored with the
  connection so it travels with the SQL files).
- **A manual `SET search_path` is fine until reconnect** (user's choice).
- `search_path` is `<schema>, public` (just `public` if that is the default).
- A change is applied to the metadata connection at once and to the execution
  connection before its next statement; the schema catalog reloads.
