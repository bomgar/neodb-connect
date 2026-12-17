//! Connections of the working directory: the tree shown in the UI, lazily opened
//! metadata sessions, and create/update/delete/test of connections.

use querymoon_db::config::{ConnectionConfig, ConnectionId, Engine, PasswordSource};
use querymoon_db::driver::{ConnectTarget, Index, RelationKind, Session};
use querymoon_db::secrets::{self, SecretStore};
use querymoon_db::store::{Store, StoreError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Event emitted when connections or their SQL files changed on disk.
pub const CHANGED_EVENT: &str = "connections-changed";

/// Whether a connection's metadata session is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state", content = "message")]
pub enum ConnectionStatus {
    Disconnected,
    Connected,
    Failed(String),
}

/// A top-level tree entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionSummary {
    pub id: String,
    /// Display name (`name` from the config, else the id).
    pub label: String,
    /// `postgres` / `sqlite`, or `None` if the config is invalid.
    pub engine: Option<String>,
    /// Why the config cannot be used, if it cannot.
    pub config_error: Option<String>,
    pub status: ConnectionStatus,
}

/// Identifies a tree node whose children are requested.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum NodeRef {
    #[serde(rename_all = "camelCase")]
    Connection { connection_id: String },
    #[serde(rename_all = "camelCase")]
    SqlFolder { connection_id: String },
    #[serde(rename_all = "camelCase")]
    Schema {
        connection_id: String,
        schema: String,
    },
    #[serde(rename_all = "camelCase")]
    Group {
        connection_id: String,
        schema: String,
        relation_kind: RelationKind,
    },
    #[serde(rename_all = "camelCase")]
    Relation {
        connection_id: String,
        schema: String,
        relation: String,
        /// Whether to offer an Indexes folder (from [`TreeNode::Relation`]).
        #[serde(default)]
        indexable: bool,
    },
    #[serde(rename_all = "camelCase")]
    Folder {
        connection_id: String,
        schema: String,
        relation: String,
        folder: FolderKind,
    },
}

/// A folder under a relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderKind {
    Columns,
    Indexes,
}

/// A child node in the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TreeNode {
    #[serde(rename_all = "camelCase")]
    SqlFolder {
        connection_id: String,
        count: usize,
    },
    #[serde(rename_all = "camelCase")]
    SqlFile {
        connection_id: String,
        name: String,
        path: PathBuf,
    },
    #[serde(rename_all = "camelCase")]
    Schema {
        connection_id: String,
        name: String,
        /// The connection's default schema (searched first for unqualified names).
        is_default: bool,
    },
    #[serde(rename_all = "camelCase")]
    Group {
        connection_id: String,
        schema: String,
        relation_kind: RelationKind,
        count: usize,
    },
    #[serde(rename_all = "camelCase")]
    Relation {
        connection_id: String,
        schema: String,
        name: String,
        relation_kind: RelationKind,
        /// Tables and materialized views: shows an Indexes folder.
        indexable: bool,
    },
    /// Columns or Indexes of a relation, loaded when expanded.
    #[serde(rename_all = "camelCase")]
    Folder {
        connection_id: String,
        schema: String,
        relation: String,
        folder: FolderKind,
    },
    #[serde(rename_all = "camelCase")]
    Column {
        name: String,
        data_type: String,
        nullable: bool,
        primary_key: bool,
    },
    Index(Index),
    /// Informational leaf, e.g. "no tables" or a connection error.
    Message {
        text: String,
        error: bool,
    },
}

/// How the stored password changes when saving a connection.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", tag = "action", content = "value")]
pub enum PasswordChange {
    Keep,
    Set(String),
    Clear,
}

/// A connection as edited in the dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDetails {
    pub id: String,
    pub config: ConnectionConfig,
    /// Whether the keychain holds a password for it.
    pub has_stored_password: bool,
}

fn parse_id(raw: &str) -> Result<ConnectionId, String> {
    ConnectionId::new(raw)
}

#[allow(clippy::needless_pass_by_value)] // Used as `map_err(store_err)`.
fn store_err(err: StoreError) -> String {
    err.to_string()
}

/// Reads an environment variable (injectable for tests).
pub type EnvLookup = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// A blocking secret-store call, run off the async runtime.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

struct Open {
    config: ConnectionConfig,
    session: Arc<Session>,
}

/// Told when a connection's session closed (see [`Connections::on_closed`]).
pub type ClosedListener = Box<dyn Fn(&ConnectionId) + Send + Sync>;

/// The connections of one working directory.
pub struct Connections {
    store: Store,
    home: PathBuf,
    secrets: Arc<dyn SecretStore>,
    env: EnvLookup,
    open: tokio::sync::Mutex<HashMap<ConnectionId, Open>>,
    failures: std::sync::Mutex<HashMap<ConnectionId, String>>,
    closed: std::sync::Mutex<Vec<ClosedListener>>,
}

impl Connections {
    #[must_use]
    pub fn new(store: Store, home: PathBuf, secrets: Arc<dyn SecretStore>, env: EnvLookup) -> Self {
        Self {
            store,
            home,
            secrets,
            env,
            open: tokio::sync::Mutex::default(),
            failures: std::sync::Mutex::default(),
            closed: std::sync::Mutex::default(),
        }
    }

    /// Registers a dependant (e.g. the catalog cache) that is told whenever a
    /// connection is closed: disconnected, saved, deleted, or its config changed
    /// on disk. What it derived from the old session or config is stale then.
    pub fn on_closed(&self, listener: impl Fn(&ConnectionId) + Send + Sync + 'static) {
        self.closed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(Box::new(listener));
    }

