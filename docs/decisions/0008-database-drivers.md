# 0008. tokio-postgres and rusqlite instead of sqlx

- Status: Accepted
- Date: 2026-12-16

## Context

The client needs real query cancellation, multi-statement scripts, results for
arbitrary types, and paging of huge results.

## Decision

- PostgreSQL via **`tokio-postgres`** (+ native-tls; `prefer`/`require` like libpq,
  no certificate verification yet). SQLite via **`rusqlite`** (bundled SQLite).
- Not `sqlx`: its typed, pooled model gets in the way of cancellation, scripts and
  text-mode results.
- Drivers sit behind one `Session` abstraction in `querymoon-db` so more engines can
  be added.

## Consequences

- Each engine needs its own execution, check and catalog code.

2026-12-18: MySQL and MariaDB via **`mysql_async`** (native-tls, pure-Rust
compression), ADR 0030.
