# neodb-connect

A database client in the spirit of DBeaver / DataGrip whose editor is a real,
embedded **Neovim** with your own configuration. SQL features (execution,
diagnostics, completion) will be provided through a built-in language server.

> **Status:** early development. The embedded editor works; database connections,
> query execution and results are next. See [`docs/epics/`](docs/epics/README.md).

## Requirements

- **Neovim 0.13 or newer**, installed on the system (not bundled)
- Linux (WebKitGTK 4.1) or macOS

## Running from source

Needs rustup, Node ≥ 22.12, pnpm and [`just`](https://github.com/casey/just);
see [`CLAUDE.md`](CLAUDE.md#commands) for details.

```sh
just install   # frontend dependencies
just dev       # run the app
```

## Configuration

`~/.config/neodb-connect/config.toml` (respects `XDG_CONFIG_HOME`, also on macOS).
Every key is optional:

```toml
# Where connections and their SQL files live.
# Default: ~/.local/share/neodb-connect
working_dir = "~/databases"

# Neovim executable. Default: searched on PATH and in common install locations
# (Homebrew, MacPorts, Nix, ~/.local/bin, …).
nvim = "/opt/homebrew/bin/nvim"
```

The config is read at startup. A broken file does not stop the app: the defaults
are used and the problem is shown at the top of the window.

Environment variables:

| Variable | Effect |
|---|---|
| `NEODB_WORKING_DIR` | Use another working directory for this run |
| `NEODB_LOG` | Log filter, e.g. `debug` (default `info`) |

## Neovim integration

Your normal Neovim config is loaded. Before it runs, the app sets
`vim.g.neodb = true`, so you can configure things for neodb-connect only:

```lua
if vim.g.neodb then
  vim.o.guifont = "JetBrains Mono:h12"   -- font and size in points
  vim.o.linespace = 2                    -- extra pixels between lines
end
```

- **Fonts:** taken from `guifont` (comma-separated fallbacks work). Nerd Font icons
  are found automatically among your installed fonts, even if `guifont` names a
  font without them.
- **Files and windows** are Neovim's: buffers, splits, tabs and your plugins work as
  usual.
- **Mouse and IME:** clicks, drags and scrolling are forwarded when `mouse` is
  enabled (Neovim's default); dead keys and input methods are supported.
- **Quitting Neovim** (`:qa`) or a crash keeps the app open and offers a restart.

## License

[Apache-2.0](LICENSE)
