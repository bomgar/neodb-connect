# 0025. The webview refers to statements; a strict content security policy

- Status: Accepted
- Date: 2026-12-17

## Context

The result panel's sort and export commands took SQL text from the webview and ran
it on any connection; export also re-ran data-modifying statements (exporting the
result of `update ... returning *` applied the update again, #40) and ignored the
active sort (#41). The webview had no content security policy (`csp: null`). No
injection sink exists today, but the grid shows untrusted database content, and
nothing would contain one if it appeared (#45).

## Decision

- **The backend keeps the statements it ran.** Per run (the last run per buffer,
  at most 100 runs): connection, statement text, whether it only reads, and the
  current sort of its result. `result_sort` and `result_export` take run id and
  statement index; no command accepts SQL from the webview. A forgotten run (its
  buffer ran again) gives a clear error ("run the statement again").
- **Only read-only statements run again.** The backend decides from the
  statement's words (`split::read_only`): `SELECT` (without `INTO`), `WITH`
  without a data-modifying part, `VALUES`, `TABLE`, `SHOW`, `EXPLAIN` without
  `ANALYZE`, `PRAGMA` reads. Others are neither sorted nor exported (the panel
  disables the buttons and says why; copying the loaded rows still works). The
  run's `runStarted` event carries the flag per statement.
- **Export makes its session read-only** as well (`default_transaction_read_only`
  on PostgreSQL, `pragma query_only` on SQLite), so a statement the word check
  misses still cannot write. Functions with side effects called from a `SELECT`
  are not detected by the word check; on PostgreSQL the read-only session stops
  most of them (e.g. `nextval`).
- **Export uses the current sort**: the held statement wrapped by `sorted_sql`.
- **Strict CSP**: `default-src 'self'`, scripts, styles, images and fonts only
  from the app, `connect-src` only Tauri IPC, no objects, base URI or forms.
  Styles set from React `style` props go through the CSSOM, which `style-src`
  does not restrict, so production needs no `'unsafe-inline'`. Development
  (`devCsp`) allows inline styles and the Vite HMR socket. Tauri's nonce
  injection is turned off for `style-src` (it would cancel `'unsafe-inline'` in
  development). CSP violations are forwarded to the app log.

Rejected: sending the SQL with an HMAC or similar from the backend (more moving
parts than keeping it); exporting the loaded rows of data-modifying statements
(their result is usually complete anyway and copy covers it).

## Consequences

- Sorting or exporting a result of an earlier run of the same buffer is no longer
  possible (the panel only shows the last run anyway).
- A false "not read-only" (e.g. a column named `into` without quotes) only
  disables sort and export for that statement.
