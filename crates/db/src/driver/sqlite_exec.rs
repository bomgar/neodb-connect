//! Executing SQL on SQLite with paging.
//!
//! A worker thread owns the execution connection. An open result keeps its
//! statement on that thread between page requests; any other request closes it.

use super::DbError;
use super::result::{
    Cell, ColumnKind, ExecError, Outcome, Page, ResultColumn, clip, command_of, counts_rows, hex,
};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, InterruptHandle, OpenFlags};
use std::path::PathBuf;
use std::sync::mpsc;
use tokio::sync::oneshot;

type Reply<T> = oneshot::Sender<T>;

enum Request {
    Execute {
        sql: String,
        page_size: usize,
        reply: Reply<Result<Outcome, ExecError>>,
    },
    Fetch {
        page_size: usize,
        reply: Reply<Result<Page, DbError>>,
    },
    /// Closes the open result, if any (answered once the statement is gone).
    CloseResult { reply: Reply<()> },
}

/// Handle to the worker; dropping it ends the worker.
pub struct SqliteExec {
    requests: mpsc::Sender<Request>,
}

/// Column kind from a declared type, following SQLite's affinity rules; `None`
/// when there is no declared type (expressions).
pub(super) fn kind_of_decl(decl: &str) -> Option<ColumnKind> {
    let upper = decl.to_ascii_uppercase();
    if upper.is_empty() {
        return None;
    }
    let has = |s: &str| upper.contains(s);
    Some(if has("JSON") {
        ColumnKind::Json
    } else if has("DATE") || has("TIME") {
        ColumnKind::Temporal
    } else if has("INT") {
        ColumnKind::Number
    } else if has("CHAR") || has("CLOB") || has("TEXT") {
        ColumnKind::Text
    } else if has("BLOB") {
        ColumnKind::Binary
    } else {
        ColumnKind::Number // REAL, FLOAT, DOUBLE, NUMERIC, DECIMAL, BOOLEAN...
    })
}

fn kind_of_value(value: ValueRef<'_>) -> Option<ColumnKind> {
    match value {
        ValueRef::Null => None,
        ValueRef::Integer(_) | ValueRef::Real(_) => Some(ColumnKind::Number),
        ValueRef::Text(_) => Some(ColumnKind::Text),
        ValueRef::Blob(_) => Some(ColumnKind::Binary),
    }
}

fn cell(value: ValueRef<'_>) -> Cell {
    match value {
        ValueRef::Null => None,
        ValueRef::Integer(i) => Some(i.to_string()),
        ValueRef::Real(f) => Some(format!("{f:?}")),
        ValueRef::Text(t) => Some(clip(String::from_utf8_lossy(t).into_owned())),
        ValueRef::Blob(b) => Some(hex(b)),
    }
}

fn exec_error(err: &rusqlite::Error) -> ExecError {
    match err {
        rusqlite::Error::SqlInputError { msg, offset, .. } => ExecError {
            message: msg.clone(),
            position: usize::try_from(*offset).ok(),
        },
        rusqlite::Error::SqliteFailure(_, Some(msg)) => ExecError::new(msg.clone()),
        other => ExecError::new(other.to_string()),
    }
}

