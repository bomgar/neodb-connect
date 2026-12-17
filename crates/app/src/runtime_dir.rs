//! A private per-process directory for the language server socket and the Neovim
//! runtime files: `$XDG_RUNTIME_DIR/querymoon-<random>/` (else the temp dir),
//! removed when dropped.
//!
//! The directory may live in a shared, world-writable place like `/tmp`, so it is
//! created like `mkdtemp`: an unpredictable name, created exclusively (never reusing
//! an existing directory), mode 0700, and checked to be a real directory owned by us
//! before anything is written into it. Otherwise another local user could own the
//! directory holding the socket and the Lua code Neovim loads.

use std::ffi::OsString;
use std::fs::Permissions;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

pub struct RuntimeDir {
    dir: PathBuf,
}

const PREFIX: &str = "querymoon-";
/// Random characters in the directory name.
const RANDOM_LEN: usize = 12;
const SOCKET: &str = "lsp.sock";
/// The longest socket path we use: `sun_path` holds 104 bytes on macOS (108 on
/// Linux) including the terminating NUL; keep some margin.
const MAX_SOCKET_PATH: usize = 100;
/// Used when the socket path inside the preferred base would be too long.
const FALLBACK_BASE: &str = "/tmp";

fn current_uid() -> u32 {
    rustix::process::geteuid().as_raw()
}

/// Removes runtime directories of our own instances that are gone (crashed,
/// killed, or exited without cleanup): nothing accepts connections on their socket
/// anymore. Entries owned by other users, and anything that is not a real
/// directory (e.g. a symlink), are left alone.
fn remove_stale(base: &Path, uid: u32, own: &Path) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let is_ours = entry
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(PREFIX))
            && path != own
            && std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() && m.uid() == uid);
        if !is_ours {
            continue;
        }
        let alive = std::os::unix::net::UnixStream::connect(path.join(SOCKET)).is_ok();
        if !alive {
            tracing::debug!(dir = %path.display(), "removing stale runtime directory");
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

/// Whether a runtime directory in `base` keeps the socket path within the
/// `sun_path` limit.
fn fits_socket(base: &Path) -> bool {
    // "<base>/querymoon-<random>/lsp.sock"
    base.as_os_str().len() + 1 + PREFIX.len() + RANDOM_LEN + 1 + SOCKET.len() <= MAX_SOCKET_PATH
}

/// Checks that `dir` is a real directory owned by `uid` with mode 0700.
fn verify_private(dir: &Path, uid: u32) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(dir)?;
    let mode = meta.mode() & 0o7777;
    if !meta.is_dir() || meta.uid() != uid || mode != 0o700 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!(
                "runtime directory {} is not private (owner {}, mode {mode:o})",
                dir.display(),
                meta.uid()
            ),
        ));
    }
    Ok(())
}

impl RuntimeDir {
    /// Creates the directory and writes the Neovim runtime files into it.
    ///
    /// # Errors
    ///
    /// The directory or the files cannot be created, or the directory is not private.
    pub fn create(var: impl Fn(&str) -> Option<OsString>) -> std::io::Result<Self> {
        let base = var("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        Self::create_in(&base)
    }

    /// Like [`RuntimeDir::create`], inside `base` (or `/tmp` when the socket path
    /// inside `base` would be too long).
    ///
    /// # Errors
    ///
    /// The directory or the files cannot be created, or the directory is not private.
    pub fn create_in(base: &Path) -> std::io::Result<Self> {
        let base = if fits_socket(base) {
            base
        } else {
            tracing::debug!(base = %base.display(), "runtime directory base too long for a socket path");
            Path::new(FALLBACK_BASE)
        };
        let uid = current_uid();
        // Exclusive mkdir with a random name; retried by tempfile on collisions.
        let dir = tempfile::Builder::new()
            .prefix(PREFIX)
            .rand_bytes(RANDOM_LEN)
            .permissions(Permissions::from_mode(0o700))
            .tempdir_in(base)?
            .keep();
        let created = Self { dir };
        verify_private(&created.dir, uid)?;
        remove_stale(base, uid, &created.dir);
        querymoon_nvim::runtime::write(&created.runtime())?;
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
        self.dir.join(SOCKET)
    }

    /// The Neovim runtime directory (contains `lua/querymoon/`).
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
        assert!(runtime.runtime().join("lua/querymoon/init.lua").is_file());
        assert_eq!(runtime.socket(), dir.join("lsp.sock"));
        drop(runtime);
        assert!(!dir.exists());
    }

