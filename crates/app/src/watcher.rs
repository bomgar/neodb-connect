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

/// Watches `dir` (the connections directory) and calls `on_change` after each
/// burst of changes in it. Runs on the watcher's own thread.
///
/// The parent directory (the working directory) is watched recursively and
/// events are filtered to `dir`: a watch on `dir` itself would die for good when
/// it is deleted and recreated (e.g. by `git checkout` in the working
/// directory). `dir` need not exist; its parent is created if needed.
///
/// # Errors
///
/// The parent directory cannot be created or watched.
pub fn watch(dir: &Path, on_change: impl Fn() + Send + 'static) -> Result<Watcher, String> {
    let root = dir
        .parent()
        .ok_or_else(|| format!("{} has no parent directory", dir.display()))?;
    std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let subtree = dir.to_path_buf();
    let mut debouncer =
        new_debouncer(
            DEBOUNCE,
            None,
            move |result: DebounceEventResult| match result {
                Ok(events) => {
                    if events
                        .iter()
                        .any(|event| event.paths.iter().any(|p| p.starts_with(&subtree)))
                    {
                        on_change();
                    }
                }
                Err(errors) => {
                    for err in errors {
                        tracing::warn!("file watcher: {err}");
                    }
                }
            },
        )
        .map_err(|e| e.to_string())?;
    debouncer
        .watch(root, RecursiveMode::Recursive)
        .map_err(|e| format!("cannot watch {}: {e}", root.display()))?;
    Ok(Watcher {
        _debouncer: debouncer,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const WAIT: Duration = Duration::from_secs(10);

    fn notifications(dir: &Path) -> (Watcher, mpsc::Receiver<()>) {
        let (tx, rx) = mpsc::channel();
        let watcher = watch(dir, move || {
            let _ = tx.send(());
        })
        .unwrap();
        (watcher, rx)
    }

    /// Waits for the next notification, then for things to settle.
    fn changed(rx: &mpsc::Receiver<()>) {
        rx.recv_timeout(WAIT).expect("a change notification");
        while rx.recv_timeout(DEBOUNCE * 3).is_ok() {}
    }

    #[test]
    fn reports_changes_in_nested_directories() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("connections");
        std::fs::create_dir(&root).unwrap();
        let (_watcher, rx) = notifications(&root);

        std::fs::create_dir_all(root.join("a/sql")).unwrap();
        std::fs::write(root.join("a/sql/q.sql"), "select 1").unwrap();
        changed(&rx);
    }

    #[test]
    fn keeps_watching_when_the_directory_is_deleted_and_recreated() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        let root = work.join("connections");
        // Missing at startup: only the working directory is created.
        let (_watcher, rx) = notifications(&root);
        assert!(work.is_dir() && !root.exists());

        std::fs::create_dir_all(root.join("a")).unwrap();
        changed(&rx);
        std::fs::write(root.join("a/connection.toml"), "").unwrap();
        changed(&rx);

        std::fs::remove_dir_all(&root).unwrap();
        changed(&rx);
        std::fs::create_dir_all(root.join("b/sql")).unwrap();
        changed(&rx);
        std::fs::write(root.join("b/sql/q.sql"), "select 1").unwrap();
        changed(&rx);
    }

    #[test]
    fn ignores_changes_outside_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("connections");
        std::fs::create_dir(&root).unwrap();
        let (_watcher, rx) = notifications(&root);
        // macOS (FSEvents) may still deliver the creation of `root` above, which
        // happened just before watching started: let that settle first.
        while rx.recv_timeout(DEBOUNCE * 4).is_ok() {}

        std::fs::create_dir(dir.path().join(".git")).unwrap();
        std::fs::write(dir.path().join(".git/HEAD"), "ref").unwrap();
        std::fs::write(dir.path().join("connections-notes"), "").unwrap();
        assert!(rx.recv_timeout(DEBOUNCE * 6).is_err());
        std::fs::write(root.join("x"), "").unwrap();
        changed(&rx);
    }

    #[test]
    fn unwatchable_paths_are_errors() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        // A directory cannot be created below a file.
        assert!(watch(&file.join("sub").join("connections"), || {}).is_err());
        assert!(watch(Path::new("/"), || {}).is_err());
    }
}
