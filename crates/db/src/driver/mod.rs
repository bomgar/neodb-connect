//! Database sessions behind one interface. Engines are variants of [`Session`]
//! (enum dispatch): adding an engine means adding a variant, and the compiler
//! points at everything that needs handling.

mod postgres;
mod sqlite;

use crate::config::PostgresConfig;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A database error, already phrased for users.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct DbError(pub String);

/// Everything needed to open a session (password already resolved).
#[derive(Clone)]
pub enum ConnectTarget {
    Postgres {
        config: PostgresConfig,
        password: Option<String>,
    },
    Sqlite {
        path: PathBuf,
    },
}

impl std::fmt::Debug for ConnectTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Postgres { config, password } => f
                .debug_struct("Postgres")
                .field("config", config)
                .field("password", &password.as_ref().map(|_| "<redacted>"))
                .finish(),
            Self::Sqlite { path } => f.debug_struct("Sqlite").field("path", path).finish(),
        }
    }
}

/// Kind of a table-like object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RelationKind {
    Table,
    View,
}

/// A table or view in a schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Relation {
    pub name: String,
    pub kind: RelationKind,
}

/// A column of a table or view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub primary_key: bool,
}

/// An open connection to a database.
pub enum Session {
    Postgres(postgres::PgSession),
    Sqlite(sqlite::SqliteSession),
}

impl Session {
    /// Opens a session.
    ///
    /// # Errors
    ///
    /// Connection or authentication failures, phrased for users.
    pub async fn connect(target: &ConnectTarget) -> Result<Self, DbError> {
        match target {
            ConnectTarget::Postgres { config, password } => {
                postgres::PgSession::connect(config, password.as_deref())
                    .await
                    .map(Self::Postgres)
            }
            ConnectTarget::Sqlite { path } => {
                sqlite::SqliteSession::open(path).await.map(Self::Sqlite)
            }
        }
    }

    /// The server's version, e.g. `PostgreSQL 17.2` or `SQLite 3.47.0`.
    ///
    /// # Errors
    ///
    /// The query failed.
    pub async fn server_version(&self) -> Result<String, DbError> {
        match self {
            Self::Postgres(s) => s.server_version().await,
            Self::Sqlite(s) => s.server_version().await,
        }
    }

    /// Schemas, without system schemas.
    ///
    /// # Errors
    ///
    /// The query failed.
    pub async fn schemas(&self) -> Result<Vec<String>, DbError> {
        match self {
            Self::Postgres(s) => s.schemas().await,
            Self::Sqlite(s) => s.schemas().await,
        }
    }

    /// Tables and views of a schema, sorted by name.
    ///
    /// # Errors
    ///
    /// The query failed.
    pub async fn relations(&self, schema: &str) -> Result<Vec<Relation>, DbError> {
        match self {
            Self::Postgres(s) => s.relations(schema).await,
            Self::Sqlite(s) => s.relations(schema).await,
        }
    }

    /// Columns of a table or view, in table order.
    ///
    /// # Errors
    ///
    /// The query failed.
    pub async fn columns(&self, schema: &str, relation: &str) -> Result<Vec<Column>, DbError> {
        match self {
            Self::Postgres(s) => s.columns(schema, relation).await,
            Self::Sqlite(s) => s.columns(schema, relation).await,
        }
    }

    /// Closes the session.
    pub async fn close(self) {
        match self {
            Self::Postgres(s) => s.close(),
            Self::Sqlite(s) => s.close().await,
        }
    }
}

/// Opens a session, reads the version and closes it again.
///
/// # Errors
///
/// Connection, authentication or query failures, phrased for users.
pub async fn test_connection(target: &ConnectTarget) -> Result<String, DbError> {
    let session = Session::connect(target).await?;
    let version = session.server_version().await;
    session.close().await;
    version
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{PasswordSource, SslMode};

    #[test]
    fn debug_output_redacts_passwords() {
        let target = ConnectTarget::Postgres {
            config: PostgresConfig {
                host: "h".into(),
                port: 1,
                database: "d".into(),
                user: "u".into(),
                ssl_mode: SslMode::Disable,
                password: PasswordSource::Keyring,
            },
            password: Some("s3cret".into()),
        };
        let debug = format!("{target:?}");
        assert!(!debug.contains("s3cret"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
        let sqlite = ConnectTarget::Sqlite {
            path: "/x.db".into(),
        };
        assert!(format!("{sqlite:?}").contains("/x.db"));
    }

    #[test]
    fn metadata_serializes_camel_case() {
        let column = Column {
            name: "id".into(),
            data_type: "integer".into(),
            nullable: false,
            primary_key: true,
        };
        let json = serde_json::to_value(&column).unwrap();
        assert_eq!(json["dataType"], "integer");
        assert_eq!(json["primaryKey"], true);
        let relation = Relation {
            name: "v".into(),
            kind: RelationKind::View,
        };
        assert_eq!(serde_json::to_value(&relation).unwrap()["kind"], "view");
    }
}
