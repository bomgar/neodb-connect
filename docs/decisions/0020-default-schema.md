# 0020. Default schema per PostgreSQL connection

- Status: Accepted
- Date: 2026-12-16

## Context

Many databases keep their tables in one non-`public` schema; qualifying every name
is tedious and makes SQL files less portable.

## Decision

- Chosen in the tree ("Use as default schema"), **per connection**, shown **bold**;
  stored as `default_schema` in `connection.toml` (travels with the SQL files; the
  connection dialog leaves it untouched).
- `search_path` becomes `<schema>, public` on both connections; a change applies
  at once to the metadata connection and before the next statement on the
  execution connection; the catalog reloads.
- **A manual `SET search_path` wins** until reconnect (or until the default is
  changed again).
- PostgreSQL only.

## Consequences

- Per-file overrides (#30) and other session settings (#31) are ideas for later.

2026-12-18: MySQL connections use the same mechanism for their default database
(stored as `database`, applied with `USE`); see ADR 0030.
