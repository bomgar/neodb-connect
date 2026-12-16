# Epic 01 — Embedded Neovim editor

**Status:** validating

## Goal
The center pane is a fully usable Neovim: the app spawns `nvim --embed`, attaches as
a UI and renders the grid itself. The user's config loads, and it can detect that it
runs inside this app.

## Why
The editor is the heart of the product, and the riskiest piece technically (rendering
speed and input fidelity in a webview).

## Scope
In:
- Locate the system `nvim` (config `nvim` path → `PATH` → well-known locations, since
  GUI apps on macOS get a minimal `PATH`); check minimum version **0.13**; clear
  error in the editor pane if missing / too old
- Spawn with the working directory as cwd and `vim.g.neodb = true` set *before* the
  user config runs (like `vim.g.vscode`); attach as a UI with `ext_linegrid`
- Grid model in Rust (cells, highlight table, cursor, mode, scroll); frontend
  receives changed rows and draws them on a **canvas 2D**
- Backend→frontend push: Neovim lifecycle status (starting / ready / failed /
  exited) and the redraw stream — first real backend→frontend channel, establishes
  the pattern for later epics
- Keyboard input incl. modifiers and IME basics (hidden textarea), mouse (click,
  drag, scroll)
- Resize: pane size → grid size
- Font from `vim.o.guifont` (set by the user, e.g. under `if vim.g.neodb`), built-in
  monospace fallback
- Neovim exit / crash: editor pane shows the reason and a Restart button; the app
  stays open

Out:
- Externalized UI elements (native popupmenu, cmdline, messages, tabline) → backlog
- Multigrid / Neovim-managed splits as separate app panes → backlog
- App-owned Lua runtime path / injected plugin → Epic 03 (first needed there)
- LSP wiring (Epic 03)
- Theme derivation for the rest of the app (Epic 07) — the grid uses Neovim's colors
- Ligatures, emoji/wide-char perfection: basic support only; polish later

## Slices
1. **Process skeleton** — find and version-check nvim, spawn with flag + cwd,
   attach, report status to the editor pane (version, cwd, `g:neodb` read back from
   Neovim). Missing/old nvim shows an error. CI installs Neovim 0.13 and runs a
   headless integration test.
2. **Text on screen** — grid model for `grid_resize` / `grid_line` / `grid_clear` /
   `grid_scroll` / `flush`, changed rows streamed to the frontend, canvas draws plain
   text; keyboard input sent to Neovim. You can type and see text.
3. **Highlights, cursor, modes** — `hl_attr_define`, default colors, cursor shape per
   mode, `mode_info_set` / `mode_change`, busy state.
4. **Mouse, resize, fonts** — mouse events, pane resize → `nvim_ui_try_resize`,
   `guifont` via `option_set`, IME composition.
5. **Exit & polish** — exit/crash detection with restart, responsiveness check on
   Linux (WebKitGTK) and macOS, documentation.

## Progress
- [x] Slice 1 — Process skeleton
- [x] Slice 2 — Text on screen
- [x] Slice 3 — Highlights, cursor, modes (no cursor blinking yet)
- [x] Slice 4 — Mouse, resize, fonts
- [x] Slice 5 — Exit & polish (manual checks below pending)

## Validation
Done (automated, real Neovim): typing, resize, mouse, `:qa` → clean exit → restart,
`kill -9` → crash report, flag seen by user config. Done (by hand, Linux): typing,
icons, colors, font. Pending by hand: restart UI after `:qa` / crash, mouse and
dead keys, responsiveness — and all of it on macOS (only CI runs there so far).

- Open the app, edit a file with the user's normal config, plugins and keymaps work.
- `:echo g:neodb` shows the flag; a config snippet `if vim.g.neodb then ... end` works.
- Typing and scrolling feel responsive on Linux (WebKitGTK) and macOS.
- `:qa` or killing nvim externally shows the exit reason and a working Restart.

## Open questions
- Glyph fallback / wide characters: how far in this epic vs. later polish?