    /// The one place that tells dependants a connection closed.
    fn notify_closed(&self, id: &ConnectionId) {
        let listeners = self
            .closed
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for listener in listeners.iter() {
            listener(id);
        }
    }

    /// The store (e.g. to watch its directory).
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }

    /// How a database file picked in the file dialog is written into the form:
    /// absolute, with the home directory abbreviated as `~`.
    #[must_use]
    pub fn picked_sqlite_path(&self, picked: &std::path::Path) -> String {
        crate::paths::display_path(picked, &self.home)
    }

    fn failure(&self, id: &ConnectionId) -> Option<String> {
        self.failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    fn set_failure(&self, id: &ConnectionId, message: Option<String>) {
        let mut failures = self
            .failures
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match message {
            Some(m) => failures.insert(id.clone(), m),
            None => failures.remove(id),
        };
    }

    /// All connections with their status, sorted by id.
    ///
    /// # Errors
    ///
    /// The connections directory cannot be read.
    pub async fn list(&self) -> Result<Vec<ConnectionSummary>, String> {
        let entries = self.store.list().map_err(store_err)?;
        let open = self.open.lock().await;
        Ok(entries
            .into_iter()
            .map(|entry| {
                let status = if open.contains_key(&entry.id) {
                    ConnectionStatus::Connected
                } else if let Some(message) = self.failure(&entry.id) {
                    ConnectionStatus::Failed(message)
                } else {
                    ConnectionStatus::Disconnected
                };
                let (label, engine, config_error) = match &entry.config {
                    Ok(config) => (
                        config.name.clone().unwrap_or_else(|| entry.id.to_string()),
                        Some(config.engine.name().to_owned()),
                        None,
                    ),
                    Err(err) => (entry.id.to_string(), None, Some(err.clone())),
                };
                ConnectionSummary {
                    id: entry.id.to_string(),
                    label,
                    engine,
                    config_error,
                    status,
                }
            })
            .collect())
    }

    fn target(
        &self,
        id: &ConnectionId,
        config: &ConnectionConfig,
        password: Option<String>,
    ) -> ConnectTarget {
        match &config.engine {
            Engine::Postgres(pg) => ConnectTarget::Postgres {
                config: pg.clone(),
                password,
            },
            Engine::Sqlite(sqlite) => ConnectTarget::Sqlite {
                path: self.store.sqlite_path(id, &sqlite.path, &self.home),
            },
        }
    }

    async fn resolve_password(
        &self,
        id: &ConnectionId,
        config: &ConnectionConfig,
    ) -> Result<Option<String>, String> {
        let Engine::Postgres(pg) = &config.engine else {
            return Ok(None);
        };
        let source = pg.password.clone();
        let account = secrets::account_for(&self.store.dir(id));
        let store = Arc::clone(&self.secrets);
        let env = Arc::clone(&self.env);
        blocking(move || secrets::resolve_password(&source, &account, store.as_ref(), |v| env(v)))
            .await
    }

    /// The open session of a connection, connecting first if needed.
    ///
    /// # Errors
    ///
    /// The config is invalid, the password cannot be resolved or connecting fails.
    pub async fn session(&self, raw_id: &str) -> Result<Arc<Session>, String> {
        let id = parse_id(raw_id)?;
        if let Some(open) = self.open.lock().await.get(&id) {
            return Ok(Arc::clone(&open.session));
        }
        let result = self.connect_new(&id).await;
        match &result {
            Ok(_) => self.set_failure(&id, None),
            Err(message) => self.set_failure(&id, Some(message.clone())),
        }
        result
    }

    /// A new session of its own (not shared, not cached), e.g. for an export
    /// that must not disturb the shared session's open result.
    ///
    /// # Errors
    ///
    /// The config is invalid, the password cannot be resolved or connecting fails.
    pub async fn connect_separate(&self, id: &ConnectionId) -> Result<Session, String> {
        let config = self.store.load(id).map_err(store_err)?;
        let password = self.resolve_password(id, &config).await?;
        Session::connect(&self.target(id, &config, password))
            .await
            .map_err(|e| e.0)
    }

    async fn connect_new(&self, id: &ConnectionId) -> Result<Arc<Session>, String> {
        let config = self.store.load(id).map_err(store_err)?;
        let password = self.resolve_password(id, &config).await?;
        let session = Arc::new(
            Session::connect(&self.target(id, &config, password))
                .await
                .map_err(|e| e.0)?,
        );
        let mut open = self.open.lock().await;
        // Another request may have connected meanwhile; keep the first session.
        let entry = open.entry(id.clone()).or_insert(Open {
            config,
            session: Arc::clone(&session),
        });
        Ok(Arc::clone(&entry.session))
    }

    /// The configured default schema of a connection (PostgreSQL only).
    fn default_schema(&self, id: &ConnectionId) -> Option<String> {
        match self.store.load(id).ok()?.engine {
            Engine::Postgres(pg) => pg.default_schema,
            Engine::Sqlite(_) => None,
        }
    }

    /// Sets (or clears) a connection's default schema: saved in its
    /// `connection.toml` and applied to an open session at once.
    ///
    /// # Errors
    ///
    /// Invalid id, a SQLite connection, an unreadable/unwritable file, or the
    /// server refused the setting.
    pub async fn set_default_schema(
        &self,
        raw_id: &str,
        schema: Option<String>,
    ) -> Result<(), String> {
        let id = parse_id(raw_id)?;
        let config = self.store.load(&id).map_err(store_err)?;
        if !matches!(config.engine, Engine::Postgres(_)) {
            return Err("only PostgreSQL connections have a default schema".into());
        }
        self.store
            .set_default_schema(&id, schema.as_deref())
            .map_err(store_err)?;
        let session = {
            let mut open = self.open.lock().await;
            open.get_mut(&id).map(|entry| {
                // Keep the cached config in step, so the file watcher does not
                // see a change and drop the session.
                if let Engine::Postgres(pg) = &mut entry.config.engine {
                    pg.default_schema.clone_from(&schema);
                }
                Arc::clone(&entry.session)
            })
        };
        if let Some(session) = session {
            session.set_default_schema(schema).await.map_err(|e| e.0)?;
        }
        Ok(())
    }

    /// Closes a connection's session (no-op if not open), clears its error and
    /// tells dependants.
    ///
    /// # Errors
    ///
    /// The id is invalid.
    pub async fn disconnect(&self, raw_id: &str) -> Result<(), String> {
        let id = parse_id(raw_id)?;
        self.open.lock().await.remove(&id);
        self.set_failure(&id, None);
        self.notify_closed(&id);
        Ok(())
    }

    /// Drops sessions whose config changed or disappeared on disk and tells
    /// dependants. Returns whether any session was dropped.
    pub async fn reconcile(&self) -> bool {
        let mut dropped = Vec::new();
        self.open.lock().await.retain(|id, o| {
            let keep = self.store.load(id).is_ok_and(|config| config == o.config);
            if !keep {
                dropped.push(id.clone());
            }
            keep
        });
        for id in &dropped {
            self.notify_closed(id);
        }
        !dropped.is_empty()
    }

    /// Children of a tree node.
    ///
    /// # Errors
    ///
    /// Invalid ids, unreadable files or failed metadata queries. A failed connect
    /// is not an error here: it becomes a message node next to the SQL files.
    pub async fn children(&self, node: &NodeRef) -> Result<Vec<TreeNode>, String> {
        match node {
            NodeRef::Connection { connection_id } => {
                let id = parse_id(connection_id)?;
                let count = self.store.sql_files(&id).map_err(store_err)?.len();
                let mut nodes = vec![TreeNode::SqlFolder {
                    connection_id: connection_id.clone(),
                    count,
                }];
                match self.session(connection_id).await {
                    Ok(session) => {
                        let schemas = session.schemas().await.map_err(|e| e.0)?;
                        let default = self.default_schema(&id);
                        nodes.extend(schemas.into_iter().map(|name| TreeNode::Schema {
                            connection_id: connection_id.clone(),
                            is_default: default.as_deref() == Some(name.as_str()),
                            name,
                        }));
                    }
                    Err(text) => nodes.push(TreeNode::Message { text, error: true }),
                }
                Ok(nodes)
            }
            NodeRef::SqlFolder { connection_id } => {
                let id = parse_id(connection_id)?;
                let files = self.store.sql_files(&id).map_err(store_err)?;
                if files.is_empty() {
                    return Ok(vec![message("no SQL files yet")]);
                }
                Ok(files
                    .into_iter()
                    .map(|f| TreeNode::SqlFile {
                        connection_id: connection_id.clone(),
                        name: f.name,
                        path: f.path,
                    })
                    .collect())
            }
            NodeRef::Schema {
                connection_id,
                schema,
            } => {
                let session = self.session(connection_id).await?;
                let relations = session.relations(schema).await.map_err(|e| e.0)?;
                let groups: Vec<TreeNode> = [RelationKind::Table, RelationKind::View]
                    .into_iter()
                    .filter_map(|kind| {
                        let count = relations.iter().filter(|r| r.kind == kind).count();
                        (count > 0).then(|| TreeNode::Group {
                            connection_id: connection_id.clone(),
                            schema: schema.clone(),
                            relation_kind: kind,
                            count,
                        })
                    })
                    .collect();
                Ok(if groups.is_empty() {
                    vec![message("no tables or views")]
                } else {
                    groups
                })
            }
            NodeRef::Group {
                connection_id,
                schema,
                relation_kind,
            } => {
                let session = self.session(connection_id).await?;
                let relations = session.relations(schema).await.map_err(|e| e.0)?;
                Ok(relations
                    .into_iter()
                    .filter(|r| r.kind == *relation_kind)
                    .map(|r| TreeNode::Relation {
                        connection_id: connection_id.clone(),
                        schema: schema.clone(),
                        name: r.name,
                        relation_kind: r.kind,
                        indexable: r.indexable,
                    })
                    .collect())
            }
            NodeRef::Relation {
                connection_id: id,
                schema: s,
                relation: r,
                indexable,
            } => Ok(relation_folders(id, s, r, *indexable)),
            NodeRef::Folder {
                connection_id: id,
                schema: s,
                relation: r,
                folder,
            } => folder_children(&*self.session(id).await?, s, r, *folder).await,
        }
    }

    /// A connection's config for editing.
    ///
    /// # Errors
    ///
    /// Invalid id, missing or invalid config, or the keychain cannot be read.
    pub async fn details(&self, raw_id: &str) -> Result<ConnectionDetails, String> {
        let id = parse_id(raw_id)?;
        let config = self.store.load(&id).map_err(store_err)?;
        let account = secrets::account_for(&self.store.dir(&id));
        let store = Arc::clone(&self.secrets);
        let has_stored_password = blocking(move || store.get(&account).map(|s| s.is_some()))
            .await
            .unwrap_or(false);
        Ok(ConnectionDetails {
            id: id.to_string(),
            config,
            has_stored_password,
        })
    }

    /// Creates (`create = true`) or updates a connection and applies the password
    /// change. An open session is closed so the next use picks up the changes.
    ///
    /// # Errors
    ///
    /// Invalid id, the connection exists (create) or not (update), file or
    /// keychain errors.
    pub async fn save(
        &self,
        raw_id: &str,
        create: bool,
        config: &ConnectionConfig,
        password: PasswordChange,
    ) -> Result<(), String> {
        let id = parse_id(raw_id)?;
        if create {
            self.store.create(&id, config).map_err(store_err)?;
        } else {
            self.store.update(&id, config).map_err(store_err)?;
        }
        let account = secrets::account_for(&self.store.dir(&id));
        let store = Arc::clone(&self.secrets);
        match password {
            PasswordChange::Keep => {}
            PasswordChange::Set(secret) => {
                blocking(move || store.set(&account, &secret))
                    .await
                    .map_err(|e| format!("saved, but the password could not be stored: {e}"))?;
            }
            PasswordChange::Clear => {
                blocking(move || store.delete(&account))
                    .await
                    .map_err(|e| format!("saved, but the password could not be removed: {e}"))?;
            }
        }
        self.disconnect(raw_id).await
    }

    /// Deletes a connection's config and stored password (SQL files are kept).
    ///
    /// # Errors
    ///
    /// Invalid id, missing connection, or file errors. Keychain errors are logged.
    pub async fn delete(&self, raw_id: &str) -> Result<(), String> {
        let id = parse_id(raw_id)?;
        self.disconnect(raw_id).await?;
        let account = secrets::account_for(&self.store.dir(&id));
        self.store.delete(&id).map_err(store_err)?;
        let store = Arc::clone(&self.secrets);
        if let Err(err) = blocking(move || store.delete(&account)).await {
            tracing::warn!("could not remove the stored password of {id}: {err}");
        }
        Ok(())
    }

    /// Creates an empty SQL file in a connection's `sql/` directory and returns
    /// its path. Existing files are never overwritten.
    ///
    /// # Errors
    ///
    /// Invalid id or name, missing connection, existing file or I/O errors.
    pub fn new_sql_file(&self, raw_id: &str, raw_name: &str) -> Result<PathBuf, String> {
        let id = parse_id(raw_id)?;
        self.store.load(&id).map_err(store_err)?;
        let name = crate::files::sql_file_name(raw_name)?;
        let dir = self.store.sql_dir(&id);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(&name);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    format!("{name} already exists")
                } else {
                    format!("{}: {e}", path.display())
                }
            })?;
        Ok(path)
    }

    /// Tests a (possibly unsaved) config. Without an explicit password, the
    /// configured source is used: an environment variable, or the keychain entry
    /// of `raw_id` — the latter only while the tested config still points at the
    /// server it was stored for (see [`test_password`](Self::test_password)).
    ///
    /// # Errors
    ///
    /// Why connecting failed.
    pub async fn test(
        &self,
        raw_id: &str,
        config: &ConnectionConfig,
        password: Option<String>,
    ) -> Result<String, String> {
        let id = parse_id(raw_id)?;
        let password = self.test_password(&id, config, password).await?;
        querymoon_db::driver::test_connection(&self.target(&id, config, password))
            .await
            .map_err(|e| e.0)
    }

    /// The password a test of `config` connects with. The keychain password of
    /// `id` is only sent when the saved config of `id` has the same engine, host,
    /// port, database and user: the dialog may have changed the server, and a
    /// stored password must never go to a server it was not saved for. Otherwise
    /// the test needs an explicitly entered password (it connects without one).
    async fn test_password(
        &self,
        id: &ConnectionId,
        config: &ConnectionConfig,
        password: Option<String>,
    ) -> Result<Option<String>, String> {
        if password.is_some() {
            return Ok(password);
        }
        if uses_keychain(config)
            && !self
                .store
                .load(id)
                .is_ok_and(|saved| same_server(&saved, config))
        {
            return Ok(None);
        }
        self.resolve_password(id, config).await
    }
}

