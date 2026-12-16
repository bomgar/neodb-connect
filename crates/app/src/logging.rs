//! Backend logging setup.
//!
//! The log filter is read from the `NEODB_LOG` environment variable using the
//! `tracing_subscriber` directive syntax (e.g. `debug` or `info,neodb_connect_lib=trace`).
//! An unset or invalid value falls back to [`DEFAULT_FILTER`]; an invalid value is
//! reported once logging is up instead of being silently ignored.

use tracing_subscriber::EnvFilter;

/// Environment variable holding the log filter directives.
pub const LOG_ENV: &str = "NEODB_LOG";

/// Filter used when [`LOG_ENV`] is unset, empty or invalid.
pub const DEFAULT_FILTER: &str = "info";

/// The filter to install, plus the reason the configured value was rejected, if it was.
#[derive(Debug)]
pub struct ResolvedFilter {
    pub filter: EnvFilter,
    pub rejected: Option<String>,
}

/// Builds the log filter from the raw value of [`LOG_ENV`].
#[must_use]
pub fn resolve_filter(value: Option<&str>) -> ResolvedFilter {
    let default = || EnvFilter::new(DEFAULT_FILTER);
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => ResolvedFilter {
            filter: default(),
            rejected: None,
        },
        Some(directives) => match EnvFilter::try_new(directives) {
            Ok(filter) => ResolvedFilter {
                filter,
                rejected: None,
            },
            Err(err) => ResolvedFilter {
                filter: default(),
                rejected: Some(format!("invalid {LOG_ENV} value {directives:?}: {err}")),
            },
        },
    }
}

/// Installs the global logger. Returns `false` if a logger was already installed
/// (e.g. by a test harness), in which case nothing changes.
pub fn init(value: Option<&str>) -> bool {
    let ResolvedFilter { filter, rejected } = resolve_filter(value);
    let installed = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .try_init()
        .is_ok();
    if let Some(reason) = rejected {
        tracing::warn!("{reason}; using default filter {DEFAULT_FILTER:?}");
    }
    installed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_value_uses_default() {
        let resolved = resolve_filter(None);
        assert_eq!(resolved.filter.to_string(), DEFAULT_FILTER);
        assert!(resolved.rejected.is_none());
    }

    #[test]
    fn blank_value_uses_default() {
        let resolved = resolve_filter(Some("   "));
        assert_eq!(resolved.filter.to_string(), DEFAULT_FILTER);
        assert!(resolved.rejected.is_none());
    }

    #[test]
    fn valid_directives_are_used() {
        let resolved = resolve_filter(Some(" debug,neodb_connect_lib=trace "));
        let rendered = resolved.filter.to_string();
        assert!(rendered.contains("neodb_connect_lib=trace"), "{rendered}");
        assert!(rendered.contains("debug"), "{rendered}");
        assert!(resolved.rejected.is_none());
    }

    #[test]
    fn invalid_directives_fall_back_and_report() {
        let resolved = resolve_filter(Some("info,=[bad"));
        assert_eq!(resolved.filter.to_string(), DEFAULT_FILTER);
        let reason = resolved.rejected.expect("invalid value must be reported");
        assert!(reason.contains(LOG_ENV), "{reason}");
        assert!(reason.contains("info,=[bad"), "{reason}");
    }

    #[test]
    fn init_installs_only_once() {
        // Both calls in one test: the global logger is process-wide.
        let first = init(Some("not a [valid filter"));
        let second = init(None);
        assert!(first);
        assert!(!second);
    }
}
