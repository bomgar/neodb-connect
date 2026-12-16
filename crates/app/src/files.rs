//! Checks for files the frontend asks to open or create.

use std::path::{Path, PathBuf};

/// Accepts `path` only if it is an existing file inside `working_dir` (after
/// resolving symlinks and `..`). Returns the canonical path.
///
/// # Errors
///
/// The file does not exist, is not a regular file, or lies outside.
pub fn validate_open_path(path: &Path, working_dir: &Path) -> Result<PathBuf, String> {
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    let root = working_dir
        .canonicalize()
        .map_err(|e| format!("working directory {}: {e}", working_dir.display()))?;
    if !canonical.starts_with(&root) {
        return Err(format!(
            "{} is outside the working directory",
            path.display()
        ));
    }
    if !canonical.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    Ok(canonical)
}

/// Normalizes a new SQL file name: trimmed, `.sql` appended if missing, no path
/// separators, not hidden.
///
/// # Errors
///
/// Describes why the name cannot be used.
pub fn sql_file_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("the file name must not be empty".into());
    }
    if name.contains('/') || name.contains('\\') {
        return Err("the file name must not contain '/' or '\\\\'".into());
    }
    if name.starts_with('.') {
        return Err("the file name must not start with '.'".into());
    }
    let has_extension = Path::new(name)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("sql"));
    Ok(if has_extension {
        name.to_owned()
    } else {
        format!("{name}.sql")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_paths_must_be_files_inside_the_working_dir() {
        let dir = tempfile::tempdir().unwrap();
        let wd = dir.path().join("wd");
        std::fs::create_dir_all(wd.join("connections/a/sql")).unwrap();
        let file = wd.join("connections/a/sql/q.sql");
        std::fs::write(&file, "").unwrap();
        let outside = dir.path().join("secret.txt");
        std::fs::write(&outside, "").unwrap();

        assert_eq!(
            validate_open_path(&file, &wd).unwrap(),
            file.canonicalize().unwrap()
        );
        let sneaky = wd.join("connections/../../secret.txt");
        assert!(
            validate_open_path(&sneaky, &wd)
                .unwrap_err()
                .contains("outside")
        );
        assert!(
            validate_open_path(&outside, &wd)
                .unwrap_err()
                .contains("outside")
        );
        assert!(
            validate_open_path(&wd.join("connections"), &wd)
                .unwrap_err()
                .contains("not a file")
        );
        assert!(
            validate_open_path(&wd.join("missing.sql"), &wd)
                .unwrap_err()
                .contains("cannot open")
        );
        assert!(
            validate_open_path(&file, &dir.path().join("nope"))
                .unwrap_err()
                .contains("working directory")
        );
        // A symlink inside pointing outside is rejected.
        let link = wd.join("connections/a/sql/link.sql");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(
            validate_open_path(&link, &wd)
                .unwrap_err()
                .contains("outside")
        );
    }

    #[test]
    fn sql_file_names() {
        assert_eq!(sql_file_name(" report ").unwrap(), "report.sql");
        assert_eq!(sql_file_name("Report.SQL").unwrap(), "Report.SQL");
        assert_eq!(sql_file_name("a.b").unwrap(), "a.b.sql");
        assert!(sql_file_name("").unwrap_err().contains("empty"));
        assert!(sql_file_name("a/b").unwrap_err().contains("'/'"));
        assert!(sql_file_name("a\\b").unwrap_err().contains("'/'"));
        assert!(sql_file_name(".hidden").unwrap_err().contains("'.'"));
    }
}