/// Whether two configs connect to the same server as the same user (what a
/// stored password belongs to).
fn same_server(a: &ConnectionConfig, b: &ConnectionConfig) -> bool {
    match (&a.engine, &b.engine) {
        (Engine::Postgres(a), Engine::Postgres(b)) => {
            a.host == b.host && a.port == b.port && a.database == b.database && a.user == b.user
        }
        (Engine::Sqlite(_), Engine::Sqlite(_)) => true,
        _ => false,
    }
}

/// The folders under a relation: Columns, and Indexes if it can have any.
fn relation_folders(
    connection_id: &str,
    schema: &str,
    relation: &str,
    indexable: bool,
) -> Vec<TreeNode> {
    let folders: &[FolderKind] = if indexable {
        &[FolderKind::Columns, FolderKind::Indexes]
    } else {
        &[FolderKind::Columns]
    };
    folders
        .iter()
        .map(|&folder| TreeNode::Folder {
            connection_id: connection_id.to_owned(),
            schema: schema.to_owned(),
            relation: relation.to_owned(),
            folder,
        })
        .collect()
}

/// The columns or indexes of a relation.
async fn folder_children(
    session: &Session,
    schema: &str,
    relation: &str,
    folder: FolderKind,
) -> Result<Vec<TreeNode>, String> {
    match folder {
        FolderKind::Columns => {
            let columns = session.columns(schema, relation).await.map_err(|e| e.0)?;
            Ok(columns
                .into_iter()
                .map(|c| TreeNode::Column {
                    name: c.name,
                    data_type: c.data_type,
                    nullable: c.nullable,
                    primary_key: c.primary_key,
                })
                .collect())
        }
        FolderKind::Indexes => {
            let indexes = session.indexes(schema, relation).await.map_err(|e| e.0)?;
            Ok(if indexes.is_empty() {
                vec![message("no indexes")]
            } else {
                indexes.into_iter().map(TreeNode::Index).collect()
            })
        }
    }
}

