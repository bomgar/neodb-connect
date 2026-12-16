//! Spawning an embedded Neovim and attaching to it as a UI.

use nvim_rs::compat::tokio::Compat;
use nvim_rs::create::tokio as create;
use nvim_rs::error::LoopError;
use nvim_rs::{Handler, Neovim, UiAttachOptions, Value};
use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;
use tokio::process::{Child, ChildStdin, Command};
use tokio::task::JoinHandle;

/// Writer half of the RPC connection to an embedded Neovim.
pub type Writer = Compat<ChildStdin>;
/// RPC handle to an embedded Neovim.
pub type Nvim = Neovim<Writer>;

/// Ex command run via `--cmd`, i.e. before the user's config is sourced, so the
/// config can branch on `vim.g.neodb`.
pub const SET_FLAG_CMD: &str = "lua vim.g.neodb = true";

/// How to launch Neovim.
#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub nvim: PathBuf,
    /// Working directory of the Neovim process.
    pub cwd: PathBuf,
    /// Initial grid size in cells.
    pub width: u16,
    pub height: u16,
    /// Extra environment variables (e.g. to isolate tests from the user's config).
    pub env: Vec<(OsString, OsString)>,
}

/// Builds the command that starts Neovim in embedded mode.
#[must_use]
pub fn command(opts: &LaunchOptions) -> Command {
    let mut cmd = Command::new(&opts.nvim);
    cmd.arg("--embed")
        .arg("--cmd")
        .arg(SET_FLAG_CMD)
        .current_dir(&opts.cwd)
        .envs(opts.env.iter().map(|(k, v)| (k, v)))
        .kill_on_drop(true);
    cmd
}

/// UI capabilities we request from Neovim.
#[must_use]
pub fn ui_options() -> UiAttachOptions {
    let mut options = UiAttachOptions::new();
    options.set_rgb(true).set_linegrid_external(true);
    options
}

/// Starting Neovim failed.
#[derive(Debug)]
pub enum StartError {
    Spawn(std::io::Error),
    Attach(String),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(err) => write!(f, "cannot start nvim: {err}"),
            Self::Attach(err) => write!(f, "cannot attach to nvim as a UI: {err}"),
        }
    }
}

impl std::error::Error for StartError {}

/// A handler that ignores everything Neovim sends; useful until redraw handling
/// exists and in tests.
#[derive(Debug, Clone, Default)]
pub struct IgnoreNotifications;

impl Handler for IgnoreNotifications {
    type Writer = Writer;
}

/// A running, UI-attached Neovim.
pub struct Session {
    pub nvim: Nvim,
    child: Child,
    io: JoinHandle<Result<(), Box<LoopError>>>,
}

/// What we read back from Neovim after attaching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub version: String,
    pub cwd: PathBuf,
    /// Value of `vim.g.neodb` as Neovim sees it.
    pub neodb_flag: bool,
}

const INFO_LUA: &str = r#"
local v = vim.version()
return { string.format("%d.%d.%d", v.major, v.minor, v.patch), vim.fn.getcwd(), vim.g.neodb == true }
"#;

/// How long reading [`Info`] may take (a broken user config can block Neovim).
pub const INFO_TIMEOUT: Duration = Duration::from_secs(5);

/// Interprets the result of [`INFO_LUA`].
///
/// # Errors
///
/// Describes the unexpected shape of `value`.
pub fn parse_info(value: &Value) -> Result<Info, String> {
    let unexpected = || format!("unexpected info from nvim: {value}");
    let items = value.as_array().ok_or_else(unexpected)?;
    match items.as_slice() {
        [version, cwd, flag] => Ok(Info {
            version: version.as_str().ok_or_else(unexpected)?.to_owned(),
            cwd: PathBuf::from(cwd.as_str().ok_or_else(unexpected)?),
            neodb_flag: flag.as_bool().ok_or_else(unexpected)?,
        }),
        _ => Err(unexpected()),
    }
}