## Decisions
- Flag: `vim.g.neodb = true` (plain boolean is enough).
- Neovim is a system dependency; the app does not bundle it.
- SQL files live per connection in the working directory (see Epic 02 / 03); plain
  Neovim file handling otherwise.
- RPC via **nvim-rs** (maintained, used by Neovide) rather than a hand-written
  msgpack-rpc layer.
- **Grid model lives in Rust** (testable, covered); the frontend only draws rows it is
  sent.
- Rendering: **canvas 2D**; input through a hidden textarea.
- Font: **`vim.o.guifont`**, like Neovide.
- Exit/crash: **restart prompt** in the editor pane.
- Slicing: **walking skeleton first**.
- **Neovim owns files, buffers, windows and tabpages** (one embedded instance, drawn
  in the single grid). The app adds no file tabs of its own; users keep their own
  workflow (`:b`, splits, Telescope, bufferline, …). Native tabs via `ext_tabline`
  and per-window panes via `ext_multigrid` are optional polish (backlog).
- New crate `crates/nvim` (`neodb-nvim`): discovery, version probe, session. The app
  crate's `editor` module turns it into an `EditorStatus` for the UI.
- `config.toml` key `nvim` (absolute or `~/...`) is used strictly — a wrong path is
  an error, not a silent fallback to another binary.
- Status delivery pattern: backend keeps the latest value (command `editor_status`)
  and pushes changes (event `editor-status`); the frontend subscribes first, then
  fetches, and ignores a fetch result older than an event.
- Redraw flow: `redraw` notification → `redraw::parse_redraw` → `grid::Grid` →
  `Frame` (full content of changed rows as highlight runs, plus cursor) → Tauri
  `Channel` → frontend `GridBuffer` → canvas. Attaching sends a snapshot first;
  snapshot and sink installation happen under one lock, so frames may repeat
  (harmless, rows carry full content) but are never lost.
- Highlights: frames carry changed `hl_attr_define`s and changed default colors
  (snapshots carry all); the cursor arrives already resolved for the current mode
  (shape, percentage, attr id, hidden while busy). Any style change redraws the
  whole grid. Decorations use a highlight's explicit `special` color, otherwise the
  text color — like Neovim's TUI (the default special color is red).
- Sizing: the frontend observes the pane, computes whole cells and calls
  `nvim_ui_try_resize` when the cell count changes (also after font changes).
- Font: `guifont` families (`_` / `\ ` = space) and `:h<size>` in points (× 4/3 →
  CSS px, like terminals); other `guifont` flags are ignored. `linespace` adds
  pixels per row.
- Icon fonts: the webview does not fall back to system fonts for Private Use Area
  code points (Nerd Font icons), unlike terminals/Neovide. The backend scans the
  installed fonts once (`fontdb` + `ttf-parser`, ~70 ms, in the background) for
  families with Font Awesome / devicons / Material glyphs, preferring width-locked
  "Nerd Font Mono" variants, and the frontend appends them after the text font(s).
- Mouse via pointer events (captured during drags) → `nvim_input_mouse` with cell
  coordinates; wheel deltas are accumulated so trackpad pixels become whole steps.
- IME / dead keys: keydown handles plain keys; composed text comes from
  `compositionend` or the textarea's `input` event (guarded against engines that
  repeat the text after composition). The hidden textarea follows the cursor so
  IME candidates appear in place.
- Lifecycle: `Editor::start` (startup and restart) bumps a generation; a watcher
  task owns the Neovim process and reports how it ended. Exits of replaced
  sessions are ignored; otherwise the status becomes `exited` (clean `:qa` vs.
  crash) and the pane offers a restart. Dropping a session kills Neovim.
- Key translation in the frontend (`editor/keys.ts`): AltGr counts as plain text
  (German layouts), macOS Option types characters for printable keys.
- Tests start a real headless Neovim with isolated `XDG_*` dirs; CI installs the
  Neovim 0.13.0 release on Linux and macOS.
