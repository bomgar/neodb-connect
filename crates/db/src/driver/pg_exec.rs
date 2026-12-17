//! Executing SQL on PostgreSQL with paging.
//!
//! Statements run over the simple query protocol, so every value arrives as text
//! formatted by the server (as in `psql`). Column types come from preparing the
//! statement first. Paging relies on backpressure: `tokio-postgres` stops reading
//! the socket while a result's rows are not consumed, so an open result costs no
//! memory beyond the current page, but keeps its query running until it is read to
//! the end, cancelled, or replaced by the next statement.

use super::DbError;
use super::postgres::describe;
use super::result::{
    Cell, CellValues, ColumnKind, ExecError, MAX_MODIFYING_ROWS, Outcome, Page, ResultColumn,
    command_of, counts_rows,
};
use crate::split::{Dialect, modifies_data};
use futures_util::StreamExt;
use std::pin::Pin;
use tokio_postgres::error::ErrorPosition;
use tokio_postgres::types::{Kind, Type};
use tokio_postgres::{CancelToken, Client, SimpleQueryMessage, SimpleQueryRow, SimpleQueryStream};

/// How values of a PostgreSQL type are shown.
pub(super) fn kind_of(ty: &Type) -> ColumnKind {
    if let Kind::Domain(inner) = ty.kind() {
        return kind_of(inner);
    }
    match *ty {
        Type::BOOL => ColumnKind::Bool,
        Type::INT2 | Type::INT4 | Type::INT8 | Type::OID | Type::FLOAT4 | Type::FLOAT8 => {
            ColumnKind::Number
        }
        Type::NUMERIC | Type::MONEY => ColumnKind::Number,
        Type::JSON | Type::JSONB => ColumnKind::Json,
        Type::BYTEA => ColumnKind::Binary,
        Type::DATE
        | Type::TIME
        | Type::TIMETZ
        | Type::TIMESTAMP
        | Type::TIMESTAMPTZ
        | Type::INTERVAL => ColumnKind::Temporal,
        _ => ColumnKind::Text,
    }
}

/// Phrases an execution error, with the position the server points at (converted
/// from its 1-based character index into a byte offset into `sql`).
pub(super) fn exec_error(err: &tokio_postgres::Error, sql: &str) -> ExecError {
    let position = err.as_db_error().and_then(|db| match db.position() {
        Some(ErrorPosition::Original(n)) => {
            let chars = usize::try_from(*n).ok()?.checked_sub(1)?;
            Some(sql.char_indices().nth(chars).map_or(sql.len(), |(i, _)| i))
        }
        _ => None,
    });
    ExecError {
        message: describe(err).0,
        position,
    }
}

/// Asks the server to cancel whatever runs on the token's connection. Failing to
/// reach the server is logged; the caller then just waits for the query.
pub(super) async fn cancel(token: &CancelToken) {
    let result = match super::postgres::tls() {
        Ok(tls) => token.cancel_query(tls).await.map_err(|e| describe(&e)),
        Err(err) => Err(err),
    };
    if let Err(err) = result {
        tracing::warn!("cancelling the query failed: {err}");
    }
}

/// A result whose rows have not all been read yet.
struct OpenResult {
    stream: Pin<Box<SimpleQueryStream>>,
    kinds: Vec<ColumnKind>,
    values: CellValues,
    /// A row read ahead to learn whether there are more.
    pending: Option<Vec<Cell>>,
}

/// The execution connection of a PostgreSQL session.
pub struct PgExec {
    client: Client,
    connection: tokio::task::JoinHandle<()>,
    open: Option<OpenResult>,
}

fn cells(row: &SimpleQueryRow, kinds: &[ColumnKind], values: CellValues) -> Vec<Cell> {
    (0..row.len())
        .map(|i| {
            row.get(i).map(|value| match kinds.get(i) {
                Some(ColumnKind::Bool) => match value {
                    "t" => "true".to_owned(),
                    "f" => "false".to_owned(),
                    other => other.to_owned(),
                },
                _ => values.text(value.to_owned()),
            })
        })
        .collect()
}

impl PgExec {
    pub fn new(client: Client, connection: tokio::task::JoinHandle<()>) -> Self {
        Self {
            client,
            connection,
            open: None,
        }
    }

    pub fn cancel_token(&self) -> CancelToken {
        self.client.cancel_token()
    }

    pub fn is_closed(&self) -> bool {
        self.client.is_closed()
    }

    /// Ends the open result, if any: the server is asked to cancel the query and
    /// its remaining output is discarded, so the connection is free again.
    async fn close_open(&mut self) {
        let Some(mut open) = self.open.take() else {
            return;
        };
        cancel(&self.client.cancel_token()).await;
        while open.stream.next().await.is_some() {}
    }