fn message(text: &str) -> TreeNode {
    TreeNode::Message {
        text: text.to_owned(),
        error: false,
    }
}

/// Whether the given password source stores the password in the keychain.
#[must_use]
pub fn uses_keychain(config: &ConnectionConfig) -> bool {
    matches!(&config.engine, Engine::Postgres(pg) if pg.password == PasswordSource::Keyring)
}

#[cfg(test)]
mod tests {
    use super::*;
    use querymoon_db::config::{PostgresConfig, SqliteConfig, SslMode};
    use querymoon_db::secrets::MemorySecrets;

    struct Fixture {
        _dir: tempfile::TempDir,
        connections: Connections,
        secrets: Arc<MemorySecrets>,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let secrets = Arc::new(MemorySecrets::default());
        let connections = Connections::new(
            Store::new(dir.path()),
            dir.path().to_path_buf(),
            secrets.clone(),
            Arc::new(|var| (var == "TEST_PW").then(|| "from-env".to_owned())),
        );
        Fixture {
            _dir: dir,
            connections,
            secrets,
        }
    }

    fn sqlite(path: &str) -> ConnectionConfig {
        ConnectionConfig {
            name: None,
            engine: Engine::Sqlite(SqliteConfig { path: path.into() }),
        }
    }

    fn postgres(password: PasswordSource) -> ConnectionConfig {
        ConnectionConfig {
            name: Some("PG".into()),
            engine: Engine::Postgres(PostgresConfig {
                host: "127.0.0.1".into(),
                port: 1,
                database: "d".into(),
                user: "u".into(),
                ssl_mode: SslMode::Disable,
                password,
                default_schema: None,
            }),
        }
    }

