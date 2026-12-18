# 0029. Browsing other databases of a PostgreSQL server: a switch for the session

- Status: Accepted
- Date: 2026-12-18

## Context

A PostgreSQL connection names one database (`database` in `connection.toml`, ADR
0006). A server usually holds several, and looking at another one meant creating
another connection with the same host, user and password (#11). PostgreSQL cannot
query across databases on one connection, so another database needs another
connection to the server.

## Decision

- **Tree:** for PostgreSQL connections the databases are a level between the
  connection and the schemas: `pg_database` rows with `datallowconn`, without
  templates, sorted by name. SQLite keeps connection → schemas. The **active**
  database (the one the session is connected to) is marked and is the only one
  that expands, to its schemas as before.
- **Switching** to another database: double-click, Enter, or "Switch to database"
  in the context menu; a single click only selects. The connection's session
  closes like on disconnect (a running query is cancelled, an open result is
  closed, the catalog and completion reload, the transaction state is forgotten)
  and the next use connects to the new database. An open transaction is settled
  first: the frontend's `TransactionGuard` (ADR 0027) asks commit / rollback /
  cancel. Every buffer of the connection follows, since they share one session
  (ADR 0009); exports use the switched database too.
- **One connection, one database at a time** (rejected: a session per database
  with all of them browsable at once): SQL files are bound to a connection, not to
  a database, so runs, checks and completion need one database per connection; a
  second set of sessions per connection would multiply connections to the server.
- **For this run of the app only.** `connection.toml` is not changed (rejected:
  writing the database back — it is shared and maybe under version control, and
  browsing should not edit it). The switch is held in memory
  (`Connections::switched`, with the config it was made from) and dropped when:
  - the app restarts;
  - the connection is saved from the dialog or deleted;
  - its `connection.toml` changes on disk while the session is open
    (`reconcile`), or its host, port, user or database change at all;
  - the configured database is switched to again.
- **A plain disconnect keeps the switch.** Disconnecting is about the connection
  to the server (free it, start a fresh session), not about where the user is
  looking; reconnecting from the tree should come back to the database they were
  browsing. This matches the typed password, which also survives a disconnect
  (ADR 0028). The connection header always shows which database is in use, so a
  kept switch is never hidden.
- **Passwords:** a typed password is kept per user, host and port (ADR 0028), so
  a switch on the same server does not ask again; a keychain password belongs to
  the connection, not the database. The new session is opened like any other
  (`Connections::open_session`), so a rejected password is asked for again.
  Test connection (in the dialog) tests `connection.toml`'s database and is not
  affected.
- **Connection header:** `SessionState.database` (ADR 0027) carries the active
  database (`null` for SQLite) and is published whenever a session closes, so
  the header follows switches and changed configs. Reveal in tree
  (`RevealTarget.database`) opens the active database's node.

## Consequences

- A switch reconnects: the default schema (ADR 0020) applies to the new database
  as well (PostgreSQL ignores a `search_path` entry that does not exist there).
- Databases are listed from the connected database, so the list needs a session;
  a connection that cannot connect shows its error as before.
- Running SQL in two databases of one server side by side still needs two
  connections.

2026-12-18: MySQL connections need no switch: their databases are the schema
level of the tree (ADR 0030).
