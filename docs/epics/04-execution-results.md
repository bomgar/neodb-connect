# Epic 04 — Query execution & result tables

**Status:** planned

## Goal
Execute SQL from the editor through the LSP (command / code action) and show results
as real, virtualized tables in the result panel.

## Why
This is the core loop of a DB client; it completes milestone M2.

## Scope
In:
- Execute statement under cursor, selection, or whole buffer, as LSP actions
- Statement splitting appropriate for the dialect
- Results delivered to the result panel (not into the buffer); **results belong to
  a buffer** — switching buffers in Neovim switches the panel to that buffer's last
  results
- Virtualized table that handles large result sets; streaming/paging of rows
- Non-query results (rows affected, timing, notices)
- Multiple result sets → tabs
- Cancellation of running queries; progress indication in Neovim and UI
- Basic type-aware cell rendering (NULL, numbers, dates, JSON, binary)

Out:
- Sorting/filtering/export/editing in the grid (08)
- Transaction management UI → backlog

## Validation
- `SELECT` on a large table appears instantly with the first rows and scrolls smoothly.
- Running a long query and cancelling it works from Neovim keymap and UI.
- Default keymaps exist and the user can remap them in their config.

## Open questions
- Default keymaps and how they are exposed (commands, `<Plug>` mappings, code actions)?
- Row fetch limits / paging defaults?
- Where do execution errors go before Epic 05 exists (message vs. result panel)?

## Decisions
_none yet_