    /// Creates a SQLite connection `id` whose database has one table and one view.
    fn add_sqlite(f: &Fixture, id: &str) {
        f.connections
            .store
            .create(&ConnectionId::new(id).unwrap(), &sqlite("db.sqlite"))
            .unwrap();
        let path = f
            .connections
            .store
            .dir(&ConnectionId::new(id).unwrap())
            .join("db.sqlite");
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.execute_batch(
            "create table users (id integer primary key, name text not null);
             create unique index users_name on users (name);
             create view names as select name from users;",
        )
        .unwrap();
    }

    fn conn(id: &str) -> NodeRef {
        NodeRef::Connection {
            connection_id: id.into(),
        }
    }

    #[tokio::test]
    async fn default_schema_is_only_for_postgres_and_saved() {
        let f = fixture();
        add_sqlite(&f, "local");
        let err = f
            .connections
            .set_default_schema("local", Some("main".into()))
            .await
            .unwrap_err();
        assert!(err.contains("only PostgreSQL"), "{err}");
        // A PostgreSQL connection (not reachable): the setting is still saved.
        let id = ConnectionId::new("pg").unwrap();
        f.connections
            .store()
            .create(&id, &postgres(PasswordSource::None))
            .unwrap();
        f.connections
            .set_default_schema("pg", Some("shop".into()))
            .await
            .unwrap();
        let Engine::Postgres(pg) = f.connections.store().load(&id).unwrap().engine else {
            panic!()
        };
        assert_eq!(pg.default_schema.as_deref(), Some("shop"));
        assert_eq!(f.connections.default_schema(&id).as_deref(), Some("shop"));
        f.connections.set_default_schema("pg", None).await.unwrap();
        assert_eq!(f.connections.default_schema(&id), None);
        assert!(
            f.connections
                .set_default_schema("missing", None)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn lists_connections_with_labels_engines_and_errors() {
        let f = fixture();
        add_sqlite(&f, "local");
        f.connections
            .save(
                "pg",
                true,
                &postgres(PasswordSource::None),
                PasswordChange::Keep,
            )
            .await
            .unwrap();
        let bad = f.connections.store.root().join("broken");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("connection.toml"), "engine = \"oracle\"").unwrap();

        let list = f.connections.list().await.unwrap();
        let summary: Vec<_> = list
            .iter()
            .map(|c| (c.id.as_str(), c.label.as_str(), c.engine.as_deref()))
            .collect();
        assert_eq!(
            summary,
            [
                ("broken", "broken", None),
                ("local", "local", Some("sqlite")),
                ("pg", "PG", Some("postgres")),
            ]
        );
        assert!(list[0].config_error.as_ref().unwrap().contains("oracle"));
        assert!(
            list.iter()
                .all(|c| c.status == ConnectionStatus::Disconnected)
        );
    }

    #[tokio::test]
    async fn browses_a_sqlite_database() {
        let f = fixture();
        add_sqlite(&f, "local");
        let sql_dir = f
            .connections
            .store
            .sql_dir(&ConnectionId::new("local").unwrap());
        std::fs::write(sql_dir.join("report.sql"), "select 1").unwrap();

        let top = f.connections.children(&conn("local")).await.unwrap();
        assert_eq!(
            top,
            vec![
                TreeNode::SqlFolder {
                    connection_id: "local".into(),
                    count: 1
                },
                TreeNode::Schema {
                    connection_id: "local".into(),
                    name: "main".into(),
                    is_default: false,
                },
            ]
        );
        assert_eq!(
            f.connections.list().await.unwrap()[0].status,
            ConnectionStatus::Connected
        );

        let files = f
            .connections
            .children(&NodeRef::SqlFolder {
                connection_id: "local".into(),
            })
            .await
            .unwrap();
        assert!(matches!(&files[0], TreeNode::SqlFile { name, .. } if name == "report.sql"));

        let groups = f
            .connections
            .children(&NodeRef::Schema {
                connection_id: "local".into(),
                schema: "main".into(),
            })
            .await
            .unwrap();
        assert_eq!(groups.len(), 2);
        assert!(matches!(
            groups[0],
            TreeNode::Group {
                relation_kind: RelationKind::Table,
                count: 1,
                ..
            }
        ));

        let views = f
            .connections
            .children(&NodeRef::Group {
                connection_id: "local".into(),
                schema: "main".into(),
                relation_kind: RelationKind::View,
            })
            .await
            .unwrap();
        assert!(matches!(
            &views[..],
            [TreeNode::Relation { name, indexable: false, .. }] if name == "names"
        ));
        f.connections.disconnect("local").await.unwrap();
        assert_eq!(
            f.connections.list().await.unwrap()[0].status,
            ConnectionStatus::Disconnected
        );
    }

    #[tokio::test]
    async fn relations_have_column_and_index_folders() {
        let f = fixture();
        add_sqlite(&f, "local");
        let tables = f
            .connections
            .children(&NodeRef::Group {
                connection_id: "local".into(),
                schema: "main".into(),
                relation_kind: RelationKind::Table,
            })
            .await
            .unwrap();
        assert!(matches!(
            &tables[..],
            [TreeNode::Relation {
                indexable: true,
                ..
            }]
        ));

        let folder = |relation: &str, folder| TreeNode::Folder {
            connection_id: "local".into(),
            schema: "main".into(),
            relation: relation.into(),
            folder,
        };
        let relation = |relation: &str, indexable| NodeRef::Relation {
            connection_id: "local".into(),
            schema: "main".into(),
            relation: relation.into(),
            indexable,
        };
        assert_eq!(
            f.connections
                .children(&relation("users", true))
                .await
                .unwrap(),
            vec![
                folder("users", FolderKind::Columns),
                folder("users", FolderKind::Indexes)
            ]
        );
        assert_eq!(
            f.connections
                .children(&relation("names", false))
                .await
                .unwrap(),
            vec![folder("names", FolderKind::Columns)]
        );

        let folder_ref = |relation: &str, folder| NodeRef::Folder {
            connection_id: "local".into(),
            schema: "main".into(),
            relation: relation.into(),
            folder,
        };
        let indexes = f
            .connections
            .children(&folder_ref("users", FolderKind::Indexes))
            .await
            .unwrap();
        assert!(
            matches!(&indexes[..], [TreeNode::Index(i)] if i.name == "users_name" && i.unique && i.columns == ["name"]),
            "{indexes:?}"
        );
        assert_eq!(
            f.connections
                .children(&folder_ref("names", FolderKind::Indexes))
                .await
                .unwrap(),
            vec![message("no indexes")]
        );

        let columns = f
            .connections
            .children(&folder_ref("users", FolderKind::Columns))
            .await
            .unwrap();
        assert_eq!(
            columns[0],
            TreeNode::Column {
                name: "id".into(),
                data_type: "integer".into(),
                nullable: true,
                primary_key: true
            }
        );
    }

    #[tokio::test]
    async fn empty_folders_and_schemas_say_so() {
        let f = fixture();
        let id = ConnectionId::new("empty").unwrap();
        f.connections.store.create(&id, &sqlite("e.db")).unwrap();
        rusqlite::Connection::open(f.connections.store.dir(&id).join("e.db"))
            .unwrap()
            .execute_batch("create table t (x); drop table t;")
            .unwrap();
        let files = f
            .connections
            .children(&NodeRef::SqlFolder {
                connection_id: "empty".into(),
            })
            .await
            .unwrap();
        assert_eq!(files, vec![message("no SQL files yet")]);
        let groups = f
            .connections
            .children(&NodeRef::Schema {
                connection_id: "empty".into(),
                schema: "main".into(),
            })
            .await
            .unwrap();
        assert_eq!(groups, vec![message("no tables or views")]);
    }

    #[tokio::test]
    async fn failed_connect_keeps_sql_files_and_reports_the_error() {
        let f = fixture();
        f.connections
            .save("missing", true, &sqlite("nope.db"), PasswordChange::Keep)
            .await
            .unwrap();
        let top = f.connections.children(&conn("missing")).await.unwrap();
        assert!(matches!(top[0], TreeNode::SqlFolder { .. }));
        assert!(
            matches!(&top[1], TreeNode::Message { error: true, text } if text.contains("not found"))
        );
        let status = f.connections.list().await.unwrap()[0].status.clone();
        assert!(matches!(status, ConnectionStatus::Failed(m) if m.contains("not found")));
        // Disconnect clears the error.
        f.connections.disconnect("missing").await.unwrap();
        assert_eq!(
            f.connections.list().await.unwrap()[0].status,
            ConnectionStatus::Disconnected
        );
    }

    #[tokio::test]
    async fn invalid_ids_are_rejected() {
        let f = fixture();
        assert!(f.connections.children(&conn("../etc")).await.is_err());
        assert!(f.connections.disconnect("a/b").await.is_err());
        assert!(f.connections.details("").await.is_err());
    }

    #[tokio::test]
    async fn save_applies_password_changes_and_details_report_them() {
        let f = fixture();
        let config = postgres(PasswordSource::Keyring);
        f.connections
            .save("pg", true, &config, PasswordChange::Set("pw".into()))
            .await
            .unwrap();
        let account =
            secrets::account_for(&f.connections.store.dir(&ConnectionId::new("pg").unwrap()));
        assert_eq!(f.secrets.get(&account), Ok(Some("pw".into())));
        let details = f.connections.details("pg").await.unwrap();
        assert!(details.has_stored_password);
        assert_eq!(details.config, config);

        f.connections
            .save("pg", false, &config, PasswordChange::Keep)
            .await
            .unwrap();
        assert_eq!(f.secrets.get(&account), Ok(Some("pw".into())));
        f.connections
            .save("pg", false, &config, PasswordChange::Clear)
            .await
            .unwrap();
        assert_eq!(f.secrets.get(&account), Ok(None));

        assert!(
            f.connections
                .save("pg", true, &config, PasswordChange::Keep)
                .await
                .unwrap_err()
                .contains("already exists")
        );
        assert!(
            f.connections
                .save("other", false, &config, PasswordChange::Keep)
                .await
                .unwrap_err()
                .contains("does not exist")
        );
    }

    #[tokio::test]
    async fn delete_removes_config_and_password() {
        let f = fixture();
        f.connections
            .save(
                "pg",
                true,
                &postgres(PasswordSource::Keyring),
                PasswordChange::Set("pw".into()),
            )
            .await
            .unwrap();
        let account =
            secrets::account_for(&f.connections.store.dir(&ConnectionId::new("pg").unwrap()));
        f.connections.delete("pg").await.unwrap();
        assert_eq!(f.connections.list().await.unwrap(), vec![]);
        assert_eq!(f.secrets.get(&account), Ok(None));
        assert!(f.connections.delete("pg").await.is_err());
    }

    #[tokio::test]
    async fn test_uses_given_or_configured_password() {
        let f = fixture();
        add_sqlite(&f, "local");
        let config = f
            .connections
            .store
            .load(&ConnectionId::new("local").unwrap())
            .unwrap();
        let version = f.connections.test("local", &config, None).await.unwrap();
        assert!(version.starts_with("SQLite"));

        // Env source resolves; the server (port 1) is unreachable either way.
        let err = f
            .connections
            .test("pg", &postgres(PasswordSource::Env("TEST_PW".into())), None)
            .await
            .unwrap_err();
        assert!(!err.contains("environment variable"), "{err}");
        let err = f
            .connections
            .test("pg", &postgres(PasswordSource::Env("NOPE".into())), None)
            .await
            .unwrap_err();
        assert!(err.contains("NOPE"), "{err}");
        let err = f
            .connections
            .test("pg", &postgres(PasswordSource::Keyring), Some("pw".into()))
            .await
            .unwrap_err();
        assert_ne!(err, "");
    }

    #[tokio::test]
    async fn stored_passwords_are_only_tested_against_their_own_server() {
        let f = fixture();
        let id = ConnectionId::new("pg").unwrap();
        let saved = postgres(PasswordSource::Keyring);
        f.connections
            .save("pg", true, &saved, PasswordChange::Set("s3cret".into()))
            .await
            .unwrap();
        let password = |config: ConnectionConfig, given: Option<&'static str>| {
            let connections = &f.connections;
            let id = id.clone();
            async move {
                connections
                    .test_password(&id, &config, given.map(str::to_owned))
                    .await
                    .unwrap()
            }
        };
        let stored = Some("s3cret".to_owned());
        assert_eq!(password(saved.clone(), None).await, stored);
        // Fields that do not decide the server keep it.
        let mut renamed = saved.clone();
        renamed.name = Some("Other name".into());
        if let Engine::Postgres(pg) = &mut renamed.engine {
            pg.ssl_mode = SslMode::Require;
        }
        assert_eq!(password(renamed, None).await, stored);

        let changes: [fn(&mut PostgresConfig); 4] = [
            |pg| pg.host = "evil.example".into(),
            |pg| pg.port = 2,
            |pg| pg.database = "other".into(),
            |pg| pg.user = "other".into(),
        ];
        for change in changes {
            let mut moved = saved.clone();
            if let Engine::Postgres(pg) = &mut moved.engine {
                change(pg);
            }
            assert_eq!(password(moved.clone(), None).await, None);
            assert_eq!(
                password(moved, Some("typed")).await,
                Some("typed".to_owned())
            );
        }
        // A different engine, or an id without a saved config, never gets it.
        assert!(!same_server(&saved, &sqlite("db.sqlite")));
        assert!(same_server(&sqlite("a"), &sqlite("b")));
        let unsaved = f
            .connections
            .test_password(&ConnectionId::new("new").unwrap(), &saved, None)
            .await
            .unwrap();
        assert_eq!(unsaved, None);
        // Environment sources are not keychain secrets.
        assert_eq!(
            password(postgres(PasswordSource::Env("TEST_PW".into())), None).await,
            Some("from-env".to_owned())
        );
    }

