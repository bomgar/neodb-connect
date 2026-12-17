# 0026. Welcome page and unbound buffers

- Status: Accepted
- Date: 2026-12-17

## Context

The editor started on Neovim's empty, unnamed buffer (start screens of plugins are
replaced by it). It looks like the place to type SQL, but it belongs to no
connection: the language server does not attach (no SQL file), the run keymaps are
only set in SQL buffers, and pressing them did nothing at all. `:QuerymoonRun`
there only said the buffer was "not attached to the language server", which does
not tell a new user what to do (#67).

## Decision

- **Welcome page.** When the plugin attaches and the current buffer is blank
  (Neovim's untouched first buffer, or the one that replaced a start screen), it
  shows a welcome page in its place: a scratch buffer with `buftype=nofile`,
  `bufhidden=wipe`, `noswapfile`, `nomodifiable`, unlisted, filetype
  `querymoon_welcome`. The blank buffer is wiped so no empty listed buffer lingers.
  - Never written, never blocks closing (save-on-close, 0024, only writes
    `""`/`acwrite` buffers), wiped as soon as another buffer takes its window
    (a file opened from the tree replaces it in the same window).
  - Short text: SQL runs in files under `connections/<id>/sql/`; open or create one
    from the connection tree; the run/cancel keys as configured in `config.toml`
    (disabled ones left out) and the commands; the working directory; the README;
    how to turn the page off.
  - The run keymaps are set on the page too, so pressing them explains why nothing
    runs.
- **Opt-out:** `vim.g.querymoon_welcome = false` in the user's config keeps the
  previous empty buffer. A start buffer the user's config already filled (or
  anything other than a blank buffer, e.g. a restored session) is never replaced.
- **Running where nothing can run** gives an actionable message (why, and: open or
  create a SQL file from the tree):
  - The plugin decides only for buffers that cannot be bound at all: no file name,
    or not a `sql` buffer (the language server is not attached to those).
  - Whether a SQL *file* belongs to a connection stays decided by the language
    server alone (binding from the path, 0006); it answers a run or cancel in an
    unbound file with the same kind of message (`window/showMessage`). One source
    of truth for binding, no path rules duplicated in Lua.
  - A SQL file whose client is missing gets a hint to `:checkhealth querymoon`.

Rejected: keeping a blank editable buffer and binding it to a "current"
connection (contradicts connections-as-files, 0006: a SQL file's connection is
where it lives); global run keymaps in every buffer (would override the user's own
mappings outside SQL files).

## Consequences

- A first start explains itself; typing into the start buffer is no longer
  possible unless the user opts out.
- The page's text lives in the plugin (`querymoon/init.lua`); its wording about
  the tree ("New SQL file…") must follow the UI.
