//! The app config file (`config.toml`), read once at startup.

use serde::Deserialize;
use std::io::ErrorKind;
use std::path::Path;

/// Contents of `config.toml`. Every field is optional; unknown keys are rejected so
/// typos are reported instead of silently ignored.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppConfig {
    /// Where connections and SQL files live. Absolute or `~/...`.
    pub working_dir: Option<String>,
    /// Path to the `nvim` executable. Absolute or `~/...`; searched when unset.
    pub nvim: Option<String>,
}

/// Outcome of loading the config: the config to use, and a problem to report if the
/// file existed but could not be used (the defaults are used in that case).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct LoadedConfig {
    pub config: AppConfig,
    pub problem: Option<String>,
}

/// Parses config file contents.
///
/// # Errors
///
/// Returns the parser's message if `text` is not a valid config.
pub fn parse(text: &str) -> Result<AppConfig, String> {
    toml::from_str(text).map_err(|err| err.to_string().trim_end().to_owned())
}

/// Loads the config from `path`. A missing file is not a problem; an unreadable or
/// invalid one yields the defaults plus a problem description.
#[must_use]
pub fn load(path: &Path) -> LoadedConfig {
    let fallback = |problem: String| LoadedConfig {
        config: AppConfig::default(),
        problem: Some(problem),
    };
    match std::fs::read_to_string(path) {
        Ok(text) => match parse(&text) {
            Ok(config) => LoadedConfig {
                config,
                problem: None,
            },
            Err(err) => fallback(format!(
                "config file {} is invalid, using defaults: {err}",
                path.display()
            )),
        },
        Err(err) if err.kind() == ErrorKind::NotFound => LoadedConfig::default(),
        Err(err) => fallback(format!(
            "cannot read config file {}, using defaults: {err}",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_config_is_default() {
        assert_eq!(parse(""), Ok(AppConfig::default()));
    }

    #[test]
    fn parses_working_dir() {
        let config = parse("working_dir = \"~/dbs\"\n").unwrap();
        assert_eq!(config.working_dir.as_deref(), Some("~/dbs"));
    }

    #[test]
    fn parses_nvim_path() {
        let config = parse("nvim = \"/opt/nvim/bin/nvim\"").unwrap();
        assert_eq!(config.nvim.as_deref(), Some("/opt/nvim/bin/nvim"));
    }

    #[test]
    fn rejects_unknown_keys() {
        let err = parse("working_directory = \"/x\"").unwrap_err();
        assert!(err.contains("working_directory"), "{err}");
    }

    #[test]
    fn rejects_wrong_types() {
        assert!(parse("working_dir = 3").is_err());
    }

    #[test]
    fn missing_file_is_silent_default() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load(&dir.path().join("config.toml")),
            LoadedConfig::default()
        );
    }

    #[test]
    fn loads_valid_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "working_dir = \"/srv/db\"").unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.config.working_dir.as_deref(), Some("/srv/db"));
        assert_eq!(loaded.problem, None);
    }

    #[test]
    fn invalid_file_falls_back_with_problem() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, "working_dir = [").unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.config, AppConfig::default());
        let problem = loaded.problem.unwrap();
        assert!(problem.contains("invalid"), "{problem}");
        assert!(problem.contains("config.toml"), "{problem}");
    }

    #[test]
    fn unreadable_file_falls_back_with_problem() {
        // A directory where the file should be cannot be read as a file.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::create_dir(&path).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded.config, AppConfig::default());
        assert!(loaded.problem.unwrap().contains("cannot read"));
    }
}