    #[tokio::test]
    async fn reconcile_drops_sessions_with_changed_configs() {
        let f = fixture();
        add_sqlite(&f, "local");
        f.connections.session("local").await.unwrap();
        assert!(!f.connections.reconcile().await);
        let id = ConnectionId::new("local").unwrap();
        let mut config = f.connections.store.load(&id).unwrap();
        config.name = Some("Renamed".into());
        f.connections.store.update(&id, &config).unwrap();
        assert!(f.connections.reconcile().await);
        assert_eq!(
            f.connections.list().await.unwrap()[0].status,
            ConnectionStatus::Disconnected
        );
    }

    #[tokio::test]
    async fn dependants_are_told_when_a_connection_closes() {
        let f = fixture();
        let closed = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let seen = Arc::clone(&closed);
        f.connections
            .on_closed(move |id| seen.lock().unwrap().push(id.to_string()));
        let take = || std::mem::take(&mut *closed.lock().unwrap());
        add_sqlite(&f, "a");
        add_sqlite(&f, "b");

        f.connections.disconnect("a").await.unwrap();
        assert_eq!(take(), ["a"]);
        f.connections
            .save("a", false, &sqlite("other.sqlite"), PasswordChange::Keep)
            .await
            .unwrap();
        assert_eq!(take(), ["a"]);
        f.connections.delete("a").await.unwrap();
        assert_eq!(take(), ["a"]);

        // On-disk changes: only sessions whose config changed close.
        f.connections.session("b").await.unwrap();
        assert!(!f.connections.reconcile().await);
        assert_eq!(take(), Vec::<String>::new());
        let id = ConnectionId::new("b").unwrap();
        f.connections
            .store
            .update(&id, &sqlite("moved.sqlite"))
            .unwrap();
        assert!(f.connections.reconcile().await);
        assert_eq!(take(), ["b"]);
    }

