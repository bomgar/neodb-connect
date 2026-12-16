//! Serving the language server on a Unix socket in a private directory.

use crate::documents::Documents;
use std::path::{Path, PathBuf};
use tokio::net::UnixListener;
use tokio::task::JoinHandle;

/// Listens for LSP clients; every connection gets its own server session over the
/// shared [`Documents`]. The socket file is removed when this is dropped.
pub struct LspSocket {
    path: PathBuf,
    accept: JoinHandle<()>,
}

impl LspSocket {
    /// Binds `path` (removing a stale socket file) and starts accepting.
    ///
    /// # Errors
    ///
    /// The socket cannot be bound.
    pub fn bind(path: &Path, documents: Documents) -> std::io::Result<Self> {
        if path.exists() {
            std::fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        let accept = tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let documents = documents.clone();
                        tokio::spawn(async move {
                            let (read, write) = tokio::io::split(stream);
                            crate::server::serve(read, write, documents).await;
                            tracing::debug!("language server client disconnected");
                        });
                    }
                    Err(err) => {
                        tracing::warn!("language server socket: {err}");
                        break;
                    }
                }
            }
        });
        Ok(Self {
            path: path.to_path_buf(),
            accept,
        })
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for LspSocket {
    fn drop(&mut self) {
        self.accept.abort();
        let _ = std::fs::remove_file(&self.path);
    }
}
