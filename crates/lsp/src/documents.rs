//! The documents Neovim has open, as seen by the language server.

use querymoon_db::config::ConnectionId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// One open document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub text: String,
    pub version: i32,
    /// File path, if the document is a file.
    pub path: Option<PathBuf>,
    /// Connection derived from the path.
    pub connection: Option<ConnectionId>,
}

/// Open documents by URI; shared between the language server and the app.
#[derive(Debug, Clone)]
pub struct Documents {
    working_dir: PathBuf,
    inner: Arc<RwLock<HashMap<String, Document>>>,
}

impl Documents {
    #[must_use]
    pub fn new(working_dir: &Path) -> Self {
        Self {
            working_dir: working_dir.to_path_buf(),
            inner: Arc::default(),
        }
    }

    #[must_use]
    pub fn working_dir(&self) -> &Path {
        &self.working_dir
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, HashMap<String, Document>> {
        self.inner
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Registers an opened document, resolving its connection.
    pub fn open(&self, uri: &str, path: Option<PathBuf>, version: i32, text: String) {
        let connection = path
            .as_deref()
            .and_then(|p| crate::binding::connection_for(p, &self.working_dir));
        self.write().insert(
            uri.to_owned(),
            Document {
                text,
                version,
                path,
                connection,
            },
        );
    }

    /// Replaces a document's text (full sync). Unknown URIs are ignored.
    pub fn change(&self, uri: &str, version: i32, text: String) {
        if let Some(doc) = self.write().get_mut(uri) {
            doc.version = version;
            doc.text = text;
        }
    }

    pub fn close(&self, uri: &str) {
        self.write().remove(uri);
    }

    /// A copy of a document.
    #[must_use]
    pub fn get(&self, uri: &str) -> Option<Document> {
        self.inner
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(uri)
            .cloned()
    }

    /// Number of open documents.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_change_close() {
        let docs = Documents::new(Path::new("/w"));
        assert!(docs.is_empty());
        docs.open(
            "file:///w/connections/a/sql/q.sql",
            Some("/w/connections/a/sql/q.sql".into()),
            1,
            "select 1".into(),
        );
        let doc = docs.get("file:///w/connections/a/sql/q.sql").unwrap();
        assert_eq!(doc.connection.map(|c| c.to_string()).as_deref(), Some("a"));
        assert_eq!(doc.version, 1);

        docs.change("file:///w/connections/a/sql/q.sql", 2, "select 2".into());
        docs.change("file:///unknown", 9, "x".into());
        let doc = docs.get("file:///w/connections/a/sql/q.sql").unwrap();
        assert_eq!((doc.version, doc.text.as_str()), (2, "select 2"));
        assert_eq!(docs.len(), 1);

        docs.close("file:///w/connections/a/sql/q.sql");
        assert!(docs.get("file:///w/connections/a/sql/q.sql").is_none());
        assert_eq!(docs.working_dir(), Path::new("/w"));
    }

    #[test]
    fn documents_without_paths_have_no_connection() {
        let docs = Documents::new(Path::new("/w"));
        docs.open("untitled:1", None, 1, String::new());
        assert_eq!(docs.get("untitled:1").unwrap().connection, None);
    }
}
