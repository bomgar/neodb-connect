# Epics

High-level, iterative plan. Each epic ends with a demo that is validated before moving
on. Scope is refined when an epic is picked up; until then files stay deliberately
light on implementation detail.

Status values: `planned` · `refining` · `in progress` · `validating` · `done`

| # | Epic | Depends on | Status |
|---|---|---|---|
| 00 | [Project foundation & app shell](00-foundation.md) | – | done |
| 01 | [Embedded Neovim editor](01-embedded-neovim.md) | 00 | done |
| 02 | [Connections & database tree](02-connections-tree.md) | 00 | done |
| 03 | [Language server foundation](03-lsp-foundation.md) | 01, 02 | done |
| 04 | [Query execution & result tables](04-execution-results.md) | 03 | done |
| 05 | [Diagnostics](05-diagnostics.md) | 04 | done |
| 06 | [Schema-aware SQL intelligence](06-sql-intelligence.md) | 03, 02 | done |
| 07 | [Theming](07-theming.md) | 01 | done (revisit) |
| 08 | [Result grid power features](08-result-grid.md) | 04 | done |
| 09 | [Packaging & distribution](09-packaging.md) | 01–04 | validating |
| 10 | [Result toolbar, export & copy formats](10-result-toolbar-export.md) | 04 | in progress |
| 11 | [Default schema](11-default-schema.md) | 02, 05, 06 | planned |
| 12 | [Query history](12-query-history.md) | 04 | planned |
| — | [Backlog / later](backlog.md) | – | – |

Milestones:

- **M1 – "It's an editor"**: 00 + 01. Neovim with the user's config runs inside the app.
- **M2 – "It's a DB client"**: + 02, 03, 04. Connect, write SQL, execute via LSP, see a table.
- **M3 – "It's pleasant"**: + 05, 06, 07, 08. Diagnostics, completion, matching theme, usable grid.
- **M4 – "Others can install it"**: + 09.

02 can run in parallel with 01. 07 can start any time after 01.

## Epic file template

Goal · Why · Scope (in / out) · Validation (demo) · Open questions · Decisions · Status
