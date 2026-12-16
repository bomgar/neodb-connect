# Epic 00 — Project foundation & app shell

**Status:** in progress

## Goal
A runnable Tauri application on macOS and Linux, opened on a working directory,
showing the empty three-pane layout: connection tree (left), editor (center), result
panel (bottom). Quality tooling (format, lint, tests, 70% coverage gate) runs locally
and in CI from the first commit of code.

## Why
Gives every later epic a place to land and fixes tooling choices once. Putting the
coverage gate in place now is far cheaper than adding it to an existing codebase.

## Scope
In:
- Cargo workspace with only the Tauri app crate; React + TypeScript frontend
- Resizable three-pane layout with placeholder content
- Working directory: given as a CLI argument, otherwise chosen with a folder picker
  on startup; held as backend state and shown in the window title
- One meaningful backend↔frontend round trip: the frontend asks the backend about
  the working directory (command), and the backend notifies the frontend of changes
  (event). This proves both channels and gives the pattern later epics copy.
- Logging in the backend (levels configurable via env var); frontend errors forwarded
  to the backend log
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
- Recent working directories, switching directory at runtime → backlog
- Persisting pane sizes → later (small, can join Epic 07 or 08)
- Release builds / packaging (Epic 09)

## Slices
Each slice ends in something runnable and is committed separately.

1. **Scaffold** — workspace, Tauri app, React/TS frontend; app starts and shows a
   window.
2. **Quality gate** — format, lint, test runners, coverage reports and thresholds,
   local check command. A first real unit test on each side.
3. **Layout** — three resizable panes with placeholders, with component tests.
4. **Working directory** — CLI arg / picker, backend state, window title, the
   command + event round trip, with tests on both sides.
5. **CI** — GitHub Actions workflow for Linux + macOS; badge/summary of coverage.

## Progress
- [x] Slice 1 — Scaffold
- [x] Slice 2 — Quality gate (Rust 85% / frontend 100% line coverage at completion)
- [x] Slice 3 — Layout
- [ ] Slice 4 — Working directory
- [ ] Slice 5 — CI

## Validation (demo)
- `<run command> path/to/dir` opens the app with the directory name in the title;
  without an argument a folder picker appears first.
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
- Rust `rust-version` tracks current stable (1.97): an app has no reason to support old
  compilers, and an old MSRV made the resolver hold back dependencies.
- Node 24 pinned via `.node-version` (Vite 8 needs ≥ 22.12).
- Backend logging via `tracing`, filter from `NEODB_LOG`, invalid values fall back to
  `info` with a warning.
- Rust coverage counts everything except `src/main.rs`; glue in `lib.rs` is counted
  (and currently uncovered) rather than excluded.
- Pane layout via `react-resizable-panels` (v4); colors are CSS custom properties
  (theme tokens) so Epic 07 can drive them from Neovim.
- Minimum Neovim version: **0.13** (recorded here, enforced in Epic 01).
