//! Base directories, following the XDG Base Directory spec on Linux **and** macOS
//! (like Neovim does), plus `~` expansion for user-supplied paths.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

/// Name of the app's subdirectory inside the config and data base directories.
pub const APP_DIR: &str = "neodb-connect";

/// The user's home and the app's config / data directories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseDirs {
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME/neodb-connect`, default `~/.config/neodb-connect`.
    pub config: PathBuf,
    /// `$XDG_DATA_HOME/neodb-connect`, default `~/.local/share/neodb-connect`.
    pub data: PathBuf,
    /// `$XDG_STATE_HOME/neodb-connect`, default `~/.local/state/neodb-connect`.
    pub state: PathBuf,
}

/// The home directory could not be determined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoHomeDir;

impl fmt::Display for NoHomeDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("cannot determine the home directory: HOME is unset or not absolute")
    }
}

impl std::error::Error for NoHomeDir {}

impl BaseDirs {
    /// Resolves the directories from environment variables, read through `var`.
    ///
    /// Per the XDG spec, `XDG_*_HOME` values that are empty or relative are ignored.
    ///
    /// # Errors
    ///
    /// Returns [`NoHomeDir`] if `HOME` is unset, empty or relative.
    pub fn from_env(var: impl Fn(&str) -> Option<OsString>) -> Result<Self, NoHomeDir> {
        let home = absolute(var("HOME")).ok_or(NoHomeDir)?;
        let base = |name: &str, fallback: &[&str]| {
            absolute(var(name))
                .unwrap_or_else(|| fallback.iter().fold(home.clone(), |p, c| p.join(c)))
        };
        Ok(Self {
            config: base("XDG_CONFIG_HOME", &[".config"]).join(APP_DIR),
            data: base("XDG_DATA_HOME", &[".local", "share"]).join(APP_DIR),
            state: base("XDG_STATE_HOME", &[".local", "state"]).join(APP_DIR),
            home,
        })
    }

    /// Path of the app config file.
    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config.join("config.toml")
    }
}

fn absolute(value: Option<OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Expands a leading `~` or `~/` to `home`. Other forms (e.g. `~user`) are left as-is.
#[must_use]
pub fn expand_home(raw: &str, home: &Path) -> PathBuf {
    match raw.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(raw),
    }
}

/// Renders `path` for display, abbreviating the home directory as `~`.
#[must_use]
pub fn display_path(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        let map: HashMap<String, OsString> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), OsString::from(v)))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn defaults_under_home() {
        let dirs = BaseDirs::from_env(env(&[("HOME", "/home/u")])).unwrap();
        assert_eq!(dirs.home, PathBuf::from("/home/u"));
        assert_eq!(dirs.config, PathBuf::from("/home/u/.config/neodb-connect"));
        assert_eq!(
            dirs.data,
            PathBuf::from("/home/u/.local/share/neodb-connect")
        );
        assert_eq!(
            dirs.config_file(),
            PathBuf::from("/home/u/.config/neodb-connect/config.toml")
        );
        assert_eq!(
            dirs.state,
            PathBuf::from("/home/u/.local/state/neodb-connect")
        );
    }

    #[test]
    fn absolute_xdg_vars_are_respected() {
        let dirs = BaseDirs::from_env(env(&[
            ("HOME", "/home/u"),
            ("XDG_CONFIG_HOME", "/cfg"),
            ("XDG_DATA_HOME", "/data"),
            ("XDG_STATE_HOME", "/state"),
        ]))
        .unwrap();
        assert_eq!(dirs.state, PathBuf::from("/state/neodb-connect"));
        assert_eq!(dirs.config, PathBuf::from("/cfg/neodb-connect"));
        assert_eq!(dirs.data, PathBuf::from("/data/neodb-connect"));
    }

    #[test]
    fn empty_or_relative_xdg_vars_are_ignored() {
        let dirs = BaseDirs::from_env(env(&[
            ("HOME", "/home/u"),
            ("XDG_CONFIG_HOME", ""),
            ("XDG_DATA_HOME", "relative/data"),
        ]))
        .unwrap();
        assert_eq!(dirs.config, PathBuf::from("/home/u/.config/neodb-connect"));
        assert_eq!(
            dirs.data,
            PathBuf::from("/home/u/.local/share/neodb-connect")
        );
    }

    #[test]
    fn missing_or_relative_home_is_an_error() {
        assert_eq!(BaseDirs::from_env(env(&[])), Err(NoHomeDir));
        assert_eq!(BaseDirs::from_env(env(&[("HOME", "home")])), Err(NoHomeDir));
        assert!(NoHomeDir.to_string().contains("HOME"));
    }

    #[test]
    fn expands_leading_tilde() {
        let home = Path::new("/home/u");
        assert_eq!(expand_home("~", home), PathBuf::from("/home/u"));
        assert_eq!(expand_home("~/db", home), PathBuf::from("/home/u/db"));
        assert_eq!(expand_home("~//db", home), PathBuf::from("/home/u/db"));
        assert_eq!(expand_home("~other/db", home), PathBuf::from("~other/db"));
        assert_eq!(expand_home("/abs/~/x", home), PathBuf::from("/abs/~/x"));
        assert_eq!(expand_home("rel", home), PathBuf::from("rel"));
    }

    #[test]
    fn display_abbreviates_home() {
        let home = Path::new("/home/u");
        assert_eq!(display_path(Path::new("/home/u"), home), "~");
        assert_eq!(display_path(Path::new("/home/u/a/b"), home), "~/a/b");
        assert_eq!(
            display_path(Path::new("/home/user2/a"), home),
            "/home/user2/a"
        );
        assert_eq!(display_path(Path::new("/tmp/x"), home), "/tmp/x");
    }
}
