# Epic 05 — Diagnostics

**Status:** planned

## Goal
SQL problems show up as LSP diagnostics in Neovim: syntax errors while typing and
database errors after execution, mapped to the correct position.

## Why
Uses Neovim's native diagnostic UI (signs, virtual text, `vim.diagnostic` jumps)
instead of a custom error view.

## Scope
In:
- Local syntax diagnostics for the bound connection's dialect
- Server-side errors from execution mapped back to buffer ranges
- Diagnostic lifecycle (cleared on edit/re-run, per statement)
- Optional semantic checks against known schema (unknown table/column) — may move to 06

Out:
- Linting/style rules → backlog

## Validation
- Typo in a keyword is underlined before running.
- Postgres error with a position points to the right token after execution.
- `]d` / `[d` and the user's diagnostic config work as usual.

## Open questions
- How strict should local parsing be given dialect gaps (avoid false positives)?

## Decisions
_none yet_