    #[tokio::test]
    async fn sessions_are_reused() {
        let f = fixture();
        add_sqlite(&f, "local");
        let a = f.connections.session("local").await.unwrap();
        let b = f.connections.session("local").await.unwrap();
        assert!(Arc::ptr_eq(&a, &b));
    }

    #[tokio::test]
    async fn new_sql_files_are_created_but_never_overwritten() {
        let f = fixture();
        add_sqlite(&f, "local");
        let path = f.connections.new_sql_file("local", "report").unwrap();
        assert!(path.ends_with("connections/local/sql/report.sql"));
        assert!(path.is_file());
        assert!(
            f.connections
                .new_sql_file("local", "report.sql")
                .unwrap_err()
                .contains("already exists")
        );
        assert!(f.connections.new_sql_file("local", "a/b").is_err());
        assert!(
            f.connections
                .new_sql_file("missing", "x")
                .unwrap_err()
                .contains("does not exist")
        );
        // A missing sql/ directory is created.
        std::fs::remove_dir_all(
            f.connections
                .store
                .sql_dir(&ConnectionId::new("local").unwrap()),
        )
        .unwrap();
        assert!(
            f.connections
                .new_sql_file("local", "again")
                .unwrap()
                .is_file()
        );
    }

    #[test]
    fn picked_sqlite_paths_abbreviate_home() {
        let f = fixture();
        // The fixture's home is its temporary directory.
        let home = f.connections.home.clone();
        assert_eq!(
            f.connections.picked_sqlite_path(&home.join("data/app.db")),
            "~/data/app.db"
        );
        assert_eq!(
            f.connections
                .picked_sqlite_path(std::path::Path::new("/srv/app.db")),
            "/srv/app.db"
        );
    }

