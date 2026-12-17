# 0010. Run SQL as LSP commands; keymaps in config.toml

- Status: Accepted
- Date: 2026-12-16

## Context

Running SQL is an editor interaction and should go through the language server
(ADR 0004).

## Decision

- `workspace/executeCommand` **`querymoon.run`** with `{uri, mode, range}` (modes:
  statement under cursor, selection, file) and `querymoon.cancel`; also offered as
  **code actions**. Progress via `$/progress`.
- Statements are split dialect-aware (quotes, comments, PostgreSQL dollar quoting,
  SQLite trigger bodies, `BEGIN ATOMIC`).
- The plugin defines `:QuerymoonRun…` commands, `<Plug>` mappings and
  **buffer-local keymaps configured in `config.toml` `[keymaps]`** (empty string
  disables one). Defaults: `<C-CR>` statement/selection, `<C-S-CR>` file,
  `<C-F2>` cancel (`<C-c>` is Neovim's interrupt key; the GUI tells `<C-S-…>` and
  `<C-CR>` apart, unlike most terminals).
- **Results belong to a buffer:** switching buffers switches the panel to that
  buffer's last results. The panel follows the running statement, jumps to a
  failure, and shows the last result when a run completes.
- Errors are shown in the panel **and** as a diagnostic on the failed statement.

## Consequences

- Users can remap everything in their Neovim config through the `<Plug>` mappings.
