# 0006. Connections as TOML files in the working directory

- Status: Accepted
- Date: 2026-12-16

## Context

Connections should be hand-editable, shareable and versionable together with the
SQL written for them.

## Decision

- Layout: `<working_dir>/connections/<id>/connection.toml` and
  `<working_dir>/connections/<id>/sql/*.sql`. The **directory name is the id**
  (letters, digits, `-`, `_`, `.`; not starting with `.`); an optional `name` is
  the display name.
- A SQL file's connection is **where it lives**: `<id>/sql/` binds it to `<id>`.
- Engine-tagged TOML schema (`engine = "postgres"` with host, port, database,
  user, `ssl_mode` = disable|prefer|require, `password` = "keyring"|"prompt"|"none"|
  `{ env = "VAR" }` (`prompt`: ADR 0028), optional `default_schema`; or `engine = "sqlite"` with `path`,
  absolute, `~/…` or relative to the connection directory). Unknown keys and
  literal passwords are rejected.
- The app edits TOML with **`toml_edit`**, keeping comments and formatting.
- The directory is **watched**; changes on disk (including `:w new.sql` in Neovim)
  appear immediately.
- **Delete** removes `connection.toml` and the keychain entry; SQL files are kept.
- Renaming = renaming the directory by hand (the password must be entered again).
- One database per PostgreSQL connection.
- 2026-12-17: testing a config in the dialog sends the keychain password only
  if engine, host, port, database and user match the saved config of that id
  (a stored password never goes to another server).

## Consequences

- No database of our own for app data; everything is plain files.
- The tree is app UI only.
