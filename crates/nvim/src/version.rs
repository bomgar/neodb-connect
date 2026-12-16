//! Neovim version parsing and the minimum version check.

use std::fmt;
use std::path::Path;
use std::time::Duration;

/// A Neovim release version (pre-release / build suffixes are ignored).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

/// Oldest supported Neovim.
pub const MINIMUM: Version = Version {
    major: 0,
    minor: 13,
    patch: 0,
};

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Parses the first line of `nvim --version`, e.g. `NVIM v0.13.0` or
/// `NVIM v0.14.0-dev-123+gabcdef`.
#[must_use]
pub fn parse_version_output(output: &str) -> Option<Version> {
    let first = output.lines().next()?.trim();
    let rest = first.strip_prefix("NVIM v")?;
    let core = rest
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .next()?;
    let mut parts = core.split('.').map(str::parse::<u32>);
    let version = Version {
        major: parts.next()?.ok()?,
        minor: parts.next()?.ok()?,
        patch: parts.next()?.ok()?,
    };
    Some(version)
}

/// Why a Neovim binary cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeError {
    /// Running `nvim --version` failed.
    Run(String),
    /// The output was not recognised.
    Unrecognised(String),
    /// The version is older than [`MINIMUM`].
    TooOld(Version),
}

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Run(err) => write!(f, "cannot run nvim --version: {err}"),
            Self::Unrecognised(line) => {
                write!(f, "unrecognised output from nvim --version: {line:?}")
            }
            Self::TooOld(v) => write!(f, "Neovim {v} is too old; {MINIMUM} or newer is required"),
        }
    }
}

impl std::error::Error for ProbeError {}

/// Checks parsed `nvim --version` output against [`MINIMUM`].
///
/// # Errors
///
/// [`ProbeError::Unrecognised`] or [`ProbeError::TooOld`].
pub fn check_output(output: &str) -> Result<Version, ProbeError> {
    let version = parse_version_output(output).ok_or_else(|| {
        ProbeError::Unrecognised(output.lines().next().unwrap_or_default().to_owned())
    })?;
    if version < MINIMUM {
        return Err(ProbeError::TooOld(version));
    }
    Ok(version)
}

/// How long `nvim --version` may take before we give up.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Runs `<nvim> --version` and checks the result.
///
/// # Errors
///
/// See [`ProbeError`].
pub async fn probe(nvim: &Path) -> Result<Version, ProbeError> {
    let run = tokio::process::Command::new(nvim)
        .arg("--version")
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(PROBE_TIMEOUT, run)
        .await
        .map_err(|_| ProbeError::Run(format!("timed out after {PROBE_TIMEOUT:?}")))?
        .map_err(|err| ProbeError::Run(err.to_string()))?;
    if !output.status.success() {
        return Err(ProbeError::Run(format!("exited with {}", output.status)));
    }
    check_output(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(major: u32, minor: u32, patch: u32) -> Version {
        Version {
            major,
            minor,
            patch,
        }
    }

    #[test]
    fn parses_release_and_dev_versions() {
        let release = "NVIM v0.13.0\nBuild type: Release\nLuaJIT 2.1";
        assert_eq!(parse_version_output(release), Some(v(0, 13, 0)));
        assert_eq!(
            parse_version_output("NVIM v0.14.0-dev-123+gabcdef"),
            Some(v(0, 14, 0))
        );
        assert_eq!(parse_version_output("  NVIM v1.2.3  "), Some(v(1, 2, 3)));
    }

    #[test]
    fn rejects_other_output() {
        assert_eq!(parse_version_output(""), None);
        assert_eq!(parse_version_output("VIM - Vi IMproved 9.1"), None);
        assert_eq!(parse_version_output("NVIM v0.13"), None);
        assert_eq!(parse_version_output("NVIM vX.Y.Z"), None);
    }

    #[test]
    fn versions_order_numerically() {
        assert!(v(0, 9, 5) < v(0, 13, 0));
        assert!(v(0, 13, 1) > MINIMUM);
        assert!(v(1, 0, 0) > v(0, 99, 99));
        assert_eq!(MINIMUM.to_string(), "0.13.0");
    }

    #[test]
    fn check_enforces_minimum() {
        assert_eq!(check_output("NVIM v0.13.0"), Ok(v(0, 13, 0)));
        assert_eq!(check_output("NVIM v0.14.2"), Ok(v(0, 14, 2)));
        let err = check_output("NVIM v0.10.4").unwrap_err();
        assert_eq!(err, ProbeError::TooOld(v(0, 10, 4)));
        assert!(err.to_string().contains("0.13.0 or newer"), "{err}");
        let err = check_output("hello\nworld").unwrap_err();
        assert_eq!(err, ProbeError::Unrecognised("hello".into()));
        assert!(err.to_string().contains("hello"));
    }

    #[tokio::test]
    async fn probe_reports_missing_binary() {
        let err = probe(Path::new("/nonexistent/nvim")).await.unwrap_err();
        assert!(matches!(err, ProbeError::Run(_)), "{err:?}");
        assert!(err.to_string().starts_with("cannot run nvim --version"));
    }

    #[tokio::test]
    async fn probe_reports_failing_binary() {
        let err = probe(Path::new("false")).await.unwrap_err();
        assert!(err.to_string().contains("exited with"), "{err}");
    }
}
