//! SQLite sessions via `rusqlite` (bundled SQLite), run on blocking threads.

use super::result::{CellValues, ExecError, Outcome, Page, Problem, Severity};
use super::sqlite_exec::SqliteExec;
use super::{Column, DbError, Index, Relation, RelationKind, TransactionState};
use rusqlite::{Connection, InterruptHandle, OpenFlags};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

pub struct SqliteSession {
    conn: Arc<Mutex<Connection>>,
    path: PathBuf,
    /// The execution connection (own worker thread), opened on first use.
    exec: tokio::sync::Mutex<Option<SqliteExec>>,
    interrupt: Arc<Mutex<Option<InterruptHandle>>>,
}

fn describe(err: &rusqlite::Error) -> DbError {
    DbError(err.to_string())
}

/// Turns a failed prepare into a problem with the statement, or an error when the
/// failure is not about the statement (busy, locked, I/O).
fn classify(err: &rusqlite::Error) -> Result<Option<Problem>, DbError> {
    use rusqlite::ErrorCode;
    let (message, position, code) = match err {
        rusqlite::Error::SqlInputError {
            error, msg, offset, ..
        } => (msg.clone(), usize::try_from(*offset).ok(), error.code),
        rusqlite::Error::SqliteFailure(error, msg) => (
            msg.clone().unwrap_or_else(|| error.to_string()),
            None,
            error.code,
        ),
        other => return Err(describe(other)),
    };
    if matches!(
        code,
        ErrorCode::DatabaseBusy
            | ErrorCode::DatabaseLocked
            | ErrorCode::SystemIoFailure
            | ErrorCode::OutOfMemory
            | ErrorCode::CannotOpen
    ) {
        return Err(DbError(message));
    }
    let syntax = ["syntax error", "incomplete input", "unrecognized token"]
        .iter()
        .any(|m| message.contains(m));
    Ok(Some(Problem {
        message,
        position,
        severity: if syntax {
            Severity::Error
        } else {
            Severity::Warning
        },
    }))
}

/// Quotes an SQL identifier (`"` doubled).
fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

impl SqliteSession {
    /// Opens an existing database file (never creates one: a typo in the path
    /// should be an error, not a new empty database).
    pub async fn open(path: &Path) -> Result<Self, DbError> {
        if !path.is_file() {
            return Err(DbError(format!(
                "SQLite database file not found: {}",
                path.display()
            )));
        }
        let owned = path.to_path_buf();
        let conn = tokio::task::spawn_blocking(move || {
            Connection::open_with_flags(
                &owned,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_URI,
            )
        })
        .await
        .map_err(|e| DbError(e.to_string()))?
        .map_err(|e| describe(&e))?;
        let session = Self {
            conn: Arc::new(Mutex::new(conn)),
            path: path.to_path_buf(),
            exec: tokio::sync::Mutex::new(None),
            interrupt: Arc::new(Mutex::new(None)),
        };
        // Reading the schema fails early for files that are not SQLite databases.
        session
            .with_conn(|c| {
                c.query_row("select count(*) from sqlite_schema", [], |r| {
                    r.get::<_, i64>(0)
                })
            })
            .await?;
        Ok(session)
    }

