//! Watches the connections directory and reports (debounced) changes.

use notify_debouncer_full::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use std::path::Path;
use std::time::Duration;

/// Changes within this window are reported once.
pub const DEBOUNCE: Duration = Duration::from_millis(250);

/// Keeps watching while alive.
pub struct Watcher {
    _debouncer: Debouncer<RecommendedWatcher, RecommendedCache>,
}

/// Watches `dir` recursively (creating it if needed) and calls `on_change` after
/// each burst of changes. Runs on the watcher's own thread.
///
/// # Errors
///
/// The directory cannot be created or watched.
pub fn watch(dir: &Path, on_change: impl Fn() + Send + 'static) -> Result<Watcher, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut debouncer =
        new_debouncer(
            DEBOUNCE,
            None,
            move |result: DebounceEventResult| match result {
                Ok(events) if !events.is_empty() => on_change(),
                Ok(_) => {}
                Err(errors) => {
                    for err in errors {
                        tracing::warn!("file watcher: {err}");
                    }
                }
            },
        )
        .map_err(|e| e.to_string())?;
    debouncer
        .watch(dir, RecursiveMode::Recursive)
        .map_err(|e| format!("cannot watch {}: {e}", dir.display()))?;
    Ok(Watcher {
        _debouncer: debouncer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn reports_changes_in_nested_directories() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("connections");
        let (tx, rx) = mpsc::channel();
        let _watcher = watch(&root, move || {
            let _ = tx.send(());
        })
        .unwrap();
        assert!(root.is_dir(), "the watched directory is created");

        std::fs::create_dir_all(root.join("a/sql")).unwrap();
        std::fs::write(root.join("a/sql/q.sql"), "select 1").unwrap();
        rx.recv_timeout(Duration::from_secs(10))
            .expect("a change notification");
    }

    #[test]
    fn unwatchable_paths_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        // A directory cannot be created below a file.
        assert!(watch(&file.join("sub"), || {}).is_err());
    }
}