    #[test]
    fn names_are_unpredictable_and_never_reuse_an_existing_dir() {
        let base = tempfile::tempdir().unwrap();
        // The old predictable name, pre-created (e.g. by another user): ignored.
        let squatted = base
            .path()
            .join(format!("querymoon-{}", std::process::id()));
        std::fs::create_dir(&squatted).unwrap();
        let _listener = std::os::unix::net::UnixListener::bind(squatted.join("lsp.sock")).unwrap();
        let a = RuntimeDir::create_in(base.path()).unwrap();
        let b = RuntimeDir::create_in(base.path()).unwrap();
        assert_ne!(a.path(), b.path());
        for dir in [a.path(), b.path()] {
            assert_ne!(dir, squatted);
            let name = dir.file_name().unwrap().to_str().unwrap();
            assert_eq!(name.len(), PREFIX.len() + RANDOM_LEN, "{name}");
            assert!(name.starts_with(PREFIX));
        }
        assert!(squatted.exists());

        let fallback = RuntimeDir::create(|_| None).unwrap();
        assert!(fallback.path().starts_with(std::env::temp_dir()));
    }

    #[test]
    fn falls_back_to_tmp_when_the_socket_path_would_be_too_long() {
        let base = tempfile::tempdir().unwrap();
        let long = base.path().join("x".repeat(MAX_SOCKET_PATH));
        std::fs::create_dir(&long).unwrap();
        assert!(!fits_socket(&long));
        let runtime = RuntimeDir::create_in(&long).unwrap();
        assert!(runtime.path().starts_with(FALLBACK_BASE));
        assert!(runtime.socket().as_os_str().len() <= MAX_SOCKET_PATH);
        assert!(fits_socket(Path::new(
            "/var/folders/ab/cdefghijklmnopqrstuvwxyz0000gn/T"
        )));
    }

    #[test]
    fn verify_private_rejects_wrong_mode_owner_and_symlinks() {
        let base = tempfile::tempdir().unwrap();
        let uid = current_uid();
        let dir = base.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        std::fs::set_permissions(&dir, Permissions::from_mode(0o755)).unwrap();
        assert!(verify_private(&dir, uid).is_err());
        std::fs::set_permissions(&dir, Permissions::from_mode(0o700)).unwrap();
        verify_private(&dir, uid).unwrap();
        assert!(verify_private(&dir, uid + 1).is_err());
        let link = base.path().join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(verify_private(&link, uid).is_err());
        assert!(verify_private(&base.path().join("missing"), uid).is_err());
    }

    #[tokio::test]
    async fn removes_own_stale_dirs_but_keeps_live_ones_and_others() {
        let base = tempfile::tempdir().unwrap();
        let stale = base.path().join("querymoon-999999");
        std::fs::create_dir_all(stale.join("junk")).unwrap();
        let live = base.path().join("querymoon-999998");
        std::fs::create_dir_all(&live).unwrap();
        let _listener = tokio::net::UnixListener::bind(live.join("lsp.sock")).unwrap();
        let unrelated = base.path().join("something-else");
        std::fs::create_dir_all(&unrelated).unwrap();
        // A symlink with our prefix is never followed or removed.
        let target = base.path().join("target");
        std::fs::create_dir_all(target.join("keep")).unwrap();
        let link = base.path().join("querymoon-link");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let runtime = RuntimeDir::create_in(base.path()).unwrap();
        assert!(!stale.exists());
        assert!(live.exists());
        assert!(unrelated.exists());
        assert!(link.symlink_metadata().is_ok());
        assert!(target.join("keep").exists());
        assert!(runtime.path().exists());
        runtime.remove();
        assert!(!runtime.path().exists());
    }

    #[test]
    fn stale_cleanup_skips_dirs_of_other_users() {
        let base = tempfile::tempdir().unwrap();
        let stale = base.path().join("querymoon-999997");
        std::fs::create_dir(&stale).unwrap();
        // Pretend we are someone else: the directory is not ours to remove.
        remove_stale(base.path(), current_uid() + 1, Path::new("/nonexistent"));
        assert!(stale.exists());
        remove_stale(base.path(), current_uid(), Path::new("/nonexistent"));
        assert!(!stale.exists());
    }
}
