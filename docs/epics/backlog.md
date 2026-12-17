# Backlog / later

Unordered ideas, to be promoted into epics when relevant.

- Additional databases: MySQL/MariaDB, MSSQL, Oracle, DuckDB, ClickHouse
- SSH tunnels, advanced SSL options (`verify-full`, client certs), cloud auth (IAM tokens)
- Browse other databases of a PostgreSQL server from one connection
- Rename a connection (directory) from the UI
- Connection tree as a Neovim picker
- Assign / move SQL files that live outside a connection directory
- Temporary per-buffer connection override
- Transaction management UI (auto-commit toggle, commit/rollback, pending indicator)
- Inline data editing in the result grid with generated DML preview
- Externalized Neovim UI: native popupmenu, cmdline, messages
- Native tabs for Neovim tabpages (`ext_tabline`), still owned by Neovim
- Neovim windows as separate app panes (`ext_multigrid`)
- Table/DDL viewers, ER diagrams
- Explain plan visualization
- Query history & saved snippets browser
- Schema diff / migrations helpers
- AI-assisted SQL
- Windows support
- SQL formatting (LSP `textDocument/formatting`): dialect-aware, configurable style (deferred from epic 06)
- Theming polish (from epic 07): revisit the overall look, e.g. stronger borders when a colorscheme's `WinSeparator` is very subtle
- Further packages: AppImage, rpm, Flatpak (deferred from epic 09)
- Per-file default schema override (from epic 11)
- npm distribution (`npx neodb-connect`): per-platform packages with the prebuilt binary (linux-x64, darwin-arm64, darwin-x64) as optional dependencies of a main package whose bin starts it; published by the release workflow (needs an npm account/`NPM_TOKEN`). Caveats: Linux still needs WebKitGTK/GTK (explain missing libraries at start), Neovim required, no .app bundle on macOS
