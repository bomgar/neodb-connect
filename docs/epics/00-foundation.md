# Epic 00 — Project foundation & app shell

**Status:** planned

## Goal
A runnable Tauri application on macOS and Linux showing the empty three-pane layout:
connection tree (left), editor (center), result panel (bottom).

## Why
Gives every later epic a place to land and fixes tooling choices once.

## Scope
In:
- Repository layout (Rust workspace + React frontend), build/run/test commands
- Resizable pane layout with placeholders
- Basic backend↔frontend messaging (commands and events) proven end-to-end
- Formatting, linting, CI for both platforms
- Test setup for Rust and frontend, **coverage measurement with a 70% minimum
  enforced in CI** (Rust and frontend each measured and gated)
- Logging/tracing setup usable during development
- App is started with a working directory (CLI argument / folder picker); it is the
  root for connections and SQL files (see CLAUDE.md "Working directory layout")

Out:
- Any real editor, DB or LSP functionality

## Validation
- `run` command starts the app on Linux (and macOS if available); panes resize.
- A placeholder round trip (frontend → Rust → frontend) works.
- CI is green on both OSes, including the coverage gate (a change dropping below
  70% fails CI); a local command produces a coverage report.
- CLAUDE.md "Repository layout" and "Commands" are filled in.

## Open questions
- Monorepo layout: which Rust crates (app, nvim bridge, lsp, db) from day one vs later?
- Minimum supported Neovim version (needs to support the UI and LSP APIs we use)?
- Coverage tooling (e.g. cargo-llvm-cov for Rust, Vitest coverage for the frontend)?
- How to keep coverage meaningful for hard-to-test areas (webview rendering, UI glue):
  thin glue layers, logic pushed into testable units, explicit exclusions kept minimal.

## Decisions
- Frontend framework: **React**.
- Coverage minimum: **70%** (line coverage), enforced in CI.
