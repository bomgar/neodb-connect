# neodb-connect

A desktop database client (in the spirit of DBeaver / DataGrip) whose editor is an
**embedded Neovim**, and whose SQL intelligence is delivered through an **in-process
language server**. Runs on macOS and Linux.

## Product principles

- **Neovim is the editor, not a widget imitation.** We embed a real `nvim --embed`
  process and render its UI ourselves. The user's own config is loaded.
- **Everything SQL-related flows through LSP.** Executing a query is an LSP command /
  code action. Errors (syntax and database) are LSP diagnostics. Completion, hover,
  etc. are LSP features. The UI does not bypass the LSP for editor interactions.
- **Real UI where the editor is weak.** The connection tree and result tables are
  native app UI (virtualized tables, not text buffers).
- **One look.** The app theme is derived from the active Neovim colorscheme by default;
  users can override tokens in a theme file.
- **Iterative.** Work proceeds epic by epic; each epic ends in a demonstrable,
  user-validated result. See `docs/epics/`.

## Decided architecture (high level)

| Area | Decision |
|---|---|
| Shell / UI | Tauri (Rust backend + React frontend in system webview) |
| Core language | Rust |
| Editor | System-installed `nvim --embed` (not bundled, minimum 0.13), msgpack-RPC UI protocol (`ext_linegrid`), grid drawn by our frontend |
| Neovim config | User's normal config; app sets `vim.g.neodb = true` (analogous to `vim.g.vscode`) before user config runs, and injects a small app-side Lua plugin that attaches the LSP |
| Project data | Connections as TOML in the working directory, one subdirectory per connection, each with a `sql/` folder of SQL files bound to it |
| Testing | Measured coverage, **≥ 70%** for Rust and frontend, enforced in CI |
| Language server | App-only, runs inside the app process; Neovim's built-in LSP client connects to it over a local channel |
| Databases (first) | PostgreSQL, SQLite. Others later behind a driver abstraction |
| Theming | Theme tokens derived from Neovim highlight groups, overridable by a user theme file |
| Targets | macOS, Linux (Windows not a goal) |

Process / data flow sketch:

```
 ┌──────────── Tauri app (Rust) ──────────────┐        ┌─ Webview (frontend) ─┐
 │  nvim UI bridge  ◄── msgpack-RPC ──► nvim  │◄──────►│ editor grid (canvas) │
 │  SQL language server ◄── LSP ──────► nvim  │ events │ connection tree      │
 │  DB driver layer (pg, sqlite, ...)         │◄──────►│ result tables        │
 │  connection/config store, theme service    │        │ theme (CSS vars)     │
 └────────────────────────────────────────────┘        └──────────────────────┘
```

The LSP, the DB layer and the UI bridge share state in-process (e.g. "which connection
is this buffer bound to", "deliver this result set to the result panel").

## Working directory layout

The app is opened on a working directory (like opening a project folder). It holds
all connections and their SQL files, so it can be put under version control:

```
<working-dir>/
└── connections/
    ├── local-postgres/
    │   ├── connection.toml     # engine, host, db, user, options; never secrets
    │   └── sql/
    │       ├── reports.sql     # SQL files bound to local-postgres
    │       └── scratch.sql
    └── app-sqlite/
        ├── connection.toml
        └── sql/
```

- A SQL file's connection is determined by where it lives: `<connection>/sql/`.
- Passwords and other secrets are never written to TOML (OS keychain or env var
  references).
- Exact names (`connections/`, `connection.toml`, `sql/`) and the TOML schema are
  settled in Epic 02.

## Repository layout

To be established in Epic 00. Keep this section updated once it exists.

## Working agreements

- Plan lives in `docs/epics/`. `docs/epics/README.md` is the index with status.
  Update the epic's status and "Validation" notes when work on it lands.
- Do not start an epic's implementation without agreeing its scope first; epics
  are intentionally high-level until we pick them up.
- Prefer small vertical slices that can be run and looked at over broad scaffolding.
- Implementation decisions taken during an epic are recorded in that epic's file
  under "Decisions" (short, with the reason).
- Keep Rust and frontend code formatted and lint-clean (tooling defined in Epic 00).
- **Tests are part of every change.** Coverage minimum is 70% (line coverage, Rust and
  frontend measured separately) and CI fails below it. Keep logic out of thin glue
  layers (Tauri commands, React components, nvim/webview I/O) so it stays testable;
  exclusions from coverage need a reason and stay minimal.
- DB integration tests run against real engines (SQLite in-process, PostgreSQL in a
  container/service in CI).
- Commands for build / test / run go here once Epic 00 defines them.

## Commands

_TBD in Epic 00._
