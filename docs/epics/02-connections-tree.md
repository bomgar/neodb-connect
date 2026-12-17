# Epic 02 — Connections & database tree

**Status:** done

## Goal
Users can create, edit, test and delete connections to PostgreSQL and SQLite, and
browse them in a tree (connection → schema → tables/views → columns), next to the
connection's SQL files.

## Why
Needed before anything can execute; also introduces the driver abstraction that later
databases plug into.

## Scope
In:
- Connection model stored as TOML in the working directory, one subdirectory per
  connection; hand-editable, reloaded when changed on disk
- Each connection directory has a `sql/` subdirectory; the tree lists its SQL files
  under the connection, next to the database objects
- The connection directories are watched: files created, renamed or deleted outside
  the tree (including `:w new.sql` in Neovim) appear immediately
- Secrets never written to the TOML: OS keychain / secret service, or an
  environment variable reference
- Driver abstraction with PostgreSQL and SQLite implementations
- Connect / disconnect / test connection, with clear errors
- Lazy-loading metadata tree; refresh
- Connection dialog UI: create, edit, test, delete

Out:
- SSH tunnels, client certificates, `verify-full` TLS → backlog
- Other database engines → backlog
- Browsing other databases of a PostgreSQL server (one database per connection)
- Renaming a connection's directory from the UI (display name is editable)
- Opening SQL files from the tree (Epic 03)
- Tree actions beyond basic ones (DDL generation, data editing) → later

## Slices
1. **Connection files** — `querymoon-db` crate: TOML schema (parse, validate, write
   preserving comments), working-directory store (list, read, save, delete,
   SQL files), secret store (keychain + in-memory for tests).
2. **Drivers & metadata** — driver abstraction; PostgreSQL (`tokio-postgres`) and
   SQLite (`rusqlite`) sessions: connect/test, schemas, tables/views, columns.
3. **Backend wiring** — connection manager (lazy metadata sessions), Tauri commands
   for the tree and connection CRUD, file watcher → change events.
4. **Tree UI** — lazy tree with connection status, SQL files, columns, keyboard
   navigation, context menu (connect, disconnect, refresh, edit, delete).
5. **Connection dialog** — create/edit/test/delete, password to the keychain.
6. **CI & docs** — PostgreSQL service in CI, README, validation notes.

## Progress
- [x] Slice 1 — Connection files
- [x] Slice 2 — Drivers & metadata
- [x] Slice 3 — Backend wiring
- [x] Slice 4 — Tree UI
- [x] Slice 5 — Connection dialog
- [x] Slice 6 — CI & docs

## Validation
Done (automated): TOML parsing/validation/comment-preserving writes, store
operations, keychain store (mock backend), SQLite metadata, PostgreSQL metadata and
wrong-password error against a real PostgreSQL 17 (locally and in CI), connection
manager (tree, sessions, save/delete/test, reconcile), watcher, tree UI (keyboard,
context menu, lazy loading, change events), dialog (create/edit/test/save/delete).
Done (by hand, Linux): app starts with the platform keychain and a sandboxed
working directory with SQLite, PostgreSQL and broken connections.
Done (by hand, Linux, screenshots 2026-12-16): connecting SQLite and PostgreSQL from
the tree (status dots, SQL files, schemas), the config-error tooltip, the context
menu, the "new connection" dialog. Fixed: double-click selected label text in
WebKitGTK (needs `-webkit-user-select`).
Done (by hand, Linux, real window): expanding schemas → tables → columns on
PostgreSQL and SQLite, dialog validation and saving, invalid connection shown with
its problem. macOS keychain is covered by CI build/tests only (keychain test is
`#[ignore]`d there).

- Add a local Postgres and a SQLite file, both show a browsable tree.
- Wrong password gives a clear error; credentials survive app restart without
  appearing in the config file.
- Creating a connection in the UI produces the expected directory and TOML file;
  editing the TOML by hand is picked up by the app.

## Decisions
- Connections are TOML files in the working directory, one subdirectory per
  connection, with a `sql/` subdirectory for that connection's SQL files.
- **Layout:** `<working_dir>/connections/<id>/connection.toml` and
  `<working_dir>/connections/<id>/sql/*.sql`. The **directory name is the connection
  id** (letters, digits, `-`, `_`, `.`; not starting with `.`). An optional `name`
  is the display name. Renaming = renaming the directory by hand (the keychain
  entry is keyed by path, so the password must be entered again).
- **TOML schema** (engine-tagged):
  ```toml
  name = "Local Postgres"   # optional, defaults to the id
  engine = "postgres"       # or "sqlite"
  host = "localhost"        # postgres: host, port (5432), database, user, ssl_mode
  port = 5432
  database = "app"
  user = "app"
  ssl_mode = "prefer"       # disable | prefer | require
  password = "keyring"      # "keyring" (default) | "none" | { env = "VAR" }

  # engine = "sqlite"
  # path = "app.db"         # absolute, ~/…, or relative to the connection dir
  ```
  Unknown keys are rejected (typos surface). A literal password is rejected with a
  hint to use the keychain or an env var.
- **Editing preserves the file:** the app updates TOML with `toml_edit`, keeping the
  user's comments and formatting.
- **Secrets:** `keyring-core` with the native stores (macOS Keychain,
  Secret Service via zbus on Linux); service `querymoon`, account = absolute
  connection directory. Tests use an in-memory store.
- **Drivers:** `tokio-postgres` (+ native-tls; `prefer`/`require` like libpq, no
  certificate verification yet) and `rusqlite` (bundled SQLite). Chosen over
  `sqlx` because Epic 04 needs real query cancellation, multi-statement scripts
  and text-mode results for arbitrary types.
- **Sessions:** one lazily opened *metadata* session per connection for the tree.
  Execution will use one session per SQL buffer (Epic 04), so `SET`, temp tables
  and transactions stay per editor buffer.
- **Tree is UI-only**; a Neovim picker is backlog.
- **Delete** removes `connection.toml` and the keychain entry; SQL files are kept
  (the directory is removed only if nothing else is left).
- **Tests:** SQLite in-process; PostgreSQL against a real server when
  `QUERYMOON_TEST_POSTGRES_URL` is set (CI runs a PostgreSQL service on Linux).
