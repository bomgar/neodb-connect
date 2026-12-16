//! A private per-process directory for the language server socket and the Neovim
//! runtime files: `$XDG_RUNTIME_DIR/neodb-connect-<pid>/` (else the temp dir),
//! mode 0700, removed when dropped.

use std::ffi::OsString;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

pub struct RuntimeDir {
    dir: PathBuf,
}

const PREFIX: &str = "neodb-connect-";

/// Removes runtime directories of instances that are gone (crashed, killed, or
/// exited without cleanup): nothing accepts connections on their socket anymore.
fn remove_stale(base: &Path) {
    let own = format!("{PREFIX}{}", std::process::id());
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !name.starts_with(PREFIX) || name == own || !entry.path().is_dir() {
            continue;
        }
        let alive = std::os::unix::net::UnixStream::connect(entry.path().join("lsp.sock")).is_ok();
        if !alive {
            tracing::debug!(dir = %entry.path().display(), "removing stale runtime directory");
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

impl RuntimeDir {
    /// Creates the directory (replacing a stale one with the same name) and
    /// writes the Neovim runtime files into it.
    ///
    /// # Errors
    ///
    /// The directory or the files cannot be created.
    pub fn create(var: impl Fn(&str) -> Option<OsString>) -> std::io::Result<Self> {
        let base = var("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        Self::create_in(&base)
    }

    /// Like [`RuntimeDir::create`], inside `base`.
    ///
    /// # Errors
    ///
    /// The directory or the files cannot be created.
    pub fn create_in(base: &Path) -> std::io::Result<Self> {
        remove_stale(base);
        let dir = base.join(format!("{PREFIX}{}", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let created = Self { dir };
        neodb_nvim::runtime::write(&created.runtime())?;
        Ok(created)
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.dir
    }

    /// Removes the directory now (e.g. on app exit, where destructors may not run).
    pub fn remove(&self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }

    /// The language server socket path.
    #[must_use]
    pub fn socket(&self) -> PathBuf {
        self.dir.join("lsp.sock")
    }

    /// The Neovim runtime directory (contains `lua/neodb/`).
    #[must_use]
    pub fn runtime(&self) -> PathBuf {
        self.dir.join("runtime")
    }
}

impl Drop for RuntimeDir {
    fn drop(&mut self) {
        self.remove();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn creates_private_dir_with_runtime_and_cleans_up() {
        let base = tempfile::tempdir().unwrap();
        let runtime = RuntimeDir::create(|k| {
            (k == "XDG_RUNTIME_DIR").then(|| base.path().as_os_str().to_owned())
        })
        .unwrap();
        let dir = runtime.path().to_path_buf();
        assert!(dir.starts_with(base.path()));
        let mode = std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        assert!(runtime.runtime().join("lua/neodb/init.lua").is_file());
        assert_eq!(runtime.socket(), dir.join("lsp.sock"));
        drop(runtime);
        assert!(!dir.exists());
    }

    #[test]
    fn replaces_a_stale_dir_and_falls_back_to_temp() {
        let base = tempfile::tempdir().unwrap();
        let stale = base
            .path()
            .join(format!("neodb-connect-{}", std::process::id()));
        std::fs::create_dir_all(stale.join("junk")).unwrap();
        let runtime = RuntimeDir::create_in(base.path()).unwrap();
        assert!(!stale.join("junk").exists());
        drop(runtime);

        let fallback = RuntimeDir::create(|_| None).unwrap();
        assert!(fallback.path().starts_with(std::env::temp_dir()));
    }

    #[tokio::test]
    async fn removes_stale_dirs_but_keeps_live_ones() {
        let base = tempfile::tempdir().unwrap();
        let stale = base.path().join("neodb-connect-999999");
        std::fs::create_dir_all(&stale).unwrap();
        let live = base.path().join("neodb-connect-999998");
        std::fs::create_dir_all(&live).unwrap();
        let _listener = tokio::net::UnixListener::bind(live.join("lsp.sock")).unwrap();
        let unrelated = base.path().join("something-else");
        std::fs::create_dir_all(&unrelated).unwrap();

        let runtime = RuntimeDir::create_in(base.path()).unwrap();
        assert!(!stale.exists());
        assert!(live.exists());
        assert!(unrelated.exists());
        runtime.remove();
        assert!(!runtime.path().exists());
    }
}
