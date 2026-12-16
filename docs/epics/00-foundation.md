# Epic 00 — Project foundation & app shell

**Status:** done

## Goal
A runnable Tauri application on macOS and Linux that reads its config, resolves the
central working directory, and shows the empty three-pane layout: connection tree (left), editor (center), result
panel (bottom). Quality tooling (format, lint, tests, 70% coverage gate) runs locally
and in CI from the first commit of code.

## Why
Gives every later epic a place to land and fixes tooling choices once. Putting the
coverage gate in place now is far cheaper than adding it to an existing codebase.

## Scope
In:
- Cargo workspace with only the Tauri app crate; React + TypeScript frontend
- Resizable three-pane layout with placeholder content
- App config read once at startup from `$XDG_CONFIG_HOME/neodb-connect/config.toml`
  (default `~/.config/...`), same paths on Linux and macOS
- Central working directory: `working_dir` from the config, default
  `$XDG_DATA_HOME/neodb-connect` (`~/.local/share/...`); `NEODB_WORKING_DIR` overrides
  it for one run (development, demos, tests). Created if missing.
- A missing config file is fine (defaults); an invalid one does not stop the app:
  defaults are used and the problem is shown in the UI and logged
- Working directory shown in the window title and a status bar
- Frontend→backend commands proven end-to-end: the frontend fetches the resolved
  workspace info, and forwards uncaught errors to the backend log. (Backend→frontend
  events get proven in Epic 01 by Neovim's redraw stream.)
- Logging in the backend (levels configurable via env var)
- Format + lint for Rust and frontend, warnings fail the check
- Test runners for Rust and frontend, coverage measured for both, **≥ 70% line
  coverage each, enforced**
- One local entry point that runs everything CI runs (format check, lint, tests,
  coverage gate)
- GitHub Actions: Linux and macOS run the checks and a build; coverage gate runs on
  Linux
- CLAUDE.md "Repository layout" and "Commands" filled in

Out:
- Neovim, database, LSP functionality (Epics 01–04)
- Live config reload / switching working directory at runtime (restart required)
- Writing the config file from the app (users edit it by hand for now)
- Persisting pane sizes → later (small, can join Epic 07 or 08)
- Release builds / packaging (Epic 09)

## Slices
Each slice ends in something runnable and is committed separately.

1. **Scaffold** — workspace, Tauri app, React/TS frontend; app starts and shows a
   window.
2. **Quality gate** — format, lint, test runners, coverage reports and thresholds,
   local check command. A first real unit test on each side.
3. **Layout** — three resizable panes with placeholders, with component tests.
4. **Config & working directory** — config file, working dir resolution, env
   override, title + status bar, frontend error forwarding, tests on both sides.
5. **CI** — GitHub Actions workflow for Linux + macOS; badge/summary of coverage.

## Progress
- [x] Slice 1 — Scaffold
- [x] Slice 2 — Quality gate (Rust 85% / frontend 100% line coverage at completion)
- [x] Slice 3 — Layout
- [x] Slice 4 — Config & working directory (Rust 93% / frontend 100%)
- [x] Slice 5 — CI (GitHub Actions, green on Linux + macOS)

## Validation (demo)
- `just dev` with no config shows `~/.local/share/neodb-connect` in title and status
  bar, and the directory exists afterwards.
- Setting `working_dir` in `~/.config/neodb-connect/config.toml` and restarting uses
  it; `NEODB_WORKING_DIR=/tmp/x just dev` overrides it.
- A broken config file still starts the app, with the problem visible in the UI.
- A thrown error in the frontend appears in the backend log.
- Panes resize by dragging.
- `<check command>` passes locally and prints Rust and frontend coverage; lowering a
  threshold above actual coverage makes it fail.
- A pushed branch shows green checks for Linux and macOS on GitHub.

## Open questions
_none — ready to implement_

## Decisions
- Frontend: **React + TypeScript** (strict), Vite, **pnpm**.
- Frontend lint/format: **Biome**.
- Shell: **Tauri v2**.
- Crates: **workspace, crates added on demand** (nvim bridge, lsp, db come with their
  epics).
- Coverage: **≥ 70% line coverage**, Rust and frontend gated separately; Rust via
  cargo-llvm-cov, frontend via Vitest coverage. Exclusions (e.g. the binary's
  `main`) are listed with a reason.
- CI: **GitHub Actions**, Linux + macOS; public repository (free macOS runners).
- Coverage reporting: **CI job summary** only.
- Task runner: **`just`** (single entry point for run/check/test/coverage).
- Rust `rust-version` tracks current stable (now 1.100): an app has no reason to support old
  compilers, and an old MSRV made the resolver hold back dependencies.
- Node 24 pinned via `.node-version` (Vite 8 needs ≥ 22.12).
- Backend logging via `tracing`, filter from `NEODB_LOG`, invalid values fall back to
  `info` with a warning.
- Rust coverage counts everything except `src/main.rs`; glue in `lib.rs` is counted
  (and currently uncovered) rather than excluded.
- Pane layout via `react-resizable-panels` (v4); colors are CSS custom properties
  (theme tokens) so Epic 07 can drive them from Neovim.
- Config/data paths follow XDG on **both** Linux and macOS (like Neovim itself);
  `XDG_CONFIG_HOME` / `XDG_DATA_HOME` respected.
- Config is read **once at startup**; changes need a restart.
- One-off override via **`NEODB_WORKING_DIR`** env var only (no CLI flag).
- Config rejects unknown keys (typos surface as a visible problem). `working_dir`
  must be absolute or `~/...`; anything else is reported and the default is used.
- Tauri keeps webview data in `$XDG_DATA_HOME/dev.neodb.connect` (from the bundle
  identifier), separate from our working directory.
- CI: Linux runs `just check` + coverage table in the job summary; macOS runs
  `just lint test`; both build. pnpm pinned via `packageManager`.
- Minimum Neovim version: **0.13** (recorded here, enforced in Epic 01).