impl Session {
    /// Spawns Neovim and attaches as a UI. User config runs after the attach.
    ///
    /// # Errors
    ///
    /// [`StartError`] if the process cannot be spawned or refuses the attach.
    pub async fn start<H>(opts: &LaunchOptions, handler: H) -> Result<Self, StartError>
    where
        H: Handler<Writer = Writer>,
    {
        let mut cmd = command(opts);
        let (nvim, io, child) = create::new_child_cmd(&mut cmd, handler)
            .await
            .map_err(StartError::Spawn)?;
        let mut session = Self { nvim, child, io };
        let options = ui_options();
        let attach =
            session
                .nvim
                .ui_attach(i64::from(opts.width), i64::from(opts.height), &options);
        if let Err(err) = attach.await {
            session.kill().await;
            return Err(StartError::Attach(err.to_string()));
        }
        Ok(session)
    }

    /// Reads version, cwd and the `vim.g.neodb` flag from Neovim.
    ///
    /// # Errors
    ///
    /// Describes a timeout, RPC failure or unexpected answer.
    pub async fn info(&self) -> Result<Info, String> {
        let call = self.nvim.exec_lua(INFO_LUA, vec![]);
        let value = tokio::time::timeout(INFO_TIMEOUT, call)
            .await
            .map_err(|_| format!("nvim did not answer within {INFO_TIMEOUT:?}"))?
            .map_err(|err| err.to_string())?;
        parse_info(&value)
    }

    /// OS process id, if still known.
    #[must_use]
    pub fn pid(&self) -> Option<u32> {
        self.child.id()
    }

    /// Kills the process and stops the RPC loop.
    pub async fn kill(&mut self) {
        let _ = self.child.kill().await;
        self.io.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> LaunchOptions {
        LaunchOptions {
            nvim: PathBuf::from("/usr/bin/nvim"),
            cwd: PathBuf::from("/work"),
            width: 80,
            height: 24,
            env: vec![("XDG_CONFIG_HOME".into(), "/tmp/cfg".into())],
        }
    }

    #[test]
    fn command_embeds_and_sets_flag_before_config() {
        let cmd = command(&opts());
        let std = cmd.as_std();
        assert_eq!(std.get_program(), "/usr/bin/nvim");
        let args: Vec<_> = std.get_args().collect();
        assert_eq!(args, ["--embed", "--cmd", SET_FLAG_CMD]);
        assert_eq!(std.get_current_dir(), Some(std::path::Path::new("/work")));
        let envs: Vec<_> = std.get_envs().collect();
        assert_eq!(
            envs,
            [(
                std::ffi::OsStr::new("XDG_CONFIG_HOME"),
                Some(std::ffi::OsStr::new("/tmp/cfg"))
            )]
        );
    }

    #[test]
    fn ui_options_request_rgb_and_linegrid() {
        let map = ui_options().to_value_map();
        let get = |key: &str| {
            map.as_map()
                .unwrap()
                .iter()
                .find(|(k, _)| k.as_str() == Some(key))
                .map(|(_, v)| v.clone())
        };
        assert_eq!(get("rgb"), Some(Value::from(true)));
        assert_eq!(get("ext_linegrid"), Some(Value::from(true)));
    }

    #[test]
    fn parses_info() {
        let value = Value::from(vec![
            Value::from("0.13.0"),
            Value::from("/work"),
            Value::from(true),
        ]);
        assert_eq!(
            parse_info(&value),
            Ok(Info {
                version: "0.13.0".into(),
                cwd: PathBuf::from("/work"),
                neodb_flag: true,
            })
        );
    }

    #[test]
    fn rejects_malformed_info() {
        for value in [
            Value::from("nope"),
            Value::from(vec![Value::from("0.13.0")]),
            Value::from(vec![Value::from(1), Value::from("/w"), Value::from(true)]),
            Value::from(vec![Value::from("v"), Value::from(2), Value::from(true)]),
            Value::from(vec![Value::from("v"), Value::from("/w"), Value::from(1)]),
        ] {
            let err = parse_info(&value).unwrap_err();
            assert!(err.starts_with("unexpected info from nvim"), "{err}");
        }
    }

    #[test]
    fn start_errors_are_readable() {
        let spawn = StartError::Spawn(std::io::Error::other("no such file"));
        assert_eq!(spawn.to_string(), "cannot start nvim: no such file");
        let attach = StartError::Attach("refused".into());
        assert_eq!(attach.to_string(), "cannot attach to nvim as a UI: refused");
    }
}