/// Reads up to `page_size` rows (plus one ahead into `pending`).
fn read_page(
    rows: &mut rusqlite::Rows<'_>,
    width: usize,
    page_size: usize,
    pending: &mut Option<Vec<Cell>>,
    mut observe: impl FnMut(&rusqlite::Row<'_>),
) -> rusqlite::Result<Page> {
    let mut page = Vec::with_capacity(page_size.min(1024));
    page.extend(pending.take());
    while let Some(row) = rows.next()? {
        observe(row);
        let cells = (0..width)
            .map(|i| row.get_ref(i).map(cell))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        if page.len() == page_size {
            *pending = Some(cells);
            return Ok(Page {
                rows: page,
                more: true,
            });
        }
        page.push(cells);
    }
    Ok(Page {
        rows: page,
        more: false,
    })
}

/// Runs one statement; while its result stays open, serves `Fetch` requests.
/// Returns the first request it did not handle.
fn execute(
    conn: &Connection,
    sql: &str,
    page_size: usize,
    reply: Reply<Result<Outcome, ExecError>>,
    requests: &mpsc::Receiver<Request>,
) -> Option<Request> {
    let mut stmt = match conn.prepare(sql) {
        Ok(stmt) => stmt,
        Err(err) => {
            let _ = reply.send(Err(exec_error(&err)));
            return None;
        }
    };
    let width = stmt.column_count();
    if width == 0 {
        let command = command_of(sql);
        let result = stmt.raw_execute().map_err(|e| exec_error(&e)).map(|_| {
            let changed = conn.changes();
            Outcome::Done {
                rows_affected: counts_rows(&command).then_some(changed),
                command,
            }
        });
        let _ = reply.send(result);
        return None;
    }
    let declared: Vec<(String, Option<String>)> = stmt
        .columns()
        .map(|c| (c.name().to_owned(), c.decl_type().map(str::to_owned)))
        .collect();
    let mut kinds: Vec<Option<ColumnKind>> = declared
        .iter()
        .map(|(_, decl)| decl.as_deref().and_then(kind_of_decl))
        .collect();
    let mut rows = stmt.raw_query();
    let mut pending = None;
    let first = read_page(&mut rows, width, page_size, &mut pending, |row| {
        // Columns without a declared type take the kind of their first value.
        for (i, kind) in kinds.iter_mut().enumerate() {
            if kind.is_none() {
                *kind = row.get_ref(i).ok().and_then(kind_of_value);
            }
        }
    });
    let page = match first {
        Ok(page) => page,
        Err(err) => {
            let _ = reply.send(Err(exec_error(&err)));
            return None;
        }
    };
    let more = page.more;
    let columns = declared
        .into_iter()
        .zip(kinds)
        .map(|((name, decl), kind)| ResultColumn {
            name,
            data_type: decl.unwrap_or_default().to_lowercase(),
            kind: kind.unwrap_or(ColumnKind::Text),
        })
        .collect();
    let _ = reply.send(Ok(Outcome::Rows { columns, page }));
    if !more {
        return None;
    }
    loop {
        match requests.recv() {
            Ok(Request::Fetch { page_size, reply }) => {
                let page = read_page(&mut rows, width, page_size, &mut pending, |_| {})
                    .map_err(|e| DbError(e.to_string()));
                let done = !page.as_ref().is_ok_and(|p| p.more);
                let _ = reply.send(page);
                if done {
                    return None;
                }
            }
            Ok(other) => return Some(other),
            Err(_) => return None,
        }
    }
}

fn closed() -> DbError {
    DbError("this result is closed; run the statement again to see more rows".into())
}

fn serve(conn: &Connection, requests: &mpsc::Receiver<Request>) {
    let mut next = None;
    loop {
        let request = match next.take() {
            Some(request) => request,
            None => match requests.recv() {
                Ok(request) => request,
                Err(_) => return,
            },
        };
        match request {
            Request::Execute {
                sql,
                page_size,
                reply,
            } => next = execute(conn, &sql, page_size, reply, requests),
            Request::Fetch { reply, .. } => {
                let _ = reply.send(Err(closed()));
            }
            Request::CloseResult { reply } => {
                let _ = reply.send(());
            }
        }
    }
}

fn gone() -> DbError {
    DbError("the SQLite connection has stopped".into())
}

impl SqliteExec {
    /// Opens the execution connection on a new worker thread; also returns the
    /// handle that interrupts its statements.
    pub async fn open(path: PathBuf) -> Result<(Self, InterruptHandle), DbError> {
        let (requests, receiver) = mpsc::channel();
        let (ready, opened) = oneshot::channel();
        std::thread::Builder::new()
            .name("querymoon-sqlite-exec".into())
            .spawn(move || {
                let conn = match Connection::open_with_flags(
                    &path,
                    OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_URI,
                ) {
                    Ok(conn) => conn,
                    Err(err) => {
                        let _ = ready.send(Err(DbError(err.to_string())));
                        return;
                    }
                };
                if ready.send(Ok(conn.get_interrupt_handle())).is_ok() {
                    serve(&conn, &receiver);
                }
            })
            .map_err(|e| DbError(format!("cannot start the SQLite worker: {e}")))?;
        let interrupt = opened.await.map_err(|_| gone())??;
        Ok((Self { requests }, interrupt))
    }

    pub async fn execute(&self, sql: &str, page_size: usize) -> Result<Outcome, ExecError> {
        let (reply, response) = oneshot::channel();
        self.requests
            .send(Request::Execute {
                sql: sql.to_owned(),
                page_size,
                reply,
            })
            .map_err(|_| ExecError::from(gone()))?;
        response.await.map_err(|_| ExecError::from(gone()))?
    }

    pub async fn fetch(&self, page_size: usize) -> Result<Page, DbError> {
        let (reply, response) = oneshot::channel();
        self.requests
            .send(Request::Fetch { page_size, reply })
            .map_err(|_| gone())?;
        response.await.map_err(|_| gone())?
    }

    /// Closes the open result (its statement is finalized); no-op if none.
    pub async fn close_result(&self) {
        let (reply, response) = oneshot::channel();
        if self.requests.send(Request::CloseResult { reply }).is_ok() {
            let _ = response.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_kinds() {
        assert_eq!(kind_of_decl(""), None);
        assert_eq!(kind_of_decl("INTEGER"), Some(ColumnKind::Number));
        assert_eq!(kind_of_decl("varchar(20)"), Some(ColumnKind::Text));
        assert_eq!(kind_of_decl("BLOB"), Some(ColumnKind::Binary));
        assert_eq!(kind_of_decl("real"), Some(ColumnKind::Number));
        assert_eq!(kind_of_decl("DATETIME"), Some(ColumnKind::Temporal));
        assert_eq!(kind_of_decl("json"), Some(ColumnKind::Json));
    }

    #[test]
    fn value_kinds_and_cells() {
        assert_eq!(kind_of_value(ValueRef::Null), None);
        assert_eq!(kind_of_value(ValueRef::Real(1.5)), Some(ColumnKind::Number));
        assert_eq!(kind_of_value(ValueRef::Text(b"x")), Some(ColumnKind::Text));
        assert_eq!(
            kind_of_value(ValueRef::Blob(b"x")),
            Some(ColumnKind::Binary)
        );
        assert_eq!(cell(ValueRef::Null), None);
        assert_eq!(cell(ValueRef::Integer(-3)).as_deref(), Some("-3"));
        assert_eq!(cell(ValueRef::Real(1.0)).as_deref(), Some("1.0"));
        assert_eq!(cell(ValueRef::Blob(&[1, 2])).as_deref(), Some("\\x0102"));
    }
}