    #[test]
    fn keychain_usage() {
        assert!(uses_keychain(&postgres(PasswordSource::Keyring)));
        assert!(!uses_keychain(&postgres(PasswordSource::None)));
        assert!(!uses_keychain(&sqlite("x")));
    }

    #[test]
    fn wire_formats() {
        let node: NodeRef = serde_json::from_str(
            r#"{"kind":"group","connectionId":"a","schema":"s","relationKind":"view"}"#,
        )
        .unwrap();
        assert_eq!(
            node,
            NodeRef::Group {
                connection_id: "a".into(),
                schema: "s".into(),
                relation_kind: RelationKind::View
            }
        );
        let node: NodeRef = serde_json::from_str(
            r#"{"kind":"relation","connectionId":"a","schema":"s","relation":"t"}"#,
        )
        .unwrap();
        assert!(matches!(
            node,
            NodeRef::Relation {
                indexable: false,
                ..
            }
        ));
        let node: NodeRef = serde_json::from_str(
            r#"{"kind":"folder","connectionId":"a","schema":"s","relation":"t","folder":"indexes"}"#,
        )
        .unwrap();
        assert!(matches!(
            node,
            NodeRef::Folder {
                folder: FolderKind::Indexes,
                ..
            }
        ));
        let json = serde_json::to_value(TreeNode::Index(Index {
            name: "i".into(),
            columns: vec!["a".into()],
            unique: true,
            primary_key: false,
            constraint: false,
            method: Some("gin".into()),
            partial: false,
            predicate: None,
        }))
        .unwrap();
        assert_eq!(json["kind"], "index");
        assert_eq!(json["primaryKey"], false);
        assert_eq!(json["method"], "gin");
        let json = serde_json::to_value(TreeNode::SqlFolder {
            connection_id: "a".into(),
            count: 2,
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "sqlFolder", "connectionId": "a", "count": 2})
        );
        let status = serde_json::to_value(ConnectionStatus::Failed("x".into())).unwrap();
        assert_eq!(
            status,
            serde_json::json!({"state": "failed", "message": "x"})
        );
        let change: PasswordChange =
            serde_json::from_str(r#"{"action":"set","value":"pw"}"#).unwrap();
        assert_eq!(change, PasswordChange::Set("pw".into()));
        let keep: PasswordChange = serde_json::from_str(r#"{"action":"keep"}"#).unwrap();
        assert_eq!(keep, PasswordChange::Keep);
    }
}