    async fn with_conn<T, F>(&self, f: F) -> Result<T, DbError>
    where
        T: Send + 'static,
        F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
    {
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap_or_else(PoisonError::into_inner);
            f(&conn)
        })
        .await
        .map_err(|e| DbError(e.to_string()))?
        .map_err(|e| describe(&e))
    }

    pub async fn check(&self, sql: &str) -> Result<Option<Problem>, DbError> {
        let sql = sql.to_owned();
        let conn = Arc::clone(&self.conn);
        tokio::task::spawn_blocking(move || {
            let conn = conn.lock().unwrap_or_else(PoisonError::into_inner);
            match conn.prepare(&sql) {
                Ok(_) => Ok(None),
                Err(err) => classify(&err),
            }
        })
        .await
        .map_err(|e| DbError(e.to_string()))?
    }

    pub async fn catalog(&self) -> Result<super::catalog::Catalog, DbError> {
        use super::catalog::{Catalog, ColumnInfo, FunctionInfo, SchemaCatalog};
        let mut schemas = Vec::new();
        for name in self.schemas().await? {
            let mut relations = Vec::new();
            for relation in self.relations(&name).await? {
                let sql = format!(
                    "pragma {}.table_info({})",
                    quote_ident(&name),
                    quote_ident(&relation.name)
                );
                let columns = self
                    .with_conn(move |c| {
                        let mut stmt = c.prepare(&sql)?;
                        stmt.query_map([], |r| {
                            let data_type: String = r.get(2)?;
                            Ok(ColumnInfo {
                                name: r.get(1)?,
                                data_type: if data_type.is_empty() {
                                    "any".to_owned()
                                } else {
                                    data_type.to_lowercase()
                                },
                                nullable: r.get::<_, i64>(3)? == 0,
                                default: r.get(4)?,
                                primary_key: r.get::<_, i64>(5)? > 0,
                                comment: None,
                            })
                        })?
                        .collect()
                    })
                    .await?;
                relations.push(super::catalog::RelationInfo {
                    name: relation.name,
                    kind: relation.kind,
                    comment: None,
                    columns,
                });
            }
            schemas.push(SchemaCatalog { name, relations });
        }
        // Built-in functions, where SQLite can list them.
        let functions = self
            .with_conn(|c| {
                let mut stmt = c.prepare(
                    "select distinct name from pragma_function_list \
                     where name not like 'sqlite\\_%' escape '\\' order by name",
                )?;
                stmt.query_map([], |r| {
                    Ok(FunctionInfo {
                        schema: String::new(),
                        name: r.get(0)?,
                        arguments: String::new(),
                        result: String::new(),
                    })
                })?
                .collect()
            })
            .await
            .unwrap_or_default();
        Ok(Catalog {
            schemas,
            functions,
            search_path: vec!["main".to_owned()],
        })
    }

    pub async fn server_version(&self) -> Result<String, DbError> {
        self.with_conn(|c| {
            c.query_row("select sqlite_version()", [], |r| r.get::<_, String>(0))
                .map(|v| format!("SQLite {v}"))
        })
        .await
    }

    pub async fn schemas(&self) -> Result<Vec<String>, DbError> {
        self.with_conn(|c| {
            let mut stmt = c.prepare("pragma database_list")?;
            let names = stmt
                .query_map([], |r| r.get::<_, String>(1))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(names.into_iter().filter(|n| n != "temp").collect())
        })
        .await
    }

    pub async fn relations(&self, schema: &str) -> Result<Vec<Relation>, DbError> {
        let sql = format!(
            "select name, type from {}.sqlite_schema \
             where type in ('table', 'view') and name not like 'sqlite\\_%' escape '\\' \
             order by name",
            quote_ident(schema)
        );
        self.with_conn(move |c| {
            let mut stmt = c.prepare(&sql)?;
            stmt.query_map([], |r| {
                let kind: String = r.get(1)?;
                let table = kind != "view";
                Ok(Relation {
                    name: r.get(0)?,
                    kind: if table {
                        RelationKind::Table
                    } else {
                        RelationKind::View
                    },
                    indexable: table,
                })
            })?
            .collect()
        })
        .await
    }

    pub async fn columns(&self, schema: &str, relation: &str) -> Result<Vec<Column>, DbError> {
        let sql = format!(
            "pragma {}.table_info({})",
            quote_ident(schema),
            quote_ident(relation)
        );
        self.with_conn(move |c| {
            let mut stmt = c.prepare(&sql)?;
            stmt.query_map([], |r| {
                let data_type: String = r.get(2)?;
                Ok(Column {
                    name: r.get(1)?,
                    data_type: if data_type.is_empty() {
                        "any".to_owned()
                    } else {
                        data_type.to_lowercase()
                    },
                    nullable: r.get::<_, i64>(3)? == 0,
                    primary_key: r.get::<_, i64>(5)? > 0,
                })
            })?
            .collect()
        })
        .await
    }

    pub async fn indexes(&self, schema: &str, relation: &str) -> Result<Vec<Index>, DbError> {
        let schema = quote_ident(schema);
        let list = format!("pragma {schema}.index_list({})", quote_ident(relation));
        self.with_conn(move |c| {
            // name, unique, origin (`c` = CREATE INDEX, `u` = UNIQUE, `pk`), partial
            let listed = c
                .prepare(&list)?
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(1)?,
                        r.get::<_, i64>(2)? != 0,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)? != 0,
                    ))
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut indexes = Vec::with_capacity(listed.len());
            for (name, unique, origin, partial) in listed {
                let info = format!("pragma {schema}.index_xinfo({})", quote_ident(&name));
                // Key columns only (`key` = 1); a null name is an expression.
                let columns = c
                    .prepare(&info)?
                    .query_map([], |r| {
                        Ok((r.get::<_, Option<String>>(2)?, r.get::<_, i64>(5)? != 0))
                    })?
                    .filter_map(|row| match row {
                        Ok((name, true)) => {
                            Some(Ok(name.unwrap_or_else(|| "<expression>".to_owned())))
                        }
                        Ok((_, false)) => None,
                        Err(e) => Some(Err(e)),
                    })
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                indexes.push(Index {
                    name,
                    columns,
                    unique,
                    primary_key: origin == "pk",
                    constraint: origin != "c",
                    method: None,
                    partial,
                    predicate: None,
                });
            }
            indexes.sort_by(|a, b| {
                b.primary_key
                    .cmp(&a.primary_key)
                    .then_with(|| a.name.cmp(&b.name))
            });
            Ok(indexes)
        })
        .await
    }

    /// Handle that interrupts the statement running on the execution connection.
    pub fn interrupt_slot(&self) -> Arc<Mutex<Option<InterruptHandle>>> {
        Arc::clone(&self.interrupt)
    }

    /// Starts the execution worker if it is not running.
    async fn ensure_exec(&self, exec: &mut Option<SqliteExec>) -> Result<(), DbError> {
        if exec.is_none() {
            let (worker, interrupt) = SqliteExec::open(self.path.clone()).await?;
            *self
                .interrupt
                .lock()
                .unwrap_or_else(PoisonError::into_inner) = Some(interrupt);
            *exec = Some(worker);
        }
        Ok(())
    }

    pub async fn prepare_execution(&self) -> Result<(), DbError> {
        self.ensure_exec(&mut *self.exec.lock().await).await
    }

    pub async fn execute(
        &self,
        sql: &str,
        page_size: usize,
        values: CellValues,
    ) -> Result<Outcome, ExecError> {
        let mut exec = self.exec.lock().await;
        self.ensure_exec(&mut exec).await?;
        match exec.as_ref() {
            Some(exec) => exec.execute(sql, page_size, values).await,
            None => Err(ExecError::new("no execution connection")),
        }
    }

    /// The transaction state of the execution connection (idle before it opened).
    pub async fn transaction_state(&self) -> Result<TransactionState, DbError> {
        match self.exec.lock().await.as_ref() {
            Some(exec) => exec.transaction_state().await,
            None => Ok(TransactionState::Idle),
        }
    }

    /// Runs a transaction statement on the execution connection.
    pub async fn transaction(&self, sql: &'static str) -> Result<(), DbError> {
        let mut exec = self.exec.lock().await;
        self.ensure_exec(&mut exec).await?;
        match exec.as_ref() {
            Some(exec) => exec.transaction(sql).await,
            None => Err(DbError("no execution connection".into())),
        }
    }

    pub async fn close_result(&self) {
        if let Some(exec) = self.exec.lock().await.as_ref() {
            exec.close_result().await;
        }
    }

    pub async fn fetch(&self, page_size: usize) -> Result<Page, DbError> {
        match self.exec.lock().await.as_ref() {
            Some(exec) => exec.fetch(page_size).await,
            None => Err(DbError("nothing has been executed yet".into())),
        }
    }

    pub async fn close(self) {
        drop(self.exec.into_inner());
        let conn = self.conn;
        let _ = tokio::task::spawn_blocking(move || drop(conn)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::driver::{ConnectTarget, Session, test_connection};

    fn sample_db(dir: &Path) -> std::path::PathBuf {
        let path = dir.join("app.db");
        let conn = Connection::open(&path).unwrap();
        conn.execute_batch(
            "create table users (id integer primary key, name text not null, note);
             create table \"odd \"\"name\" (x int);
             create view active_users as select id, name from users;
             create table tags (a text, b text, primary key (a, b), unique (b)) without rowid;
             create index tags_lower on tags (lower(a), b desc) where a is not null;",
        )
        .unwrap();
        path
    }

    #[test]
    fn quotes_identifiers() {
        assert_eq!(quote_ident("a"), "\"a\"");
        assert_eq!(quote_ident("a\"b"), "\"a\"\"b\"");
    }

    #[tokio::test]
    async fn reads_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let path = sample_db(dir.path());
        let session = Session::connect(&ConnectTarget::Sqlite { path })
            .await
            .unwrap();
        assert!(
            session
                .server_version()
                .await
                .unwrap()
                .starts_with("SQLite 3.")
        );
        assert_eq!(session.schemas().await.unwrap(), ["main"]);
        assert_eq!(
            session.relations("main").await.unwrap(),
            vec![
                Relation {
                    name: "active_users".into(),
                    kind: RelationKind::View,
                    indexable: false,
                },
                Relation {
                    name: "odd \"name".into(),
                    kind: RelationKind::Table,
                    indexable: true,
                },
                Relation {
                    name: "tags".into(),
                    kind: RelationKind::Table,
                    indexable: true,
                },
                Relation {
                    name: "users".into(),
                    kind: RelationKind::Table,
                    indexable: true,
                },
            ]
        );
        assert_eq!(
            session.columns("main", "users").await.unwrap(),
            vec![
                Column {
                    name: "id".into(),
                    data_type: "integer".into(),
                    nullable: true,
                    primary_key: true
                },
                Column {
                    name: "name".into(),
                    data_type: "text".into(),
                    nullable: false,
                    primary_key: false
                },
                Column {
                    name: "note".into(),
                    data_type: "any".into(),
                    nullable: true,
                    primary_key: false
                },
            ]
        );
        assert_eq!(
            session.columns("main", "odd \"name").await.unwrap().len(),
            1
        );
        let index = |name: &str, columns: &[&str]| Index {
            name: name.into(),
            columns: columns.iter().map(|c| (*c).to_owned()).collect(),
            unique: true,
            primary_key: false,
            constraint: true,
            method: None,
            partial: false,
            predicate: None,
        };
        assert_eq!(
            session.indexes("main", "tags").await.unwrap(),
            vec![
                Index {
                    primary_key: true,
                    ..index("sqlite_autoindex_tags_1", &["a", "b"])
                },
                index("sqlite_autoindex_tags_2", &["b"]),
                Index {
                    unique: false,
                    constraint: false,
                    partial: true,
                    ..index("tags_lower", &["<expression>", "b"])
                },
            ]
        );
        // An INTEGER PRIMARY KEY is the rowid: no index.
        assert_eq!(session.indexes("main", "users").await.unwrap(), vec![]);
        assert_eq!(
            session.indexes("main", "active_users").await.unwrap(),
            vec![]
        );
        session.close().await;
    }

    #[tokio::test]
    async fn missing_file_is_not_created() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("typo.db");
        let err = test_connection(&ConnectTarget::Sqlite { path: path.clone() })
            .await
            .unwrap_err();
        assert!(err.message.contains("not found"), "{err}");
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn non_database_file_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.txt");
        std::fs::write(
            &path,
            "definitely not a database, just some text padding it out",
        )
        .unwrap();
        let Err(err) = Session::connect(&ConnectTarget::Sqlite { path }).await else {
            panic!("should fail");
        };
        assert!(err.message.contains("not a database"), "{err}");
    }

    #[tokio::test]
    async fn unknown_schema_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = sample_db(dir.path());
        let session = Session::connect(&ConnectTarget::Sqlite { path })
            .await
            .unwrap();
        assert!(session.relations("nope").await.is_err());
        session.close().await;
    }

    #[tokio::test]
    async fn test_connection_reports_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = sample_db(dir.path());
        let version = test_connection(&ConnectTarget::Sqlite { path })
            .await
            .unwrap();
        assert!(version.starts_with("SQLite"), "{version}");
    }
}