    /// Executes one statement and returns its outcome with the first page.
    pub async fn execute(
        &mut self,
        sql: &str,
        page_size: usize,
        values: CellValues,
    ) -> Result<Outcome, ExecError> {
        self.close_open().await;
        // Preparing gives the column types (the simple protocol only has names)
        // and reports syntax errors before anything runs.
        let types: Vec<Type> = match self.client.prepare(sql).await {
            Ok(statement) => statement
                .columns()
                .iter()
                .map(|c| c.type_().clone())
                .collect(),
            Err(err) => return Err(exec_error(&err, sql)),
        };
        let stream = self
            .client
            .simple_query_raw(sql)
            .await
            .map_err(|e| exec_error(&e, sql))?;
        let mut stream = Box::pin(stream);
        loop {
            match stream.next().await {
                Some(Ok(SimpleQueryMessage::RowDescription(description))) => {
                    let described: Vec<ResultColumn> = description
                        .iter()
                        .enumerate()
                        .map(|(i, c)| {
                            let ty = types.get(i);
                            ResultColumn {
                                name: c.name().to_owned(),
                                data_type: ty.map_or_else(String::new, |t| t.name().to_owned()),
                                kind: ty.map_or(ColumnKind::Text, kind_of),
                            }
                        })
                        .collect();
                    let mut open = OpenResult {
                        stream,
                        kinds: described.iter().map(|c| c.kind).collect(),
                        values,
                        pending: None,
                    };
                    // A data-modifying statement is not left open: until it ends,
                    // autocommit would not commit it and its locks would stay held.
                    let page = if modifies_data(sql, Dialect::Postgres) {
                        Self::read_to_end(&mut open, sql).await?
                    } else {
                        Self::read_page(&mut open, page_size)
                            .await
                            .map_err(|e| ExecError::new(e.0))?
                    };
                    if page.more {
                        self.open = Some(open);
                    }
                    return Ok(Outcome::Rows {
                        columns: described,
                        page,
                    });
                }
                Some(Ok(SimpleQueryMessage::CommandComplete(n))) => {
                    let command = command_of(sql);
                    let rows_affected = counts_rows(&command).then_some(n);
                    // Drain whatever follows (nothing for a single statement).
                    while stream.next().await.is_some() {}
                    return Ok(Outcome::Done {
                        command,
                        rows_affected,
                    });
                }
                Some(Ok(_)) => {}
                Some(Err(err)) => return Err(exec_error(&err, sql)),
                None => {
                    return Ok(Outcome::Done {
                        command: command_of(sql),
                        rows_affected: None,
                    });
                }
            }
        }
    }

    /// Reads up to `page_size` rows, plus one ahead to know whether there are more.
    async fn read_page(open: &mut OpenResult, page_size: usize) -> Result<Page, DbError> {
        let mut rows = Vec::with_capacity(page_size.min(1024));
        rows.extend(open.pending.take());
        loop {
            match open.stream.next().await {
                Some(Ok(SimpleQueryMessage::Row(row))) => {
                    let cells = cells(&row, &open.kinds, open.values);
                    if rows.len() == page_size {
                        open.pending = Some(cells);
                        return Ok(Page::new(rows, true));
                    }
                    rows.push(cells);
                }
                Some(Ok(_)) => {}
                Some(Err(err)) => return Err(describe(&err)),
                None => return Ok(Page::new(rows, false)),
            }
        }
    }

    /// Runs the statement to completion: keeps up to [`MAX_MODIFYING_ROWS`] rows
    /// and counts the rest as dropped.
    async fn read_to_end(open: &mut OpenResult, sql: &str) -> Result<Page, ExecError> {
        let mut page = Self::read_page(open, MAX_MODIFYING_ROWS)
            .await
            .map_err(|e| ExecError::new(e.0))?;
        if !page.more {
            return Ok(page);
        }
        let mut dropped = u64::from(open.pending.take().is_some());
        while let Some(message) = open.stream.next().await {
            match message {
                Ok(SimpleQueryMessage::Row(_)) => dropped += 1,
                Ok(_) => {}
                Err(err) => return Err(exec_error(&err, sql)),
            }
        }
        page.more = false;
        page.rows_dropped = Some(dropped);
        Ok(page)
    }

    /// Fetches the next page of the open result.
    pub async fn fetch(&mut self, page_size: usize) -> Result<Page, DbError> {
        let Some(mut open) = self.open.take() else {
            return Err(DbError(
                "this result is closed; run the statement again to see more rows".into(),
            ));
        };
        let page = Self::read_page(&mut open, page_size).await?;
        if page.more {
            self.open = Some(open);
        }
        Ok(page)
    }

    /// Runs a statement without a result (e.g. `SET`), closing the open result.
    pub async fn batch(&mut self, sql: &str) -> Result<(), DbError> {
        self.close_open().await;
        self.client
            .batch_execute(sql)
            .await
            .map_err(|e| describe(&e))
    }

    /// Closes the open result, if any.
    pub async fn close_result(&mut self) {
        self.close_open().await;
    }

    pub fn close(self) {
        drop(self.client);
        self.connection.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_of_types() {
        assert_eq!(kind_of(&Type::BOOL), ColumnKind::Bool);
        assert_eq!(kind_of(&Type::INT8), ColumnKind::Number);
        assert_eq!(kind_of(&Type::NUMERIC), ColumnKind::Number);
        assert_eq!(kind_of(&Type::JSONB), ColumnKind::Json);
        assert_eq!(kind_of(&Type::BYTEA), ColumnKind::Binary);
        assert_eq!(kind_of(&Type::TIMESTAMPTZ), ColumnKind::Temporal);
        assert_eq!(kind_of(&Type::TEXT), ColumnKind::Text);
        assert_eq!(kind_of(&Type::INT4_ARRAY), ColumnKind::Text);
        let domain = Type::new(
            "positive".into(),
            0,
            Kind::Domain(Type::INT4),
            "public".into(),
        );
        assert_eq!(kind_of(&domain), ColumnKind::Number);
    }
}
