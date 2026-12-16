# Epic 02 — Connections & database tree

**Status:** planned

## Goal
Users can create, edit, test and delete connections to PostgreSQL and SQLite, and
browse them in a tree (connection → database/schema → tables/views → columns, …).

## Why
Needed before anything can execute; also introduces the driver abstraction that later
databases plug into.

## Scope
In:
- Connection model stored as TOML in the working directory, one subdirectory per
  connection (layout in CLAUDE.md); hand-editable, reloaded when changed on disk
- Each connection directory has a `sql/` subdirectory for its SQL files; the tree
  lists them under the connection, next to the database objects
- The connection directories are watched: files created, renamed or deleted outside
  the tree (including `:w new.sql` in Neovim) appear immediately
- Secrets never written to the TOML (the directory may be committed to git): OS
  keychain / secret service, optionally environment variable references
- Driver abstraction with PostgreSQL and SQLite implementations
- Connect / disconnect / test connection
- Lazy-loading metadata tree; refresh
- Connection dialog UI

Out:
- SSH tunnels, SSL client certs advanced options → backlog
- Other database engines → backlog
- Tree actions beyond basic ones (DDL generation, data editing) → later

## Validation
- Add a local Postgres and a SQLite file, both show a browsable tree.
- Wrong password gives a clear error; credentials survive app restart without
  appearing in the config file.
- Creating a connection in the UI produces the expected directory and TOML file;
  editing the TOML by hand is picked up by the app.

## Open questions
- TOML schema (field names, per-engine options, how a secret reference looks)?
- Directory name = connection id? Rename semantics?
- Connection pooling vs. one session per editor buffer (matters for transactions,
  `SET` statements, temp tables)?
- Should the tree also be accessible from inside Neovim (e.g. a picker), or UI-only?

## Decisions
- Connections are TOML files in the working directory, one subdirectory per
  connection, with a `sql/` subdirectory for that connection's SQL files.
