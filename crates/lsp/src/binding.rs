//! Which connection a file belongs to: `connections/<id>/sql/**` → `<id>`.

use querymoon_db::config::ConnectionId;
use querymoon_db::store::{CONNECTIONS_DIR, SQL_DIR};
use std::path::{Component, Path, PathBuf};

/// Best-effort canonical form: resolves symlinks of the longest existing ancestor
/// (the file itself may not exist yet, e.g. an unsaved new buffer).
fn canonical(path: &Path) -> PathBuf {
    let mut existing = path;
    let mut rest = Vec::new();
    loop {
        if let Ok(resolved) = existing.canonicalize() {
            return rest.iter().rev().fold(resolved, |acc, part| acc.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                existing = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// The connection of `path` within `working_dir`, if the file lives (at any
/// depth) in a connection's `sql/` directory.
#[must_use]
pub fn connection_for(path: &Path, working_dir: &Path) -> Option<ConnectionId> {
    let root = canonical(&working_dir.join(CONNECTIONS_DIR));
    let path = canonical(path);
    let relative = path.strip_prefix(&root).ok()?;
    let mut parts = relative.components();
    let Some(Component::Normal(id)) = parts.next() else {
        return None;
    };
    let Some(Component::Normal(sql)) = parts.next() else {
        return None;
    };
    // A file must follow, i.e. the path is not just the sql/ directory itself.
    if sql != SQL_DIR || parts.next().is_none() {
        return None;
    }
    ConnectionId::new(id.to_str()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_in_sql_dirs_are_bound() {
        let wd = Path::new("/w");
        let bound = |p: &str| connection_for(Path::new(p), wd).map(|id| id.to_string());
        assert_eq!(
            bound("/w/connections/local/sql/q.sql").as_deref(),
            Some("local")
        );
        assert_eq!(
            bound("/w/connections/local/sql/sub/q.sql").as_deref(),
            Some("local")
        );
        assert_eq!(bound("/w/connections/local/q.sql"), None);
        assert_eq!(bound("/w/connections/local/sql"), None);
        assert_eq!(bound("/w/connections/local/other/q.sql"), None);
        assert_eq!(bound("/w/elsewhere/q.sql"), None);
        assert_eq!(bound("/other/connections/local/sql/q.sql"), None);
        assert_eq!(bound("/w/connections/bad id/sql/q.sql"), None);
        assert_eq!(bound("/w/connections"), None);
    }

    #[test]
    fn symlinks_and_missing_files_resolve() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir_all(real.join("connections/pg/sql")).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        // Working dir given via the symlink, file via the real path (not yet saved).
        let file = real.join("connections/pg/sql/new.sql");
        assert_eq!(
            connection_for(&file, &link)
                .map(|id| id.to_string())
                .as_deref(),
            Some("pg")
        );
    }
}
